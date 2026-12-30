// SPDX-License-Identifier: GPL-3.0-only
use std::path::PathBuf;
use serde::Deserialize;

pub const AERO_GLASS_CONFIG_ID: &str = "com.aerospace.AeroGlass";

pub(crate) fn glass_config_dir() -> PathBuf {
    crate::pins::xdg_config_dir().join("cosmic").join(AERO_GLASS_CONFIG_ID).join("v1")
}
fn default_true() -> bool { true }
#[derive(Deserialize)]
struct FollowAccentConfig { #[serde(default = "default_true")] follow_cosmic_accent: bool }
fn parse_follow_cosmic_accent_ron(raw: &str) -> Option<bool> { ron::from_str::<FollowAccentConfig>(raw).ok().map(|c| c.follow_cosmic_accent) }

pub fn load_follow_cosmic_accent() -> bool {
    if let Ok(raw) = std::fs::read_to_string(glass_config_dir().join("follow_cosmic_accent"))
        && let Ok(v) = ron::from_str::<bool>(raw.trim())
    {
        return v;
    }
    std::fs::read_to_string("/etc/xdg/aerospace/aero-glass.ron").ok().and_then(|raw| parse_follow_cosmic_accent_ron(&raw)).unwrap_or(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_follow_cosmic_accent_from_full_aero_glass_ron() {
        let full = r#"(enabled: true, follow_cosmic_accent: false, hue: 210.0, saturation: 54.0, brightness: 98.8, intensity: 107, reflection_intensity: 50, translate_reflection: true, enable_corner_glow: true, opaque_maximized: false, enable_transparency: true, basic_colorization: false, noise: 0.015, reflection_path: "/tmp/reflection.png", corner_glow_active_path: "/tmp/active.png", corner_glow_inactive_path: "/tmp/inactive.png")"#;
        assert_eq!((parse_follow_cosmic_accent_ron(full), parse_follow_cosmic_accent_ron("(enabled: true, follow_cosmic_accent: true)"), parse_follow_cosmic_accent_ron("(enabled: true)")), (Some(false), Some(true), Some(true)));
    }
}
