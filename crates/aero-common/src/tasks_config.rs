// SPDX-License-Identifier: GPL-3.0-only

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::pins::xdg_config_dir;
use crate::write_atomic;

pub const AERO_TASKS_CONFIG_ID: &str = "com.aerospace.AeroTasks";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CombineMode {
    /// Icon-only Win7 buttons, hide labels (default).
    #[default]
    AlwaysCombine,
    /// Show expanded icon + title buttons until buttons would overflow available taskbar width, then combine.
    CombineWhenFull,
    /// Always show expanded icon + window title buttons for every open window.
    NeverCombine,
}

impl CombineMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::AlwaysCombine => "Always",
            Self::CombineWhenFull => "When full",
            Self::NeverCombine => "Never",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TasksConfig {
    #[serde(default)]
    pub combine_mode: CombineMode,
}

pub fn tasks_config_path() -> PathBuf {
    xdg_config_dir()
        .join("aerospace")
        .join("aero-tasks.ron")
}

pub fn load_tasks_config_from(path: &Path) -> TasksConfig {
    let Ok(raw) = fs::read_to_string(path) else {
        return TasksConfig::default();
    };
    ron::from_str(&raw).unwrap_or_default()
}

pub fn load_tasks_config() -> TasksConfig {
    load_tasks_config_from(&tasks_config_path())
}

pub fn save_tasks_config_to(cfg: &TasksConfig, path: &Path) -> io::Result<()> {
    let ron_str = ron::ser::to_string_pretty(cfg, ron::ser::PrettyConfig::default())
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
    write_atomic(path, &format!("{ron_str}\n"))
}

/// Persists `TasksConfig` to `~/.config/aerospace/aero-tasks.ron` and mirrors the
/// `combine_mode` key into `~/.config/cosmic/com.aerospace.AeroTasks/v1/combine_mode`
/// so `aero-tasks` picks up changes live via `cosmic_config` inotify with 0.0% idle CPU.
pub fn save_tasks_config(cfg: &TasksConfig) -> io::Result<()> {
    save_tasks_config_to(cfg, &tasks_config_path())?;
    let notify_dir = xdg_config_dir()
        .join("cosmic")
        .join(AERO_TASKS_CONFIG_ID)
        .join("v1");
    let mode_str = match cfg.combine_mode {
        CombineMode::AlwaysCombine => "AlwaysCombine\n",
        CombineMode::CombineWhenFull => "CombineWhenFull\n",
        CombineMode::NeverCombine => "NeverCombine\n",
    };
    let _ = write_atomic(&notify_dir.join("combine_mode"), mode_str);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_tasks_config_roundtrips_cleanly() {
        let dir =
            std::env::temp_dir().join(format!("aero-common-tasks-cfg-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("aero-tasks.ron");

        let cfg = TasksConfig {
            combine_mode: CombineMode::CombineWhenFull,
        };
        save_tasks_config_to(&cfg, &path).unwrap();
        assert_eq!(load_tasks_config_from(&path), cfg);

        let _ = fs::remove_dir_all(&dir);
    }
}
