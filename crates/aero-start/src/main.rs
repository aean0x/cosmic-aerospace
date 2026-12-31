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

#[derive(Debug, PartialEq, Eq)]
enum Cli {
    RunApplet,
    Toggle,
    Version,
    Help,
}

fn parse_cli(mut args: impl Iterator<Item = String>) -> Result<Cli, String> {
    match args.next().as_deref() {
        None => Ok(Cli::RunApplet),
        Some("--toggle") => Ok(Cli::Toggle),
        Some("--version" | "-V") => Ok(Cli::Version),
        Some("--help" | "-h") => Ok(Cli::Help),
        Some(other) => Err(other.to_owned()),
    }
}

fn main() -> cosmic::iced::Result {
    match parse_cli(std::env::args().skip(1)) {
        Ok(Cli::RunApplet) => {}
        Ok(Cli::Toggle) => {
            aero_common::peek::send_unix_line(toggle_socket_path(), "toggle\n");
            return Ok(());
        }
        Ok(Cli::Version) => {
            println!("aero-start {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        Ok(Cli::Help) => {
            println!(
                "Usage: aero-start [--toggle]\n\n  --toggle   Toggle the Start menu of the running applet.\n  --version  Print the version."
            );
            return Ok(());
        }
        Err(arg) => {
            eprintln!("aero-start: unknown argument: {arg}");
            std::process::exit(2);
        }
    }
    aero_common::init_tracing!();
    cosmic::applet::run::<app::AeroStart>(())
}

#[cfg(test)]
mod cli_tests {
    use super::{Cli, parse_cli};

    fn parse(args: &[&str]) -> Result<Cli, String> {
        parse_cli(args.iter().map(|arg| (*arg).to_owned()))
    }

    #[test]
    fn parses_supported_cli_forms() {
        assert_eq!(parse(&[]), Ok(Cli::RunApplet));
        assert_eq!(parse(&["--toggle"]), Ok(Cli::Toggle));
        assert_eq!(parse(&["--version"]), Ok(Cli::Version));
        assert_eq!(parse(&["-V"]), Ok(Cli::Version));
        assert_eq!(parse(&["--help"]), Ok(Cli::Help));
        assert_eq!(parse(&["-h"]), Ok(Cli::Help));
        assert_eq!(parse(&["--bogus"]), Err("--bogus".to_owned()));
    }
}
