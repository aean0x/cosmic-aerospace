// SPDX-License-Identifier: GPL-3.0-only

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::launch::xdg_open;
use crate::places::percent_decode_utf8;

const MAX_RECENT_FILES: usize = 50;

const EMPTY_XBEL: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<xbel version=\"1.0\"\n\
      xmlns:bookmark=\"http://www.freedesktop.org/standards/desktop-bookmarks\"\n\
      xmlns:mime=\"http://www.freedesktop.org/standards/shared-mime-info\">\n\
</xbel>\n";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentFile {
    pub uri: String,
    pub path: PathBuf,
    pub name: String,
    pub short_parent: String,
    pub mime_type: String,
    pub timestamp: String,
}

pub fn xbel_path() -> PathBuf {
    if let Some(data_dir) = dirs::data_local_dir() {
        return data_dir.join("recently-used.xbel");
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home)
        .join(".local")
        .join("share")
        .join("recently-used.xbel")
}

/// Shortens a filesystem path for display by replacing `$HOME` prefix with `~`.
pub fn shorten_path(path: &Path, home: Option<&Path>) -> String {
    if let Some(home_dir) = home
        && let Ok(rel) = path.strip_prefix(home_dir)
    {
        if rel.as_os_str().is_empty() {
            return "~".to_string();
        }
        return format!("~/{}", rel.to_string_lossy());
    }
    path.to_string_lossy().into_owned()
}

fn unescape_xml(input: &str) -> String {
    if !input.contains('&') {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        rest = &rest[amp + 1..];
        if let Some(semi) = rest.find(';') {
            let entity = &rest[..semi];
            let decoded = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                num if num.starts_with("#x") || num.starts_with("#X") => {
                    u32::from_str_radix(&num[2..], 16).ok().and_then(char::from_u32)
                }
                num if num.starts_with('#') => {
                    num[1..].parse::<u32>().ok().and_then(char::from_u32)
                }
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
            } else {
                out.push('&');
                out.push_str(entity);
                out.push(';');
            }
            rest = &rest[semi + 1..];
        } else {
            out.push('&');
            break;
        }
    }
    out.push_str(rest);
    out
}

fn extract_attr(tag: &str, attr_name: &str) -> Option<String> {
    let double_pat = format!("{attr_name}=\"");
    if let Some(start) = tag.find(&double_pat) {
        let after = &tag[start + double_pat.len()..];
        if let Some(end) = after.find('"') {
            return Some(unescape_xml(&after[..end]));
        }
    }
    let single_pat = format!("{attr_name}='");
    if let Some(start) = tag.find(&single_pat) {
        let after = &tag[start + single_pat.len()..];
        if let Some(end) = after.find('\'') {
            return Some(unescape_xml(&after[..end]));
        }
    }
    None
}

