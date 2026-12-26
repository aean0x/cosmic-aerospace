// SPDX-License-Identifier: GPL-3.0-only
//! Bounded clipboard history: newest first, deduplicated by exact text, pinned entries survive "Clear".
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// Unpinned entries kept before the oldest unpinned one falls off the ring.
pub const MAX_UNPINNED: usize = 40;
/// Hard cap on stored text per entry (larger clips are ignored rather than truncated, so paste-back stays exact).
pub const MAX_TEXT_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipEntry {
    pub id: u64,
    pub text: String,
    pub pinned: bool,
    /// Unix seconds when the clip was last copied.
    pub copied_at: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct History {
    pub entries: Vec<ClipEntry>,
    next_id: u64,
}

pub fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl History {
    /// Records a clip. Returns true when the history changed.
    /// Empty/whitespace-only and oversized clips are ignored; a repeat moves the existing entry to the
    /// front of the unpinned run (pinned entries keep their place) and refreshes its timestamp.
    pub fn push(&mut self, text: &str, now: u64) -> bool {
        if text.trim().is_empty() || text.len() > MAX_TEXT_BYTES {
            return false;
        }
        if let Some(i) = self.entries.iter().position(|e| e.text == text) {
            let mut e = self.entries.remove(i);
            e.copied_at = now;
            let at = if e.pinned { i } else { self.first_unpinned() };
            self.entries.insert(at, e);
        } else {
            self.next_id += 1;
            let at = self.first_unpinned();
            self.entries.insert(at, ClipEntry { id: self.next_id, text: text.to_string(), pinned: false, copied_at: now });
        }
        self.trim();
        true
    }

    fn first_unpinned(&self) -> usize {
        self.entries.iter().position(|e| !e.pinned).unwrap_or(self.entries.len())
    }

    fn trim(&mut self) {
        let mut unpinned = 0;
        self.entries.retain(|e| {
            if e.pinned {
                return true;
            }
            unpinned += 1;
            unpinned <= MAX_UNPINNED
        });
    }

    /// Display order: pinned entries first (in their stored order), then unpinned newest first.
    pub fn ordered(&self) -> Vec<&ClipEntry> {
        let (pinned, rest): (Vec<_>, Vec<_>) = self.entries.iter().partition(|e| e.pinned);
        pinned.into_iter().chain(rest).collect()
    }

    pub fn toggle_pin(&mut self, id: u64) {
        if let Some(i) = self.entries.iter().position(|e| e.id == id) {
            let mut e = self.entries.remove(i);
            e.pinned = !e.pinned;
            // Newly pinned entries go to the end of the pinned run; unpinned ones to the top of the unpinned run.
            let at = if e.pinned { self.entries.iter().filter(|x| x.pinned).count() } else { self.first_unpinned() };
            self.entries.insert(at, e);
            self.trim();
        }
    }

    pub fn remove(&mut self, id: u64) {
        self.entries.retain(|e| e.id != id);
    }

    /// Drops every unpinned entry and keeps pinned ones.
    pub fn clear_unpinned(&mut self) {
        self.entries.retain(|e| e.pinned);
    }

    pub fn get(&self, id: u64) -> Option<&ClipEntry> {
        self.entries.iter().find(|e| e.id == id)
    }
}

/// One- or two-line preview: collapses runs of whitespace and caps the length on a char boundary.
pub fn preview(text: &str, max_chars: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max_chars {
        return flat;
    }
    let mut s: String = flat.chars().take(max_chars.saturating_sub(1)).collect();
    s.push('…');
    s
}

pub fn relative_time(then: u64, now: u64) -> String {
    let d = now.saturating_sub(then);
    match d {
        0..=44 => "just now".into(),
        45..=5399 => format!("{} min ago", ((d + 30) / 60).max(1)),
        5400..=86_399 => format!("{} h ago", (d + 1800) / 3600),
        _ => format!("{} d ago", (d + 43_200) / 86_400),
    }
}

pub fn history_path() -> PathBuf {
    let base = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state")
    });
    base.join("aerospace/clipboard-history.ron")
}

pub fn load(path: &Path) -> History {
    aero_common::load_ron_or_default(path)
}

pub fn save(path: &Path, h: &History) -> std::io::Result<()> {
    aero_common::save_ron_atomic(path, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(h: &History) -> Vec<&str> {
        h.ordered().iter().map(|e| e.text.as_str()).collect()
    }

    #[test]
    fn newest_clip_goes_first_and_repeats_move_to_front() {
        let mut h = History::default();
        for (i, t) in ["a", "b", "c"].iter().enumerate() {
            assert!(h.push(t, i as u64));
        }
        assert_eq!(texts(&h), ["c", "b", "a"]);
        h.push("a", 10);
        assert_eq!(texts(&h), ["a", "c", "b"]);
        assert_eq!(h.entries.len(), 3);
        assert_eq!(h.get(h.entries[0].id).unwrap().copied_at, 10);
    }

    #[test]
    fn empty_and_whitespace_only_clips_are_ignored() {
        let mut h = History::default();
        assert!(!h.push("", 0));
        assert!(!h.push("  \n\t ".replace("\\n", "\n").replace("\\t", "\t").as_str(), 0));
        assert!(h.entries.is_empty());
    }

    #[test]
    fn ring_is_bounded_and_drops_oldest_unpinned() {
        let mut h = History::default();
        h.push("keep", 0);
        let keep = h.entries[0].id;
        h.toggle_pin(keep);
        for i in 0..(MAX_UNPINNED + 5) {
            h.push(&format!("clip {i}"), i as u64 + 1);
        }
        assert_eq!(h.entries.iter().filter(|e| !e.pinned).count(), MAX_UNPINNED);
        assert!(h.get(keep).is_some(), "pinned entry must not be evicted");
        assert!(!h.entries.iter().any(|e| e.text == "clip 0"));
    }

    #[test]
    fn clear_preserves_pinned_and_pinned_sort_first() {
        let mut h = History::default();
        for t in ["a", "b", "c", "d"] {
            h.push(t, 0);
        }
        let b = h.entries.iter().find(|e| e.text == "b").unwrap().id;
        h.toggle_pin(b);
        assert_eq!(texts(&h), ["b", "d", "c", "a"]);
        h.clear_unpinned();
        assert_eq!(texts(&h), ["b"]);
        h.toggle_pin(b);
        assert!(!h.entries[0].pinned);
    }

    #[test]
    fn remove_deletes_single_entry_and_history_round_trips() {
        let mut h = History::default();
        h.push("one", 1);
        h.push("two", 2);
        let one = h.entries.iter().find(|e| e.text == "one").unwrap().id;
        h.remove(one);
        assert_eq!(texts(&h), ["two"]);
        let dir = std::env::temp_dir().join(format!("aero-clipboard-{}", std::process::id()));
        let path = dir.join("history.ron");
        save(&path, &h).unwrap();
        assert_eq!(load(&path), h);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn preview_normalizes_whitespace_and_truncates_on_char_boundary() {
        assert_eq!(preview("  hello\n\n  wörld\t!  ".replace("\\n", "\n").replace("\\t", "\t").as_str(), 40), "hello wörld !");
        assert_eq!(preview("äöüäöüäöü", 5), "äöüä…");
        assert_eq!(preview("short", 5), "short");
    }

    #[test]
    fn relative_time_buckets() {
        assert_eq!(relative_time(100, 110), "just now");
        assert_eq!(relative_time(0, 120), "2 min ago");
        assert_eq!(relative_time(0, 7200), "2 h ago");
        assert_eq!(relative_time(0, 3 * 86_400), "3 d ago");
    }
}
