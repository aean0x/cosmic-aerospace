// SPDX-License-Identifier: GPL-3.0-only

mod app;
mod history;
mod watch;

fn main() -> cosmic::iced::Result {
    aero_common::init_tracing!();
    cosmic::applet::run::<app::AeroClipboard>(())
}
