// SPDX-License-Identifier: GPL-3.0-only

use std::io::Write;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

const PEEK_SOCKET_NAME: &str = "aero-peek.sock";
const SLOT_SOCKET_NAME: &str = "aero-tasks-slot.sock";

/// Returns `$XDG_RUNTIME_DIR/aero-peek.sock` when `XDG_RUNTIME_DIR` is available.
pub fn aero_peek_socket_path() -> Option<PathBuf> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")?;
    if dir.is_empty() {
        return None;
    }
    Some(PathBuf::from(dir).join(PEEK_SOCKET_NAME))
}

/// Returns `$XDG_RUNTIME_DIR/aero-tasks-slot.sock` when `XDG_RUNTIME_DIR` is available.
pub fn aero_tasks_slot_socket_path() -> Option<PathBuf> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")?;
    if dir.is_empty() {
        return None;
    }
    Some(PathBuf::from(dir).join(SLOT_SOCKET_NAME))
}

fn sanitize_field(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '\t' | '\r' | '\n' => ' ',
            _ => c,
        })
        .collect()
}

pub fn format_peek_window_command(identifier: &str, app_id: &str, title: &str) -> String {
    format!(
        "peek_window {}\t{}\t{}\n",
        sanitize_field(identifier),
        sanitize_field(app_id),
        sanitize_field(title),
    )
}

fn send_unix_line(path: Option<PathBuf>, line: &str) {
    let Some(path) = path else {
        return;
    };
    let Ok(mut stream) = UnixStream::connect(path) else {
        return;
    };
    let _ = stream.set_write_timeout(Some(Duration::from_millis(50)));
    let _ = stream.write_all(line.as_bytes());
    let _ = stream.flush();
}

/// Requests `cosmic-comp`'s Aero Peek hook to spotlight a single window while turning other
/// windows into translucent glass ghosts. Silent no-op if the compositor hook is absent.
pub fn send_peek_window(identifier: &str, app_id: &str, title: &str) {
    let cmd = format_peek_window_command(identifier, app_id, title);
    send_unix_line(aero_peek_socket_path(), &cmd);
}

/// Requests `cosmic-comp`'s Aero Peek hook to peek the desktop (all windows become glass ghosts).
pub fn send_peek_desktop() {
    send_unix_line(aero_peek_socket_path(), "peek_desktop\n");
}

/// Clears any active Aero Peek state in `cosmic-comp` immediately.
pub fn send_peek_clear() {
    send_unix_line(aero_peek_socket_path(), "clear\n");
}

/// Sends a 1-based taskbar slot activation (`1..=9`) to the running `aero-tasks` applet.
pub fn send_activate_slot(slot_1based: usize) -> bool {
    if !(1..=9).contains(&slot_1based) {
        return false;
    }
    let Some(path) = aero_tasks_slot_socket_path() else {
        return false;
    };
    let Ok(mut stream) = UnixStream::connect(path) else {
        return false;
    };
    let _ = stream.set_write_timeout(Some(Duration::from_millis(50)));
    let cmd = format!("slot {slot_1based}\n");
    stream.write_all(cmd.as_bytes()).is_ok() && stream.flush().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peek_window_command_sanitizes_delimiters() {
        let cmd = format_peek_window_command("id\t1", "org.app\nid", "My\r\nWindow\tTitle");
        assert_eq!(cmd, "peek_window id 1\torg.app id\tMy  Window Title\n");
        assert_eq!(cmd.matches('\t').count(), 2);
        assert_eq!(cmd.matches('\n').count(), 1);
    }
}
