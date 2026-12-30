// SPDX-License-Identifier: GPL-3.0-only
use std::path::{Path, PathBuf};
use std::{fs, io};
use crate::save_ron_atomic;

pub const COSMIC_APPLIST_CONFIG_ID: &str = "com.system76.CosmicAppList";
const APP_FILES: &str = "com.system76.CosmicFiles";
const APP_TERM: &str = "com.system76.CosmicTerm";
const APP_FIREFOX: &str = "firefox";
pub const DEFAULT_TASKBAR_PINS: &[&str] = &[APP_FILES, APP_TERM, APP_FIREFOX];
pub const DEFAULT_START_FAVORITES: &[&str] = &[APP_FIREFOX, APP_FILES, APP_TERM, "com.system76.CosmicEdit", "com.system76.CosmicSettings"];

pub fn default_pinned_tasks() -> Vec<String> { DEFAULT_TASKBAR_PINS.iter().map(|&s| String::from(s)).collect() }
pub fn xdg_config_dir() -> PathBuf {
    std::env::var("XDG_CONFIG_HOME").ok().filter(|s| !s.is_empty()).map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into())).join(".config"))
}
pub fn pinned_tasks_path() -> PathBuf { xdg_config_dir().join("aerospace/pinned-tasks.ron") }
pub fn cosmic_applist_favorites_path() -> PathBuf { xdg_config_dir().join("cosmic").join(COSMIC_APPLIST_CONFIG_ID).join("v1/favorites") }
pub fn dedupe_pins(pins: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(pins.len());
    for id in pins {
        let t = id.trim();
        if !t.is_empty() && !out.iter().any(|x| x.eq_ignore_ascii_case(t)) { out.push(t.to_string()); }
    }
    out
}
pub fn load_pinned_tasks_from(aero: &Path, cosmic: &Path) -> Vec<String> {
    [aero, cosmic].into_iter().find_map(|p| fs::read_to_string(p).ok().and_then(|s| ron::from_str::<Vec<String>>(&s).ok()))
        .map(dedupe_pins).unwrap_or_else(default_pinned_tasks)
}
pub fn load_pinned_tasks() -> Vec<String> { load_pinned_tasks_from(&pinned_tasks_path(), &cosmic_applist_favorites_path()) }
pub fn save_pinned_tasks_to(pins: &[String], aero: &Path, cosmic: &Path) -> io::Result<()> {
    let cleaned = dedupe_pins(pins.to_vec());
    save_ron_atomic(aero, &cleaned)?;
    let _ = save_ron_atomic(cosmic, &cleaned);
    Ok(())
}
pub fn save_pinned_tasks(pins: &[String]) -> io::Result<()> { save_pinned_tasks_to(pins, &pinned_tasks_path(), &cosmic_applist_favorites_path()) }
pub fn is_pinned_task(pins: &[String], app_id: &str) -> bool { pins.iter().any(|p| p.eq_ignore_ascii_case(app_id)) }
pub fn toggle_pinned_task_in(app_id: &str, aero: &Path, cosmic: &Path) -> io::Result<(Vec<String>, bool)> {
    let mut pins = load_pinned_tasks_from(aero, cosmic);
    let now = match pins.iter().position(|p| p.eq_ignore_ascii_case(app_id)) {
        Some(pos) => { pins.remove(pos); false }
        None => { pins.push(app_id.to_string()); true }
    };
    save_pinned_tasks_to(&pins, aero, cosmic)?;
    Ok((pins, now))
}
pub fn toggle_pinned_task(app_id: &str) -> io::Result<(Vec<String>, bool)> { toggle_pinned_task_in(app_id, &pinned_tasks_path(), &cosmic_applist_favorites_path()) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn toggle_and_roundtrip_pinned_tasks() {
        let dir = std::env::temp_dir().join(format!("aero-pins-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let (aero, cosmic) = (dir.join("pinned-tasks.ron"), dir.join("favorites"));
        let init = load_pinned_tasks_from(&aero, &cosmic);
        assert!(is_pinned_task(&init, "firefox") && !is_pinned_task(&init, "com.system76.CosmicEdit"));
        let (p1, ok1) = toggle_pinned_task_in("com.system76.CosmicEdit", &aero, &cosmic).unwrap();
        assert!(ok1 && is_pinned_task(&p1, "com.system76.cosmicedit") && aero.is_file() && cosmic.is_file() && load_pinned_tasks_from(&aero, &cosmic) == p1);
        let (p2, ok2) = toggle_pinned_task_in("FIREFOX", &aero, &cosmic).unwrap();
        assert!(!ok2 && !is_pinned_task(&p2, "firefox") && is_pinned_task(&p2, "com.system76.CosmicEdit"));
        let _ = fs::remove_dir_all(&dir);
    }
}
