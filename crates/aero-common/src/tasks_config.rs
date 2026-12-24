// SPDX-License-Identifier: GPL-3.0-only
use std::io;
use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};
use crate::pins::xdg_config_dir;
use crate::{load_ron_or_default, save_ron_atomic, write_atomic};

pub const AERO_TASKS_CONFIG_ID: &str = "com.aerospace.AeroTasks";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CombineMode { #[default] AlwaysCombine, CombineWhenFull, NeverCombine }
impl CombineMode {
    pub fn label(self) -> &'static str { match self { Self::AlwaysCombine => "Always", Self::CombineWhenFull => "When full", Self::NeverCombine => "Never" } }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TasksConfig { #[serde(default)] pub combine_mode: CombineMode }

pub fn tasks_config_path() -> PathBuf { xdg_config_dir().join("aerospace/aero-tasks.ron") }
pub fn load_tasks_config_from(path: &Path) -> TasksConfig { load_ron_or_default(path) }
pub fn load_tasks_config() -> TasksConfig { load_tasks_config_from(&tasks_config_path()) }
pub fn save_tasks_config_to(cfg: &TasksConfig, path: &Path) -> io::Result<()> { save_ron_atomic(path, cfg) }
pub fn save_tasks_config(cfg: &TasksConfig) -> io::Result<()> {
    save_tasks_config_to(cfg, &tasks_config_path())?;
    let _ = write_atomic(&xdg_config_dir().join("cosmic").join(AERO_TASKS_CONFIG_ID).join("v1/combine_mode"), &format!("{:?}\n", cfg.combine_mode));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_tasks_config_roundtrips_cleanly() {
        let dir = std::env::temp_dir().join(format!("aero-common-tasks-cfg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (path, cfg) = (dir.join("aero-tasks.ron"), TasksConfig { combine_mode: CombineMode::CombineWhenFull });
        save_tasks_config_to(&cfg, &path).unwrap();
        assert_eq!(load_tasks_config_from(&path), cfg);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
