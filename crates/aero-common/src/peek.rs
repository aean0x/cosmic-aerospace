// SPDX-License-Identifier: GPL-3.0-only
use std::io::{self, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub fn runtime_socket_path(name: &str) -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty()).map(|d| PathBuf::from(d).join(name))
}
pub fn aero_peek_socket_path() -> Option<PathBuf> { runtime_socket_path("aero-peek.sock") }
pub fn aero_tasks_slot_socket_path() -> Option<PathBuf> { runtime_socket_path("aero-tasks-slot.sock") }
fn sanitize(s: &str) -> String { s.chars().map(|c| if matches!(c, '\t' | '\r' | '\n') { ' ' } else { c }).collect() }
pub fn format_peek_window_command(id: &str, app_id: &str, title: &str) -> String {
    format!("peek_window {}\t{}\t{}\n", sanitize(id), sanitize(app_id), sanitize(title))
}
pub fn send_unix_line(path: Option<PathBuf>, line: &str) -> bool {
    let Some(mut s) = path.and_then(|p| UnixStream::connect(p).ok()) else { return false };
    let _ = s.set_write_timeout(Some(Duration::from_millis(50)));
    s.write_all(line.as_bytes()).is_ok() && s.flush().is_ok()
}
pub fn insert_unix_listener_source<'l, D: 'static>(
    handle: &cosmic::cctk::sctk::reexports::calloop::LoopHandle<'l, D>,
    sock: &Path,
    mut on_client: impl FnMut(UnixStream, &mut D) + 'l,
) -> io::Result<()> {
    let _ = std::fs::remove_file(sock);
    let listener = UnixListener::bind(sock)?;
    let _ = listener.set_nonblocking(true);
    handle
        .insert_source(
            cosmic::cctk::sctk::reexports::calloop::generic::Generic::new(
                listener,
                cosmic::cctk::sctk::reexports::calloop::Interest::READ,
                cosmic::cctk::sctk::reexports::calloop::Mode::Level,
            ),
            move |_, l, st| {
                let l = unsafe { l.get_mut() };
                while let Ok((s, _)) = l.accept() { on_client(s, st); }
                Ok(cosmic::cctk::sctk::reexports::calloop::PostAction::Continue)
            },
        )
        .map(|_| ())
        .map_err(|e| io::Error::other(e.to_string()))
}
pub fn send_peek_window(id: &str, app_id: &str, title: &str) { send_unix_line(aero_peek_socket_path(), &format_peek_window_command(id, app_id, title)); }
pub fn send_peek_desktop() { send_unix_line(aero_peek_socket_path(), "peek_desktop\n"); }
pub fn send_peek_clear() { send_unix_line(aero_peek_socket_path(), "clear\n"); }
pub fn send_activate_slot(slot: usize) -> bool { (1..=9).contains(&slot) && send_unix_line(aero_tasks_slot_socket_path(), &format!("slot {slot}\n")) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn peek_window_command_sanitizes_delimiters() {
        let cmd = format_peek_window_command("id\t1", "org.app\nid", "My\r\nWindow\tTitle");
        assert_eq!(cmd, "peek_window id 1\torg.app id\tMy  Window Title\n");
        assert_eq!((cmd.matches('\t').count(), cmd.matches('\n').count()), (2, 1));
    }
}
