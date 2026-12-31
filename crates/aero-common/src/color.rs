// SPDX-License-Identifier: GPL-3.0-only
pub const DEFAULT_HOT_TRACK_RGB: [u8; 3] = [0x33, 0xC2, 0xFF];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlassColorPreset { pub rgb: [u8; 3] }
impl GlassColorPreset {
    pub const fn rgb_f32(&self) -> [f32; 3] { [self.rgb[0] as f32 / 255.0, self.rgb[1] as f32 / 255.0, self.rgb[2] as f32 / 255.0] }
}
pub const SKY_GLASS_PRESET: GlassColorPreset = GlassColorPreset { rgb: [0x74, 0xB8, 0xFC] };

/// Deliberate Windows 7 Aero control and urgent-glow constants that are not provided by
/// `CosmicTheme/v2`. Neutral surfaces, text, dividers, and accent-bearing interactive states
/// live in `crate::theme::PopupColors` and `crate::dwm::accent_shade`.
pub mod aero_palette {
    /// Win7 `aero.msstyles` neutral 45%-split control rest gradient stops (top, mid, bottom).
    pub const CONTROL_REST_STOPS_RGB: ([u8; 3], [u8; 3], [u8; 3]) = ([0xF2, 0xF2, 0xF2], [0xEB, 0xEB, 0xEB], [0xCF, 0xCF, 0xCF]);
    /// Win7 `aero.msstyles` neutral control rest border.
    pub const CONTROL_REST_BORDER_RGB: [u8; 3] = [0x8E, 0x8F, 0x8F];
    /// Win7 DWM Superbar urgent/flashing window attention orange (`#FF9C00`).
    pub const ATTENTION_PUMPKIN_RGB: [u8; 3] = [0xFF, 0x9C, 0x00];
}

struct AppClassSpec {
    patterns: &'static [&'static str],
    icon_override: Option<&'static str>,
    fallback_rgb: [u8; 3],
}

const APP_CLASS_SPECS: &[AppClassSpec] = &[
    AppClassSpec {
        patterns: &["cosmicfiles", "files", "dolphin", "nautilus"],
        icon_override: Some("system-file-manager"),
        fallback_rgb: [0xF5, 0xBA, 0x3A],
    },
    AppClassSpec {
        patterns: &["foot", "cosmicterm", "term", "konsole", "alacritty", "kitty", "wezterm"],
        icon_override: Some("utilities-terminal"),
        fallback_rgb: DEFAULT_HOT_TRACK_RGB,
    },
    AppClassSpec {
        patterns: &["ghostty", "cosmicedit", "cosmicsettings", "settings"],
        icon_override: None,
        fallback_rgb: DEFAULT_HOT_TRACK_RGB,
    },
];

fn app_class_for_lower(lower: &str) -> Option<&'static AppClassSpec> {
    APP_CLASS_SPECS.iter().find(|spec| spec.patterns.iter().any(|p| lower.contains(p)))
}

pub fn win7_icon_override(app_id: &str) -> Option<&'static str> {
    app_class_for_lower(&app_id.to_lowercase()).and_then(|spec| spec.icon_override)
}

pub fn fallback_rgb_for_app_id(app_id: &str) -> [u8; 3] {
    if app_id.is_empty() { return DEFAULT_HOT_TRACK_RGB; }
    let l = app_id.to_lowercase();
    if let Some(spec) = app_class_for_lower(&l) { return spec.fallback_rgb; }
    let hash = l.bytes().fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619));
    crate::dwm::hsv_to_rgb(190.0 + (hash % 31) as f32, 58.0, 96.0).map(|c| (c * 255.0).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fallback_color_uses_cool_aero_blue_for_foot_and_terminals() {
        assert_eq!(fallback_rgb_for_app_id("foot"), DEFAULT_HOT_TRACK_RGB);
        assert_eq!(fallback_rgb_for_app_id("com.system76.CosmicTerm"), DEFAULT_HOT_TRACK_RGB);
        let o = fallback_rgb_for_app_id("unknown-monochrome-app");
        assert!(o[2] >= o[0]);
        let ff = fallback_rgb_for_app_id("firefox");
        assert!(ff[2] >= ff[0], "firefox fallback uses generic cool hash without brand special case");
        assert_eq!(win7_icon_override("com.system76.CosmicFiles"), Some("system-file-manager"));
        assert_eq!(win7_icon_override("foot"), Some("utilities-terminal"));
        assert_eq!(win7_icon_override("firefox"), None);
    }
    #[test]
    fn sky_glass_preset_matches_win7_sky_rgb() {
        assert_eq!(SKY_GLASS_PRESET.rgb, [0x74, 0xB8, 0xFC]);
        for (got, b) in SKY_GLASS_PRESET.rgb_f32().into_iter().zip([0x74u8, 0xB8, 0xFC]) { assert!((got - b as f32 / 255.0).abs() < 1e-6); }
    }
}
