// SPDX-License-Identifier: GPL-3.0-only
use std::path::PathBuf;
use serde::Deserialize;

pub const AERO_GLASS_CONFIG_ID: &str = "com.aerospace.AeroGlass";
/// Compositor external Aero glass frame padding (logical px per side) around framed flyouts.
pub const GLASS_LAYER_FRAME_PAD_PX: i32 = 8;
/// Universal screen-edge margin (logical px, symmetric left and right) for every framed flyout
/// (notification toasts, clock, clipboard, previews, tray menus). Mirrors `AeroGlassConfig::flyout_edge_margin`.
pub const DEFAULT_FLYOUT_EDGE_MARGIN_PX: i32 = 8;

pub(crate) fn glass_config_dir() -> PathBuf {
    crate::pins::xdg_config_dir().join("cosmic").join(AERO_GLASS_CONFIG_ID).join("v1")
}
fn default_true() -> bool { true }
fn default_flyout_edge_margin() -> i32 { DEFAULT_FLYOUT_EDGE_MARGIN_PX }
#[derive(Deserialize)]
struct AeroGlassFields {
    #[serde(default = "default_true")]
    follow_cosmic_accent: bool,
    #[serde(default = "default_flyout_edge_margin")]
    flyout_edge_margin: i32,
}
fn parse_follow_cosmic_accent_ron(raw: &str) -> Option<bool> { ron::from_str::<AeroGlassFields>(raw).ok().map(|c| c.follow_cosmic_accent) }
fn parse_flyout_edge_margin_ron(raw: &str) -> Option<i32> { ron::from_str::<AeroGlassFields>(raw).ok().map(|c| c.flyout_edge_margin.max(0)) }

pub fn load_follow_cosmic_accent() -> bool {
    if let Ok(raw) = std::fs::read_to_string(glass_config_dir().join("follow_cosmic_accent"))
        && let Ok(v) = ron::from_str::<bool>(raw.trim())
    {
        return v;
    }
    std::fs::read_to_string("/etc/xdg/aerospace/aero-glass.ron").ok().and_then(|raw| parse_follow_cosmic_accent_ron(&raw)).unwrap_or(true)
}

/// Loads the universal screen-edge margin (logical px) for framed flyouts from `com.aerospace.AeroGlass`.
pub fn load_flyout_edge_margin() -> i32 {
    if let Ok(raw) = std::fs::read_to_string(glass_config_dir().join("flyout_edge_margin"))
        && let Ok(v) = ron::from_str::<i32>(raw.trim())
    {
        return v.max(0);
    }
    std::fs::read_to_string("/etc/xdg/aerospace/aero-glass.ron").ok().and_then(|raw| parse_flyout_edge_margin_ron(&raw)).unwrap_or(DEFAULT_FLYOUT_EDGE_MARGIN_PX)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_follow_cosmic_accent_from_full_aero_glass_ron() {
        let full = r#"(enabled: true, follow_cosmic_accent: false, hue: 210.0, saturation: 54.0, brightness: 98.8, intensity: 107, reflection_intensity: 50, translate_reflection: true, enable_corner_glow: true, opaque_maximized: false, enable_transparency: true, basic_colorization: false, noise: 0.015, reflection_path: "/tmp/reflection.png", corner_glow_active_path: "/tmp/active.png", corner_glow_inactive_path: "/tmp/inactive.png")"#;
        assert_eq!((parse_follow_cosmic_accent_ron(full), parse_follow_cosmic_accent_ron("(enabled: true, follow_cosmic_accent: true)"), parse_follow_cosmic_accent_ron("(enabled: true)")), (Some(false), Some(true), Some(true)));
    }
    #[test]
    fn parses_flyout_edge_margin_with_8px_default() {
        assert_eq!(parse_flyout_edge_margin_ron("(enabled: true, flyout_edge_margin: 12)"), Some(12));
        assert_eq!(parse_flyout_edge_margin_ron("(enabled: true)"), Some(DEFAULT_FLYOUT_EDGE_MARGIN_PX));
        assert_eq!(DEFAULT_FLYOUT_EDGE_MARGIN_PX, 8);
    }
}
