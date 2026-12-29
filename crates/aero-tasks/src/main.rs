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
    // The taskbar is a shallow strip whose hover animation changes only one
    // button-sized region per frame. tiny-skia's softbuffer partial-damage path
    // measured much cheaper than full-surface wgpu redraws in isolated nested
    // captures (5.5-11% vs 16-22% CPU for the 150 ms warm-up/cool-down), so select
    // it unless the user pinned a backend explicitly.
    if std::env::var_os("ICED_BACKEND").is_none() {
        // SAFETY: called at process start before the executor or any applet threads exist.
        unsafe { std::env::set_var("ICED_BACKEND", "tiny-skia"); }
    }
    cosmic::applet::run::<app::AeroTasks>(())
}
