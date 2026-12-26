// SPDX-License-Identifier: GPL-3.0-only
//! `aero-alttab`: resident Windows 7 Aero Alt-Tab daemon, plus the fast `--next` / `--prev` trigger
//! that COSMIC's `WindowSwitcher` / `WindowSwitcherPrevious` shortcuts spawn.

mod app;
mod ipc;
mod mru;
mod wayland;

use std::time::{Duration, Instant};

use ipc::Command;

fn main() -> cosmic::iced::Result {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();
    match ipc::parse_args(std::env::args().skip(1)) {
        Ok(Command::Trigger(dir)) => {
            if ipc::send_trigger(dir) { return Ok(()); }
            // No resident daemon yet: start one detached, then deliver the trigger once its socket is up.
            if let Ok(exe) = std::env::current_exe() {
                let mut cmd = std::process::Command::new(exe);
                cmd.arg("--daemon").stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
                let _ = cmd.spawn();
            }
            let t0 = Instant::now();
            while t0.elapsed() < Duration::from_secs(3) {
                if ipc::send_trigger(dir) { return Ok(()); }
                std::thread::sleep(Duration::from_millis(10));
            }
            eprintln!("aero-alttab: resident daemon did not start");
            std::process::exit(1);
        }
        Ok(Command::Help) => {
            println!("Usage: aero-alttab [--daemon | --next | --prev]\n\n  --daemon  run the resident Alt-Tab daemon (default)\n  --next    open the switcher / cycle forward (Alt+Tab)\n  --prev    open the switcher / cycle backward (Alt+Shift+Tab)");
            Ok(())
        }
        Ok(Command::Daemon) => {
            // Single instance: if another daemon already answers on the socket, exit quietly.
            if ipc::socket_path().is_some_and(|p| std::os::unix::net::UnixStream::connect(p).is_ok()) {
                tracing::info!("aero-alttab: daemon already running");
                return Ok(());
            }
            let settings = cosmic::app::Settings::default().no_main_window(true).exit_on_close(false).transparent(true);
            cosmic::app::run::<app::AeroAltTab>(settings, ())
        }
        Err(e) => {
            eprintln!("aero-alttab: {e}");
            std::process::exit(2);
        }
    }
}
