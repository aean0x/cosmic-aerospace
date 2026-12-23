// SPDX-License-Identifier: GPL-3.0-only

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::config::PlacesConfig;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaceItem {
    pub id: String,
    pub label: String,
    pub path: PathBuf,
    pub icon_name: &'static str,
    pub is_bookmark: bool,
}

/// Decodes `%XX` UTF-8 percent-encoding used in `file://` URIs (GTK3 bookmarks & XBEL).
pub(crate) fn percent_decode_utf8(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Parses `~/.config/user-dirs.dirs` into a map of `XDG_*_DIR` keys to expanded `PathBuf`s.
pub fn parse_user_dirs(content: &str, home: &Path) -> HashMap<String, PathBuf> {
    let mut out = HashMap::new();
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, raw_val)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if !key.starts_with("XDG_") || !key.ends_with("_DIR") {
            continue;
        }
        let val = raw_val.trim().trim_matches('"').trim_matches('\'');
        if val.is_empty() {
            continue;
        }
        let expanded = if let Some(rest) = val.strip_prefix("$HOME/") {
            home.join(rest)
        } else if val == "$HOME" || val == "${HOME}" {
            home.to_path_buf()
        } else if let Some(rest) = val.strip_prefix("${HOME}/") {
            home.join(rest)
        } else if val.starts_with('/') {
            PathBuf::from(val)
        } else {
            home.join(val)
        };
        out.insert(key.to_string(), expanded);
    }
    out
}

/// Parses `~/.config/gtk-3.0/bookmarks` lines of `<uri>[ <custom label>]` for `file://` URIs.
pub fn parse_gtk_bookmarks(content: &str) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (uri, custom_label) = match line.split_once(' ') {
            Some((u, lbl)) => (u.trim(), Some(lbl.trim()).filter(|s| !s.is_empty())),
            None => (line, None),
        };
        let Some(encoded_path) = uri.strip_prefix("file://") else {
            continue;
        };
        let decoded = percent_decode_utf8(encoded_path);
        if decoded.is_empty() {
            continue;
        }
        let path = PathBuf::from(&decoded);
        let label = custom_label
            .map(str::to_string)
            .or_else(|| {
                path.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .filter(|s| !s.is_empty())
            })
            .unwrap_or_else(|| decoded.clone());
        out.push((label, path));
    }
    out
}

pub fn load_places_from(
    cfg: &PlacesConfig,
    home: &Path,
    user_dirs_raw: Option<&str>,
    bookmarks_raw: Option<&str>,
    check_exists: bool,
) -> Vec<PlaceItem> {
    let user_dirs = user_dirs_raw
        .map(|s| parse_user_dirs(s, home))
        .unwrap_or_default();

    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut items: Vec<PlaceItem> = Vec::new();

    let mut push_if_valid =
        |id: &str, label: &str, path: PathBuf, icon_name: &'static str, is_bookmark: bool| {
            if check_exists && !path.is_dir() {
                return;
            }
            let dedup_key = if check_exists {
                fs::canonicalize(&path).unwrap_or_else(|_| path.clone())
            } else {
                path.clone()
            };
            if seen.insert(dedup_key) {
                items.push(PlaceItem {
                    id: id.to_string(),
                    label: label.to_string(),
                    path,
                    icon_name,
                    is_bookmark,
                });
            }
        };

    if cfg.home {
        push_if_valid("home", "Home", home.to_path_buf(), "user-home-symbolic", false);
    }

    let standard: &[(bool, &str, &str, &str, &str, &'static str)] = &[
        (
            cfg.desktop,
            "desktop",
            "Desktop",
            "XDG_DESKTOP_DIR",
            "Desktop",
            "user-desktop-symbolic",
        ),
        (
            cfg.downloads,
            "downloads",
            "Downloads",
            "XDG_DOWNLOAD_DIR",
            "Downloads",
            "folder-download-symbolic",
        ),
        (
            cfg.documents,
            "documents",
            "Documents",
            "XDG_DOCUMENTS_DIR",
            "Documents",
            "folder-documents-symbolic",
        ),
        (
            cfg.music,
            "music",
            "Music",
            "XDG_MUSIC_DIR",
            "Music",
            "folder-music-symbolic",
        ),
        (
            cfg.pictures,
            "pictures",
            "Pictures",
            "XDG_PICTURES_DIR",
            "Pictures",
            "folder-pictures-symbolic",
        ),
        (
            cfg.videos,
            "videos",
            "Videos",
            "XDG_VIDEOS_DIR",
            "Videos",
            "folder-videos-symbolic",
        ),
    ];

    for &(enabled, id, label, xdg_key, fallback_dir, icon_name) in standard {
        if !enabled {
            continue;
        }
        let path = user_dirs
            .get(xdg_key)
            .cloned()
            .unwrap_or_else(|| home.join(fallback_dir));
        push_if_valid(id, label, path, icon_name, false);
    }

    if cfg.bookmarks
        && let Some(raw) = bookmarks_raw
    {
        for (idx, (label, path)) in parse_gtk_bookmarks(raw).into_iter().enumerate() {
            let id = format!("bookmark-{idx}");
            push_if_valid(&id, &label, path, "folder-symbolic", true);
        }
    }

    items
}

