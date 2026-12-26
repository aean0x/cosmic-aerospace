// SPDX-License-Identifier: GPL-3.0-only
//! CLI trigger parsing and the Unix-socket protocol between the `aero-alttab --next/--prev` trigger and the resident daemon.

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

use aero_common::peek::runtime_socket_path;

use crate::mru::Dir;

pub const SOCKET_NAME: &str = "aero-alttab.sock";

pub fn socket_path() -> Option<PathBuf> { runtime_socket_path(SOCKET_NAME) }

/// What this process invocation should do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command { Daemon, Trigger(Dir), Help }

pub fn parse_args<I: IntoIterator<Item = String>>(args: I) -> Result<Command, String> {
    let mut cmd = Command::Daemon;
    for a in args {
        let next = match a.as_str() {
            "--next" | "-n" | "next" => Command::Trigger(Dir::Next),
            "--prev" | "--previous" | "-p" | "prev" => Command::Trigger(Dir::Prev),
            "--daemon" => Command::Daemon,
            "--help" | "-h" => Command::Help,
            other => return Err(format!("unknown argument: {other}")),
        };
        if matches!(cmd, Command::Trigger(_)) && matches!(next, Command::Trigger(_)) { return Err("--next and --prev are mutually exclusive".into()); }
        cmd = next;
    }
    Ok(cmd)
}

pub fn encode(dir: Dir) -> &'static str { match dir { Dir::Next => "next\n", Dir::Prev => "prev\n" } }

pub fn decode(line: &str) -> Option<Dir> {
    match line.trim() { "next" => Some(Dir::Next), "prev" => Some(Dir::Prev), _ => None }
}

/// Send a trigger to the resident daemon. Returns false when no daemon is listening.
pub fn send_trigger(dir: Dir) -> bool {
    let Some(mut s) = socket_path().and_then(|p| UnixStream::connect(p).ok()) else { return false };
    let _ = s.set_write_timeout(Some(Duration::from_millis(200)));
    s.write_all(encode(dir).as_bytes()).is_ok() && s.flush().is_ok()
}

/// Read every trigger line from a connected client.
pub fn read_triggers(stream: &UnixStream) -> Vec<Dir> {
    let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
    let mut buf = String::new();
    let _ = stream.take(4096).read_to_string(&mut buf);
    buf.lines().filter_map(decode).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Result<Command, String> { parse_args(a.iter().map(|s| s.to_string())) }

    #[test]
    fn cli_arguments_select_daemon_or_trigger() {
        assert_eq!(args(&[]), Ok(Command::Daemon));
        assert_eq!(args(&["--daemon"]), Ok(Command::Daemon));
        assert_eq!(args(&["--next"]), Ok(Command::Trigger(Dir::Next)));
        assert_eq!(args(&["--prev"]), Ok(Command::Trigger(Dir::Prev)));
        assert_eq!(args(&["--previous"]), Ok(Command::Trigger(Dir::Prev)));
        assert_eq!(args(&["-h"]), Ok(Command::Help));
        assert!(args(&["--bogus"]).is_err());
        assert!(args(&["--next", "--prev"]).is_err());
    }

    #[test]
    fn ipc_lines_round_trip_and_reject_garbage() {
        for d in [Dir::Next, Dir::Prev] { assert_eq!(decode(encode(d)), Some(d)); }
        assert_eq!(decode("  prev "), Some(Dir::Prev));
        assert_eq!(decode("toggle"), None);
        assert_eq!(decode(""), None);
    }

    #[test]
    fn triggers_travel_over_a_unix_socket_pair() {
        let (a, b) = UnixStream::pair().unwrap();
        (&a).write_all(b"next\nprev\nnope\n").unwrap();
        drop(a);
        assert_eq!(read_triggers(&b), vec![Dir::Next, Dir::Prev]);
    }
}
