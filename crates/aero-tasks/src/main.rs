// SPDX-License-Identifier: GPL-3.0-only

mod app;
mod preview_glass;
mod config;
mod reorder;
mod task_button;
mod thumbnail;
mod urgency;
mod wayland;

fn main() -> cosmic::iced::Result {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("--activate-slot") {
        if let Some(slot) = args.next().and_then(|s| s.parse::<usize>().ok()) {
            let _ = aero_common::peek::send_activate_slot(slot);
        }
        return Ok(());
    }
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();
    cosmic::applet::run::<app::AeroTasks>(())
}
