// SPDX-License-Identifier: GPL-3.0-only
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{fs, io};
use crate::launch::xdg_open;
use crate::places::percent_decode_utf8;

const MAX_RECENT_FILES: usize = 50;
const EMPTY_XBEL: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<xbel version=\"1.0\"\n      xmlns:bookmark=\"http://www.freedesktop.org/standards/desktop-bookmarks\"\n      xmlns:mime=\"http://www.freedesktop.org/standards/shared-mime-info\">\n</xbel>\n";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentFile { pub uri: String, pub path: PathBuf, pub name: String, pub short_parent: String, pub mime_type: String, pub timestamp: String }
pub fn xbel_path() -> PathBuf { dirs::data_local_dir().unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into())).join(".local/share")).join("recently-used.xbel") }
pub fn shorten_path(path: &Path, home: Option<&Path>) -> String {
    if let Some(h) = home && let Ok(r) = path.strip_prefix(h) { return if r.as_os_str().is_empty() { "~".into() } else { format!("~/{}", r.to_string_lossy()) }; }
    path.to_string_lossy().into_owned()
}
fn unescape_xml(s: &str) -> String {
    if !s.contains('&') { return s.into(); }
    let (mut out, mut rest) = (String::with_capacity(s.len()), s);
    while let Some(a) = rest.find('&') {
        out.push_str(&rest[..a]); rest = &rest[a + 1..];
        let Some(semi) = rest.find(';') else { out.push('&'); break };
        let e = &rest[..semi];
        let ch = match e {
            "amp" => Some('&'), "lt" => Some('<'), "gt" => Some('>'), "quot" => Some('"'), "apos" => Some('\''),
            x if x.starts_with("#x") || x.starts_with("#X") => u32::from_str_radix(&x[2..], 16).ok().and_then(char::from_u32),
            x if x.starts_with('#') => x[1..].parse::<u32>().ok().and_then(char::from_u32), _ => None,
        };
        if let Some(c) = ch { out.push(c); } else { out.push('&'); out.push_str(e); out.push(';'); }
        rest = &rest[semi + 1..];
    }
    out.push_str(rest); out
}
fn extract_attr(tag: &str, name: &str) -> Option<String> {
    for q in ['"', '\''] {
        let pat = format!("{name}={q}");
        if let Some(s) = tag.find(&pat) && let Some(e) = tag[s + pat.len()..].find(q) { return Some(unescape_xml(&tag[s + pat.len()..s + pat.len() + e])); }
    }
    None
}
pub fn parse_xbel(xml: &str, home: Option<&Path>, check_exists: bool) -> Vec<RecentFile> {
    let (mut res, mut seen, mut cur) = (Vec::new(), HashSet::new(), xml);
    while let Some(oi) = cur.find("<bookmark") {
        let after = &cur[oi + 9..];
        let Some(c) = after.chars().next() else { break };
        if !c.is_ascii_whitespace() && c != '>' && c != '/' { cur = after; continue; }
        let Some(te) = after.find('>') else { break };
        let (ot, ao) = (&after[..te], &after[te + 1..]);
        let (body, next) = if ot.trim_end().ends_with('/') { ("", ao) } else if let Some(ci) = ao.find("</bookmark>") { (&ao[..ci], &ao[ci + 11..]) } else { (ao, "") };
        cur = next;
        let Some(uri) = extract_attr(ot, "href") else { continue };
        let Some(enc) = uri.strip_prefix("file://") else { continue };
        if !seen.insert(uri.clone()) { continue; }
        let path = PathBuf::from(percent_decode_utf8(enc));
        let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()).filter(|n| !n.is_empty() && !n.starts_with('.')) else { continue };
        if check_exists && !path.exists() { continue; }
        let short_parent = shorten_path(path.parent().unwrap_or_else(|| Path::new("/")), home);
        let timestamp = ["visited", "modified", "added"].into_iter().filter_map(|k| extract_attr(ot, k)).max().unwrap_or_default();
        let mime_type = body.find("<mime:mime-type").and_then(|p| body[p..].find('>').and_then(|e| extract_attr(&body[p..p + e], "type"))).unwrap_or_else(|| "application/octet-stream".into());
        res.push(RecentFile { uri, path, name, short_parent, mime_type, timestamp });
    }
    res.sort_by(|a, b| b.timestamp.cmp(&a.timestamp).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    res.truncate(MAX_RECENT_FILES); res
}
pub fn load_recent_files() -> Vec<RecentFile> { fs::read_to_string(xbel_path()).map_or_else(|_| Vec::new(), |x| parse_xbel(&x, dirs::home_dir().as_deref(), true)) }
pub fn clear_recent_files_at(path: &Path) -> io::Result<()> { aero_common::write_atomic(path, EMPTY_XBEL) }
pub fn clear_recent_files() -> io::Result<()> { clear_recent_files_at(&xbel_path()) }
pub fn show_in_file_manager(uri: String) {
    tokio::spawn(async move {
        let ok = tokio::time::timeout(Duration::from_millis(1000), async {
            let c = zbus::Connection::session().await?;
            let p = zbus::Proxy::new(&c, "org.freedesktop.FileManager1", "/org/freedesktop/FileManager1", "org.freedesktop.FileManager1").await?;
            let _: () = p.call("ShowItems", &(vec![uri.as_str()], "")).await?;
            Ok::<(), zbus::Error>(())
        }).await.is_ok_and(|r| r.is_ok());
        if !ok {
            let par = uri.strip_prefix("file://").map(percent_decode_utf8).and_then(|p| Path::new(&p).parent().map(|d| d.to_string_lossy().into_owned())).unwrap_or_else(|| dirs::home_dir().map_or_else(|| "/".into(), |h| h.to_string_lossy().into_owned()));
            xdg_open(par);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn parse_xbel_extracts_entries_sorts_newest_skips_dotfiles_and_decodes_entities() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?><xbel version="1.0"><bookmark href="file:///home/tester/Documents/Old%20Report.pdf" added="2026-01-01T10:00:00Z" modified="2026-01-02T10:00:00Z" visited="2026-01-03T10:00:00Z"><info><metadata><mime:mime-type type="application/pdf"/></metadata></info></bookmark><bookmark href="file:///home/tester/.hidden_rc" visited="2026-12-01T10:00:00Z"/><bookmark href="file:///home/tester/Notes/A%20&amp;%20B.md" modified="2026-05-02T09:00:00Z"><info><metadata><mime:mime-type type="text/markdown"/></metadata></info></bookmark><bookmark href="https://example.com/ignored" visited="2026-12-01T10:00:00Z"/></xbel>"#;
        let items = parse_xbel(xml, Some(Path::new("/home/tester")), false);
        assert_eq!((items.len(), items[0].name.as_str(), items[0].short_parent.as_str(), items[0].mime_type.as_str(), items[1].name.as_str(), items[1].short_parent.as_str(), items[1].mime_type.as_str()), (2, "A & B.md", "~/Notes", "text/markdown", "Old Report.pdf", "~/Documents", "application/pdf"));
    }
    #[test] fn shorten_path_replaces_home_prefix() {
        let h = Some(Path::new("/home/tester"));
        assert_eq!((shorten_path(Path::new("/home/tester"), h), shorten_path(Path::new("/home/tester/Downloads/sub"), h), shorten_path(Path::new("/etc/nixos"), h)), ("~".into(), "~/Downloads/sub".into(), "/etc/nixos".into()));
    }
    #[test] fn clear_recent_files_writes_empty_valid_xbel() {
        let dir = std::env::temp_dir().join(format!("aero-xbel-clear-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir); let path = dir.join("recently-used.xbel");
        clear_recent_files_at(&path).unwrap();
        let raw = fs::read_to_string(&path).unwrap();
        assert!(raw.contains("<xbel version=\"1.0\"") && parse_xbel(&raw, None, false).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
