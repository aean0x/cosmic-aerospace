// SPDX-License-Identifier: GPL-3.0-only
//! Taskbar button origins for minimize/unminimize animations.
//!
//! `aero-tasks` publishes each visible window's button rectangle (applet-local logical
//! pixels) to `$XDG_RUNTIME_DIR/aero-minimize.sock`, which `cosmic-comp` offsets by the
//! `aero-tasks` applet rectangle registered through `set_rectangle`. Only changed or
//! removed rectangles are sent, so steady-state layout produces no IPC.

use std::collections::{BTreeMap, HashMap};

use crate::peek::{runtime_socket_path, send_unix_line};

pub const AERO_MINIMIZE_SOCKET_NAME: &str = "aero-minimize.sock";

/// Applet-local button rectangle `(x, y, w, h)` in logical pixels.
pub type ButtonRect = (i32, i32, i32, i32);

pub fn aero_minimize_socket_path() -> Option<std::path::PathBuf> {
    runtime_socket_path(AERO_MINIMIZE_SOCKET_NAME)
}

pub fn format_rect_command(id: &str, (x, y, w, h): ButtonRect) -> String {
    format!("rect {} {x} {y} {w} {h}\n", id)
}

pub fn format_clear_command(id: &str) -> String {
    format!("clear {}\n", id)
}

/// Lines that move `last` to `next`: `rect` for new/changed ids, `clear` for removed ids.
/// Output order is deterministic (sorted by identifier).
pub fn diff_button_rects(last: &HashMap<String, ButtonRect>, next: &HashMap<String, ButtonRect>) -> Vec<String> {
    let next_sorted: BTreeMap<&String, &ButtonRect> = next.iter().collect();
    let mut lines = Vec::new();
    for (id, rect) in next_sorted {
        if last.get(id) != Some(rect) {
            lines.push(format_rect_command(id, *rect));
        }
    }
    let mut removed: Vec<&String> = last.keys().filter(|id| !next.contains_key(*id)).collect();
    removed.sort();
    lines.extend(removed.into_iter().map(|id| format_clear_command(id)));
    lines
}

/// Sends `lines` as one connection. Returns `false` if the compositor socket is unavailable.
pub fn send_minimize_lines(lines: &[String]) -> bool {
    lines.is_empty() || send_unix_line(aero_minimize_socket_path(), &lines.concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(items: &[(&str, ButtonRect)]) -> HashMap<String, ButtonRect> {
        items.iter().map(|(id, r)| (id.to_string(), *r)).collect()
    }

    #[test]
    fn rect_and_clear_commands_serialize_one_line_each() {
        assert_eq!(format_rect_command("abc-1", (4, 0, 160, 40)), "rect abc-1 4 0 160 40\n");
        assert_eq!(format_clear_command("abc-1"), "clear abc-1\n");
    }

    #[test]
    fn diff_only_emits_changed_new_and_removed_rects() {
        let last = map(&[("a", (0, 0, 60, 40)), ("b", (62, 0, 60, 40)), ("gone", (124, 0, 60, 40))]);
        let next = map(&[("a", (0, 0, 60, 40)), ("b", (62, 0, 160, 40)), ("c", (224, 0, 60, 40))]);
        assert_eq!(
            diff_button_rects(&last, &next),
            vec!["rect b 62 0 160 40\n", "rect c 224 0 60 40\n", "clear gone\n"]
        );
        assert!(diff_button_rects(&next, &next).is_empty(), "unchanged layout must send nothing");
    }
}
