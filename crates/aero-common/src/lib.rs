// SPDX-License-Identifier: GPL-3.0-only

pub mod color;
pub mod config;
pub mod context_menu;
pub mod dwm;
pub mod panel;
pub mod peek;
pub mod pins;
pub mod process;
pub mod radial_glow;
pub mod tasks_config;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Atomically writes `content` to `path` by creating parent directories, writing a sibling
/// `.tmp` file, and renaming it into place.
pub fn write_atomic(path: &Path, content: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, content)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

/// Resolves a COSMIC Aerospace asset filename across:
/// 1. `$AERO_GLASS_ASSETS_DIR`
/// 2. `$XDG_DATA_DIRS/aerospace/<name>`
/// 3. `/run/current-system/sw/share/aerospace/<name>`
pub fn find_asset(name: &str) -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("AERO_GLASS_ASSETS_DIR") {
        let p = PathBuf::from(dir).join(name);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Ok(xdg_dirs) = std::env::var("XDG_DATA_DIRS") {
        for dir in xdg_dirs.split(':').filter(|s| !s.is_empty()) {
            let p = PathBuf::from(dir).join("aerospace").join(name);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    let fallback = PathBuf::from("/run/current-system/sw/share/aerospace").join(name);
    if fallback.is_file() {
        return Some(fallback);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_atomic_creates_parents_and_replaces_file() {
        let dir = std::env::temp_dir().join(format!("aero-write-atomic-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("nested").join("sample.ron");

        write_atomic(&path, "first\n").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "first\n");

        write_atomic(&path, "second\n").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "second\n");
        assert!(!path.with_extension("tmp").exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