pub fn load_places(cfg: &PlacesConfig) -> Vec<PlaceItem> {
    let Some(home) = dirs::home_dir() else {
        return Vec::new();
    };
    let config_dir = aero_common::pins::xdg_config_dir();
    let user_dirs_raw = fs::read_to_string(config_dir.join("user-dirs.dirs")).ok();
    let bookmarks_raw = fs::read_to_string(config_dir.join("gtk-3.0").join("bookmarks")).ok();
    load_places_from(
        cfg,
        &home,
        user_dirs_raw.as_deref(),
        bookmarks_raw.as_deref(),
        true,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_user_dirs_expands_home_and_handles_quotes_and_comments() {
        let raw = r#"
# XDG user directories
XDG_DESKTOP_DIR="$HOME/Desktop"
XDG_DOWNLOAD_DIR="${HOME}/Inbox/Downloads"
XDG_DOCUMENTS_DIR="/mnt/data/Docs"
XDG_MUSIC_DIR="$HOME"
INVALID_LINE
"#;
        let home = Path::new("/home/tester");
        let parsed = parse_user_dirs(raw, home);
        assert_eq!(
            parsed.get("XDG_DESKTOP_DIR"),
            Some(&PathBuf::from("/home/tester/Desktop"))
        );
        assert_eq!(
            parsed.get("XDG_DOWNLOAD_DIR"),
            Some(&PathBuf::from("/home/tester/Inbox/Downloads"))
        );
        assert_eq!(
            parsed.get("XDG_DOCUMENTS_DIR"),
            Some(&PathBuf::from("/mnt/data/Docs"))
        );
        assert_eq!(
            parsed.get("XDG_MUSIC_DIR"),
            Some(&PathBuf::from("/home/tester"))
        );
    }

    #[test]
    fn parse_gtk_bookmarks_decodes_percent_encoding_and_custom_labels() {
        let raw = "\
file:///home/tester/My%20Projects Work Projects\n\
file:///home/tester/Caf%C3%A9\n\
sftp://remote.example/share Remote\n\
file:///home/tester/Downloads\n";
        let bookmarks = parse_gtk_bookmarks(raw);
        assert_eq!(bookmarks.len(), 3);
        assert_eq!(
            bookmarks[0],
            (
                "Work Projects".to_string(),
                PathBuf::from("/home/tester/My Projects")
            )
        );
        assert_eq!(
            bookmarks[1],
            ("Café".to_string(), PathBuf::from("/home/tester/Café"))
        );
        assert_eq!(
            bookmarks[2],
            (
                "Downloads".to_string(),
                PathBuf::from("/home/tester/Downloads")
            )
        );
    }

    #[test]
    fn places_filter_respects_config_toggles_and_deduplicates() {
        let cfg = PlacesConfig {
            home: true,
            desktop: false,
            downloads: true,
            documents: false,
            music: false,
            pictures: false,
            videos: false,
            bookmarks: true,
        };
        let home = Path::new("/home/tester");
        let bookmarks = "file:///home/tester/Downloads\nfile:///home/tester/Projects Code\n";
        let items = load_places_from(&cfg, home, None, Some(bookmarks), false);
        let labels: Vec<&str> = items.iter().map(|p| p.label.as_str()).collect();
        assert_eq!(labels, vec!["Home", "Downloads", "Code"]);
        assert!(!items[0].is_bookmark);
        assert!(!items[1].is_bookmark);
        assert!(items[2].is_bookmark);
    }
}
