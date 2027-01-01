// SPDX-License-Identifier: GPL-3.0-only

mod app;
mod history;
mod watch;

fn main() -> cosmic::iced::Result {
    aero_common::init_tracing!();
    aero_common::prefer_tiny_skia();
    cosmic::applet::run::<app::AeroClipboard>(())
}
