// SPDX-License-Identifier: GPL-3.0-only

mod app;
mod config;
mod hover;
mod reorder;
mod task_button;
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
    aero_common::init_tracing!();
    cosmic::applet::run::<app::AeroTasks>(())
}
