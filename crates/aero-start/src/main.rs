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

use std::path::PathBuf;

pub fn toggle_socket_path() -> Option<PathBuf> {
    aero_common::peek::runtime_socket_path("aero-start.sock")
}

fn main() -> cosmic::iced::Result {
    if std::env::args().skip(1).any(|a| a == "--toggle") {
        aero_common::peek::send_unix_line(toggle_socket_path(), "toggle\n");
        return Ok(());
    }
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();
    cosmic::applet::run::<app::AeroStart>(())
}
