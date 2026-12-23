// SPDX-License-Identifier: GPL-3.0-only
// Aero+ Glass Configuration — Achaean Engineering LLC (achaean.dev)

use serde::Deserialize;

fn default_follow_cosmic_accent() -> bool {
    true
}

#[derive(Deserialize)]
struct FollowAccentConfig {
    #[serde(default = "default_follow_cosmic_accent")]
    follow_cosmic_accent: bool,
}

fn parse_follow_cosmic_accent_ron(raw: &str) -> Option<bool> {
    ron::from_str::<FollowAccentConfig>(raw)
        .ok()
        .map(|cfg| cfg.follow_cosmic_accent)
}

/// Reads the live `follow_cosmic_accent` flag from COSMIC's `com.aerospace.AeroGlass/v1`
/// directory or `/etc/xdg/aerospace/aero-glass.ron`, defaulting to `true`.
pub fn load_follow_cosmic_accent() -> bool {
    let cosmic_key = crate::pins::xdg_config_dir()
        .join("cosmic")
        .join("com.aerospace.AeroGlass")
        .join("v1")
        .join("follow_cosmic_accent");
    if let Ok(raw) = std::fs::read_to_string(&cosmic_key)
        && let Ok(v) = ron::from_str::<bool>(raw.trim())
    {
        return v;
    }
    if let Ok(raw) = std::fs::read_to_string("/etc/xdg/aerospace/aero-glass.ron")
        && let Some(v) = parse_follow_cosmic_accent_ron(&raw)
    {
        return v;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_follow_cosmic_accent_from_full_aero_glass_ron() {
        let full_false = r#"(
            enabled: true,
            follow_cosmic_accent: false,
            hue: 210.0,
            saturation: 54.0,
            brightness: 98.8,
            intensity: 107,
            reflection_intensity: 50,
            translate_reflection: true,
            enable_corner_glow: true,
            opaque_maximized: false,
            enable_transparency: true,
            basic_colorization: false,
            noise: 0.015,
            reflection_path: "/tmp/reflection.png",
            corner_glow_active_path: "/tmp/active.png",
            corner_glow_inactive_path: "/tmp/inactive.png",
        )"#;
        assert_eq!(parse_follow_cosmic_accent_ron(full_false), Some(false));
        assert_eq!(
            parse_follow_cosmic_accent_ron("(enabled: true, follow_cosmic_accent: true)"),
            Some(true)
        );
        assert_eq!(parse_follow_cosmic_accent_ron("(enabled: true)"), Some(true));
    }
}
