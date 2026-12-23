// SPDX-License-Identifier: GPL-3.0-only

mod app;
mod avatar;
mod catalog;
mod config;
mod hover_aim;
mod launch;
mod launcher;
mod nav;
mod orb;
mod orb_bleed;
mod places;
mod power;
mod recent_files;
mod theme;
mod view;

use std::io::Write;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

pub fn toggle_socket_path() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(|dir| PathBuf::from(dir).join("aero-start.sock"))
}

fn send_toggle_ipc() {
    let Some(path) = toggle_socket_path() else {
        return;
    };
    if let Ok(mut stream) = UnixStream::connect(&path) {
        let _ = stream.set_write_timeout(Some(Duration::from_millis(50)));
        let _ = stream.write_all(b"toggle\n");
        let _ = stream.flush();
    }
}

fn main() -> cosmic::iced::Result {
    // Fast <2ms CLI IPC path for COSMIC Shortcuts (`aero-start --toggle`),
    // mirroring `crates/aero-tasks/src/main.rs`.
    if std::env::args().skip(1).any(|arg| arg == "--toggle") {
        send_toggle_ipc();
        return Ok(());
    }

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    cosmic::applet::run::<app::AeroStart>(())
}