/// Parses freedesktop `recently-used.xbel` XML into newest-first [`RecentFile`] entries.
/// Skips non-`file://` URIs, dotfiles, and (when `check_exists` is true) missing files.
pub fn parse_xbel(xml: &str, home: Option<&Path>, check_exists: bool) -> Vec<RecentFile> {
    let mut results: Vec<RecentFile> = Vec::new();
    let mut seen_uris: HashSet<String> = HashSet::new();
    let mut cursor = xml;

    while let Some(open_idx) = cursor.find("<bookmark") {
        let after_kw = &cursor[open_idx + "<bookmark".len()..];
        // Ensure `<bookmark` is followed by whitespace or `>` (not `<bookmark:applications>`).
        let Some(first_ch) = after_kw.chars().next() else {
            break;
        };
        if !first_ch.is_ascii_whitespace() && first_ch != '>' && first_ch != '/' {
            cursor = after_kw;
            continue;
        }
        let Some(tag_end) = after_kw.find('>') else {
            break;
        };
        let open_tag = &after_kw[..tag_end];
        let self_closing = open_tag.trim_end().ends_with('/');
        let after_open = &after_kw[tag_end + 1..];

        let (body, next_cursor) = if self_closing {
            ("", after_open)
        } else if let Some(close_idx) = after_open.find("</bookmark>") {
            (
                &after_open[..close_idx],
                &after_open[close_idx + "</bookmark>".len()..],
            )
        } else {
            (after_open, "")
        };
        cursor = next_cursor;

        let Some(uri) = extract_attr(open_tag, "href") else {
            continue;
        };
        let Some(encoded_path) = uri.strip_prefix("file://") else {
            continue;
        };
        if !seen_uris.insert(uri.clone()) {
            continue;
        }

        let decoded_path = percent_decode_utf8(encoded_path);
        let path = PathBuf::from(&decoded_path);
        let Some(name) = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .filter(|n| !n.is_empty() && !n.starts_with('.'))
        else {
            continue;
        };

        if check_exists && !path.exists() {
            continue;
        }

        let parent = path.parent().unwrap_or_else(|| Path::new("/"));
        let short_parent = shorten_path(parent, home);

        let visited = extract_attr(open_tag, "visited").unwrap_or_default();
        let modified = extract_attr(open_tag, "modified").unwrap_or_default();
        let added = extract_attr(open_tag, "added").unwrap_or_default();
        let timestamp = [visited, modified, added]
            .into_iter()
            .max()
            .unwrap_or_default();

        let mime_type = body
            .find("<mime:mime-type")
            .and_then(|pos| {
                let slice = &body[pos..];
                let end = slice.find('>')?;
                extract_attr(&slice[..end], "type")
            })
            .unwrap_or_else(|| "application/octet-stream".to_string());

        results.push(RecentFile {
            uri,
            path,
            name,
            short_parent,
            mime_type,
            timestamp,
        });
    }

    results.sort_by(|a, b| {
        b.timestamp
            .cmp(&a.timestamp)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    results.truncate(MAX_RECENT_FILES);
    results
}

pub fn load_recent_files() -> Vec<RecentFile> {
    let Ok(xml) = fs::read_to_string(xbel_path()) else {
        return Vec::new();
    };
    let home = dirs::home_dir();
    parse_xbel(&xml, home.as_deref(), true)
}

pub fn clear_recent_files_at(path: &Path) -> io::Result<()> {
    aero_common::write_atomic(path, EMPTY_XBEL)
}

pub fn clear_recent_files() -> io::Result<()> {
    clear_recent_files_at(&xbel_path())
}

/// Reveals `uri` in the default file manager via `org.freedesktop.FileManager1.ShowItems`
/// (1000ms timeout, matching Cinnamon `applet.js:818-863`), falling back to `xdg-open <parent>`.
pub fn show_in_file_manager(uri: String) {
    tokio::spawn(async move {
        let dbus_ok = tokio::time::timeout(Duration::from_millis(1000), async {
            let conn = zbus::Connection::session().await?;
            let proxy = zbus::Proxy::new(
                &conn,
                "org.freedesktop.FileManager1",
                "/org/freedesktop/FileManager1",
                "org.freedesktop.FileManager1",
            )
            .await?;
            let uris: Vec<&str> = vec![uri.as_str()];
            let _: () = proxy.call("ShowItems", &(uris, "")).await?;
            Ok::<(), zbus::Error>(())
        })
        .await
        .is_ok_and(|res| res.is_ok());

        if !dbus_ok {
            let parent = uri
                .strip_prefix("file://")
                .map(percent_decode_utf8)
                .and_then(|p| {
                    Path::new(&p)
                        .parent()
                        .map(|d| d.to_string_lossy().into_owned())
                })
                .unwrap_or_else(|| {
                    dirs::home_dir()
                        .map(|h| h.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "/".to_string())
                });
            tracing::warn!(%uri, %parent, "FileManager1.ShowItems unavailable; falling back to xdg-open parent");
            xdg_open(parent);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_xbel_extracts_entries_sorts_newest_skips_dotfiles_and_decodes_entities() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<xbel version="1.0"
      xmlns:bookmark="http://www.freedesktop.org/standards/desktop-bookmarks"
      xmlns:mime="http://www.freedesktop.org/standards/shared-mime-info">
  <bookmark href="file:///home/tester/Documents/Old%20Report.pdf" added="2026-01-01T10:00:00Z" modified="2026-01-02T10:00:00Z" visited="2026-01-03T10:00:00Z">
    <info>
      <metadata owner="http://freedesktop.org">
        <mime:mime-type type="application/pdf"/>
        <bookmark:applications>
          <bookmark:application name="Evince" exec="&apos;evince %u&apos;" modified="2026-01-02T10:00:00Z" count="1"/>
        </bookmark:applications>
      </metadata>
    </info>
  </bookmark>
  <bookmark href="file:///home/tester/.hidden_rc" added="2026-12-01T10:00:00Z" modified="2026-12-01T10:00:00Z" visited="2026-12-01T10:00:00Z">
    <info><metadata owner="http://freedesktop.org"><mime:mime-type type="text/plain"/></metadata></info>
  </bookmark>
  <bookmark href="file:///home/tester/Notes/A%20&amp;%20B.md" added="2026-05-01T08:00:00Z" modified="2026-05-02T09:00:00Z" visited="2026-05-02T09:00:00Z">
    <info><metadata owner="http://freedesktop.org"><mime:mime-type type="text/markdown"/></metadata></info>
  </bookmark>
  <bookmark href="https://example.com/ignored" added="2026-12-01T10:00:00Z" modified="2026-12-01T10:00:00Z" visited="2026-12-01T10:00:00Z"/>
</xbel>"#;

        let home = Path::new("/home/tester");
        let items = parse_xbel(xml, Some(home), false);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].name, "A & B.md");
        assert_eq!(items[0].short_parent, "~/Notes");
        assert_eq!(items[0].mime_type, "text/markdown");
        assert_eq!(items[1].name, "Old Report.pdf");
        assert_eq!(items[1].short_parent, "~/Documents");
        assert_eq!(items[1].mime_type, "application/pdf");
    }

    #[test]
    fn shorten_path_replaces_home_prefix() {
        let home = Path::new("/home/tester");
        assert_eq!(shorten_path(Path::new("/home/tester"), Some(home)), "~");
        assert_eq!(
            shorten_path(Path::new("/home/tester/Downloads/sub"), Some(home)),
            "~/Downloads/sub"
        );
        assert_eq!(
            shorten_path(Path::new("/etc/nixos"), Some(home)),
            "/etc/nixos"
        );
    }

    #[test]
    fn clear_recent_files_writes_empty_valid_xbel() {
        let dir = std::env::temp_dir().join(format!("aero-xbel-clear-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("recently-used.xbel");
        clear_recent_files_at(&path).unwrap();
        let raw = fs::read_to_string(&path).unwrap();
        assert!(raw.contains("<xbel version=\"1.0\""));
        assert!(parse_xbel(&raw, None, false).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
