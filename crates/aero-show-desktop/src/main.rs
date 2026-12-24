// SPDX-License-Identifier: GPL-3.0-only

mod app;
mod corner_hitbox;
mod wayland;

fn main() -> cosmic::iced::Result {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();
    cosmic::applet::run::<app::AeroShowDesktop>(())
}
