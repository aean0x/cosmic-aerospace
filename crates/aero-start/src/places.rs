// SPDX-License-Identifier: GPL-3.0-only
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use crate::config::PlacesConfig;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaceItem { pub id: String, pub label: String, pub path: PathBuf, pub icon_name: &'static str, pub is_bookmark: bool }
const fn hex(b: u8) -> Option<u8> { match b { b'0'..=b'9' => Some(b - b'0'), b'a'..=b'f' => Some(b - b'a' + 10), b'A'..=b'F' => Some(b - b'A' + 10), _ => None } }
pub(crate) fn percent_decode_utf8(input: &str) -> String {
    let (bs, mut out, mut i) = (input.as_bytes(), Vec::with_capacity(input.len()), 0);
    while i < bs.len() {
        if bs[i] == b'%' && i + 2 < bs.len() && let (Some(hi), Some(lo)) = (hex(bs[i + 1]), hex(bs[i + 2])) { out.push((hi << 4) | lo); i += 3; continue; }
        out.push(bs[i]); i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
pub fn parse_user_dirs(content: &str, home: &Path) -> HashMap<String, PathBuf> {
    content.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).filter_map(|l| {
        let (k, v) = l.split_once('=')?;
        let (k, v) = (k.trim(), v.trim().trim_matches(|c| c == '"' || c == '\''));
        if !k.starts_with("XDG_") || !k.ends_with("_DIR") || v.is_empty() { return None; }
        let p = if let Some(r) = v.strip_prefix("$HOME/").or_else(|| v.strip_prefix("${HOME}/")) { home.join(r) }
            else if v == "$HOME" || v == "${HOME}" { home.to_path_buf() } else if v.starts_with('/') { PathBuf::from(v) } else { home.join(v) };
        Some((k.to_string(), p))
    }).collect()
}
pub fn parse_gtk_bookmarks(content: &str) -> Vec<(String, PathBuf)> {
    content.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).filter_map(|l| {
        let (uri, custom) = l.split_once(' ').map_or((l, None), |(u, lb)| (u.trim(), Some(lb.trim()).filter(|s| !s.is_empty())));
        let dec = percent_decode_utf8(uri.strip_prefix("file://")?);
        if dec.is_empty() { return None; }
        let p = PathBuf::from(&dec);
        let lbl = custom.map(str::to_string).or_else(|| p.file_name().map(|n| n.to_string_lossy().into_owned()).filter(|s| !s.is_empty())).unwrap_or(dec);
        Some((lbl, p))
    }).collect()
}
pub fn load_places_from(cfg: &PlacesConfig, home: &Path, udirs_raw: Option<&str>, bm_raw: Option<&str>, check: bool) -> Vec<PlaceItem> {
    let (udirs, mut seen, mut items) = (udirs_raw.map(|s| parse_user_dirs(s, home)).unwrap_or_default(), HashSet::new(), Vec::new());
    let mut push = |id: &str, lbl: &str, path: PathBuf, icon_name: &'static str, is_bookmark: bool| {
        if check && !path.is_dir() { return; }
        if seen.insert(if check { fs::canonicalize(&path).unwrap_or_else(|_| path.clone()) } else { path.clone() }) {
            items.push(PlaceItem { id: id.into(), label: lbl.into(), path, icon_name, is_bookmark });
        }
    };
    if cfg.home { push("home", "Home", home.to_path_buf(), "user-home-symbolic", false); }
    for &(en, id, lbl, k, fb, ic) in &[
        (cfg.desktop, "desktop", "Desktop", "XDG_DESKTOP_DIR", "Desktop", "user-desktop-symbolic"),
        (cfg.downloads, "downloads", "Downloads", "XDG_DOWNLOAD_DIR", "Downloads", "folder-download-symbolic"),
        (cfg.documents, "documents", "Documents", "XDG_DOCUMENTS_DIR", "Documents", "folder-documents-symbolic"),
        (cfg.music, "music", "Music", "XDG_MUSIC_DIR", "Music", "folder-music-symbolic"),
        (cfg.pictures, "pictures", "Pictures", "XDG_PICTURES_DIR", "Pictures", "folder-pictures-symbolic"),
        (cfg.videos, "videos", "Videos", "XDG_VIDEOS_DIR", "Videos", "folder-videos-symbolic"),
    ] { if en { push(id, lbl, udirs.get(k).cloned().unwrap_or_else(|| home.join(fb)), ic, false); } }
    if cfg.bookmarks && let Some(raw) = bm_raw {
        for (i, (l, p)) in parse_gtk_bookmarks(raw).into_iter().enumerate() { push(&format!("bookmark-{i}"), &l, p, "folder-symbolic", true); }
    }
    items
}
pub fn load_places(cfg: &PlacesConfig) -> Vec<PlaceItem> {
    let Some(home) = dirs::home_dir() else { return Vec::new() };
    let cdir = aero_common::pins::xdg_config_dir();
    load_places_from(cfg, &home, fs::read_to_string(cdir.join("user-dirs.dirs")).ok().as_deref(), fs::read_to_string(cdir.join("gtk-3.0/bookmarks")).ok().as_deref(), true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn parse_user_dirs_expands_home_and_handles_quotes_and_comments() {
        let p = parse_user_dirs("# XDG\nXDG_DESKTOP_DIR=\"$HOME/Desktop\"\nXDG_DOWNLOAD_DIR=\"${HOME}/Inbox/Downloads\"\nXDG_DOCUMENTS_DIR=\"/mnt/data/Docs\"\nXDG_MUSIC_DIR=\"$HOME\"\nINVALID_LINE\n", Path::new("/home/tester"));
        for (k, v) in [("XDG_DESKTOP_DIR", "/home/tester/Desktop"), ("XDG_DOWNLOAD_DIR", "/home/tester/Inbox/Downloads"), ("XDG_DOCUMENTS_DIR", "/mnt/data/Docs"), ("XDG_MUSIC_DIR", "/home/tester")] { assert_eq!(p.get(k), Some(&PathBuf::from(v))); }
    }
    #[test] fn parse_gtk_bookmarks_decodes_percent_encoding_and_custom_labels() {
        assert_eq!(parse_gtk_bookmarks("file:///home/tester/My%20Projects Work Projects\nfile:///home/tester/Caf%C3%A9\nsftp://remote.example/share Remote\nfile:///home/tester/Downloads\n"), vec![("Work Projects".into(), PathBuf::from("/home/tester/My Projects")), ("Café".into(), PathBuf::from("/home/tester/Café")), ("Downloads".into(), PathBuf::from("/home/tester/Downloads"))]);
    }
    #[test] fn places_filter_respects_config_toggles_and_deduplicates() {
        let cfg = PlacesConfig { home: true, desktop: false, downloads: true, documents: false, music: false, pictures: false, videos: false, bookmarks: true };
        let it = load_places_from(&cfg, Path::new("/home/tester"), None, Some("file:///home/tester/Downloads\nfile:///home/tester/Projects Code\n"), false);
        assert_eq!(it.iter().map(|p| p.label.as_str()).collect::<Vec<_>>(), vec!["Home", "Downloads", "Code"]);
        assert!(!it[0].is_bookmark && !it[1].is_bookmark && it[2].is_bookmark);
    }
}
