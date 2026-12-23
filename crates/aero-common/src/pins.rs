// SPDX-License-Identifier: GPL-3.0-only

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::write_atomic;
/// Default pinned taskbar apps when no user config exists yet.
pub fn default_pinned_tasks() -> Vec<String> {
    vec![
        "com.system76.CosmicFiles".to_string(),
        "com.system76.CosmicTerm".to_string(),
        "firefox".to_string(),
    ]
}

pub fn xdg_config_dir() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME")
        && !xdg.is_empty()
    {
        return PathBuf::from(xdg);
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home).join(".config")
}

/// COSMIC Aerospace pinned taskbar apps file (`~/.config/aerospace/pinned-tasks.ron`).
pub fn pinned_tasks_path() -> PathBuf {
    xdg_config_dir()
        .join("aerospace")
        .join("pinned-tasks.ron")
}

/// Native COSMIC app list favorites key (`~/.config/cosmic/com.system76.CosmicAppList/v1/favorites`).
pub fn cosmic_applist_favorites_path() -> PathBuf {
    xdg_config_dir()
        .join("cosmic")
        .join("com.system76.CosmicAppList")
        .join("v1")
        .join("favorites")
}

fn read_ron_list(path: &Path) -> Option<Vec<String>> {
    let raw = fs::read_to_string(path).ok()?;
    let list: Vec<String> = ron::from_str(&raw).ok()?;
    Some(dedupe_pins(list))
}

pub fn dedupe_pins(pins: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(pins.len());
    for id in pins {
        let trimmed = id.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !out.iter().any(|x| x.eq_ignore_ascii_case(trimmed)) {
            out.push(trimmed.to_string());
        }
    }
    out
}

pub fn load_pinned_tasks_from(aero_path: &Path, cosmic_path: &Path) -> Vec<String> {
    if let Some(list) = read_ron_list(aero_path) {
        return list;
    }
    if let Some(list) = read_ron_list(cosmic_path) {
        return list;
    }
    default_pinned_tasks()
}

/// Loads pinned taskbar app IDs from `pinned-tasks.ron`, falling back to
/// COSMIC's native `CosmicAppList/v1/favorites`, then defaults.
pub fn load_pinned_tasks() -> Vec<String> {
    load_pinned_tasks_from(&pinned_tasks_path(), &cosmic_applist_favorites_path())
}

pub fn save_pinned_tasks_to(
    pins: &[String],
    aero_path: &Path,
    cosmic_path: &Path,
) -> io::Result<()> {
    let cleaned = dedupe_pins(pins.to_vec());
    let ron_str = ron::ser::to_string_pretty(&cleaned, ron::ser::PrettyConfig::default())
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
    write_atomic(aero_path, &format!("{ron_str}\n"))?;
    // Mirror into COSMIC's native CosmicAppList favorites key so aero-tasks'
    // cosmic_config watcher picks up pin/unpin changes immediately with 0% idle CPU.
    let _ = write_atomic(cosmic_path, &format!("{ron_str}\n"));
    Ok(())
}

/// Persists pinned taskbar app IDs to both `pinned-tasks.ron` and
/// COSMIC's native `CosmicAppList/v1/favorites`.
pub fn save_pinned_tasks(pins: &[String]) -> io::Result<()> {
    save_pinned_tasks_to(pins, &pinned_tasks_path(), &cosmic_applist_favorites_path())
}

pub fn is_pinned_task(pins: &[String], app_id: &str) -> bool {
    pins.iter().any(|p| p.eq_ignore_ascii_case(app_id))
}

pub fn toggle_pinned_task_in(
    app_id: &str,
    aero_path: &Path,
    cosmic_path: &Path,
) -> io::Result<(Vec<String>, bool)> {
    let mut pins = load_pinned_tasks_from(aero_path, cosmic_path);
    let now_pinned = if let Some(pos) = pins.iter().position(|p| p.eq_ignore_ascii_case(app_id)) {
        pins.remove(pos);
        false
    } else {
        pins.push(app_id.to_string());
        true
    };
    save_pinned_tasks_to(&pins, aero_path, cosmic_path)?;
    Ok((pins, now_pinned))
}

/// Toggles `app_id` in the pinned taskbar list and persists the result.
/// Returns `(updated_pins, is_now_pinned)`.
pub fn toggle_pinned_task(app_id: &str) -> io::Result<(Vec<String>, bool)> {
    toggle_pinned_task_in(
        app_id,
        &pinned_tasks_path(),
        &cosmic_applist_favorites_path(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_and_roundtrip_pinned_tasks() {
        let dir = std::env::temp_dir().join(format!("aero-pins-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let aero_path = dir.join("pinned-tasks.ron");
        let cosmic_path = dir.join("favorites");

        // Initial load returns defaults when neither file exists
        let init = load_pinned_tasks_from(&aero_path, &cosmic_path);
        assert!(is_pinned_task(&init, "firefox"));
        assert!(!is_pinned_task(&init, "com.system76.CosmicEdit"));

        // Pin new app (case-insensitive check)
        let (pins, pinned) =
            toggle_pinned_task_in("com.system76.CosmicEdit", &aero_path, &cosmic_path).unwrap();
        assert!(pinned);
        assert!(is_pinned_task(&pins, "com.system76.cosmicedit"));
        assert!(aero_path.is_file());
        assert!(cosmic_path.is_file());

        // Reload matches saved list
        let reloaded = load_pinned_tasks_from(&aero_path, &cosmic_path);
        assert_eq!(reloaded, pins);

        // Unpin existing app
        let (pins2, pinned2) = toggle_pinned_task_in("FIREFOX", &aero_path, &cosmic_path).unwrap();
        assert!(!pinned2);
        assert!(!is_pinned_task(&pins2, "firefox"));
        assert!(is_pinned_task(&pins2, "com.system76.CosmicEdit"));

        let _ = fs::remove_dir_all(&dir);
    }
}
