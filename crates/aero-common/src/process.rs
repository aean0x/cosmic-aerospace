// SPDX-License-Identifier: GPL-3.0-only
use std::io;
use std::process::Command;

pub fn spawn_and_reap(command: &mut Command) -> io::Result<()> {
    let mut child = command.spawn()?;
    let _ = std::thread::Builder::new().name("aero-child-reaper".into()).spawn(move || { let _ = child.wait(); });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn child_pids() -> Vec<u32> {
        let me = std::process::id().to_string();
        std::fs::read_dir("/proc").unwrap().filter_map(|e| e.ok()?.file_name().to_str()?.parse::<u32>().ok())
            .filter(|pid| std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()
                .and_then(|s| { let mut f = s.rsplit_once(") ")?.1.split_whitespace(); Some(f.next()? == "Z" && f.next()? == me) }).unwrap_or(false))
            .collect()
    }
    #[test]
    fn spawn_and_reap_leaves_no_zombies() {
        for _ in 0..5 { spawn_and_reap(&mut Command::new("true")).unwrap(); }
        for _ in 0..50 { if child_pids().is_empty() { return; } std::thread::sleep(std::time::Duration::from_millis(20)); }
        panic!("zombie children left behind: {:?}", child_pids());
    }
}
