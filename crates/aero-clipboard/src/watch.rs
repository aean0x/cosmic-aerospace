// SPDX-License-Identifier: GPL-3.0-only
//! Event-driven Wayland clipboard watcher built on wl-paste --watch (wl-clipboard).
//! wl-paste blocks on data-control events, so the applet uses zero CPU while the clipboard is idle.
//! Each record on stdout is a decimal byte length, a newline, then exactly that many bytes.
use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

use cosmic::iced::futures::{SinkExt, StreamExt, channel::mpsc};
use cosmic::iced::{Subscription, stream};

use crate::history::MAX_TEXT_BYTES;

const WATCH_SCRIPT: &str = r#"
types=$(wl-paste --list-types 2>/dev/null)
case "$types" in *x-kde-passwordManagerHint*|*application/x-nspasteboard-concealed-type*) exit 0 ;; esac
tmp=$(mktemp) || exit 0
head -c 262145 > "$tmp"
len=$(wc -c < "$tmp")
printf '%s\n' "$len"
cat "$tmp"
rm -f "$tmp"
"#;

/// Kills the watcher process group when the subscription stream is dropped.
struct Watcher(Arc<Mutex<Option<Child>>>);
impl Drop for Watcher {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.0.lock() && let Some(mut child) = guard.take() {
            let _ = Command::new("kill").args(["-TERM", &format!("-{}", child.id())]).stdout(Stdio::null()).stderr(Stdio::null()).status();
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn spawn() -> std::io::Result<(Child, std::process::ChildStdout)> {
    let mut child = Command::new("wl-paste")
        .args(["--type", "text", "--watch", "sh", "-c", WATCH_SCRIPT])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()?;
    let out = child.stdout.take().expect("piped stdout");
    Ok((child, out))
}

fn read_record(r: &mut impl BufRead) -> Option<String> {
    let mut line = String::new();
    if r.read_line(&mut line).ok()? == 0 {
        return None;
    }
    let len: usize = line.trim().parse().ok()?;
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf).ok()?;
    if len > MAX_TEXT_BYTES {
        return Some(String::new());
    }
    Some(String::from_utf8_lossy(&buf).into_owned())
}

pub fn subscription() -> Subscription<String> {
    Subscription::run_with("aero-clipboard-watch", |_| {
        stream::channel(8, |mut out: mpsc::Sender<String>| async move {
            let (child, stdout) = match spawn() {
                Ok(v) => v,
                Err(e) => {
                    tracing::warn!("aero-clipboard: cannot start wl-paste --watch: {e}");
                    return;
                }
            };
            let _guard = Watcher(Arc::new(Mutex::new(Some(child))));
            let (tx, mut rx) = mpsc::channel::<String>(8);
            std::thread::Builder::new().name("aero-clipboard-watch".into()).spawn(move || {
                let mut reader = BufReader::new(stdout);
                let mut tx = tx;
                while let Some(text) = read_record(&mut reader) {
                    if tx.try_send(text).is_err() && tx.is_closed() {
                        break;
                    }
                }
            }).ok();
            while let Some(text) = rx.next().await {
                if out.send(text).await.is_err() {
                    break;
                }
            }
        })
    })
}

/// Puts text back on the Wayland clipboard. wl-copy forks to serve the selection and returns.
pub fn copy_to_clipboard(text: &str) {
    let text = text.to_owned();
    let _ = std::thread::Builder::new().name("aero-clipboard-copy".into()).spawn(move || {
        let mut child = match Command::new("wl-copy").args(["--type", "text/plain;charset=utf-8"])
            .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()
        {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!("aero-clipboard: cannot run wl-copy: {e}");
                return;
            }
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(text.as_bytes());
        }
        let _ = child.wait();
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn records_are_length_prefixed_and_keep_embedded_newlines() {
        let input = b"5\nhello3\na\nb";
        let mut r = BufReader::new(&input[..]);
        assert_eq!(read_record(&mut r).as_deref(), Some("hello"));
        assert_eq!(read_record(&mut r).as_deref(), Some("a\nb"));
        assert_eq!(read_record(&mut r), None);
    }
}
