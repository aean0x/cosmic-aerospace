// SPDX-License-Identifier: GPL-3.0-only

mod app;
mod config;
mod reorder;
mod task_button;
mod thumbnail;
mod wayland;

fn main() -> cosmic::iced::Result {
    // Fast CLI IPC path for Win+1..9 global shortcuts (`aero-tasks --activate-slot N`):
    // connects to the running applet's event-driven Unix socket and exits immediately (<2ms).
    let mut args = std::env::args().skip(1);
    if let Some(flag) = args.next()
        && flag == "--activate-slot"
    {
        if let Some(slot_str) = args.next()
            && let Ok(slot) = slot_str.parse::<usize>()
        {
            let _ = aero_common::peek::send_activate_slot(slot);
        }
        return Ok(());
    }

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    cosmic::applet::run::<app::AeroTasks>(())
}
