// SPDX-License-Identifier: GPL-3.0-only
// Aero+ Color & Control-State Tokens — Achaean Engineering LLC (achaean.dev)

/// Default Windows 7 Superbar hot-track cyan (`#33C2FF`, ATP `Task.qml:929`).
pub const DEFAULT_HOT_TRACK_RGB: [u8; 3] = [0x33, 0xC2, 0xFF];

/// Windows 7 Aero+ glass colorization preset RGB triplet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlassColorPreset {
    pub rgb: [u8; 3],
}

impl GlassColorPreset {
    /// Returns `[r, g, b]` normalized to `[0.0..=1.0]`.
    pub const fn rgb_f32(&self) -> [f32; 3] {
        [
            self.rgb[0] as f32 / 255.0,
            self.rgb[1] as f32 / 255.0,
            self.rgb[2] as f32 / 255.0,
        ]
    }
}

/// Default Windows 7 Aero+ Sky glass preset (`#74B8FC`).
pub const SKY_GLASS_PRESET: GlassColorPreset = GlassColorPreset {
    rgb: [0x74, 0xB8, 0xFC],
};

/// Verified Aero+ surface, typography, semantic, and control-state RGB tokens
/// (`north-star/02-color-and-surface-system.md` & `03-controls-and-component-grammar.md`).
pub mod aero_palette {
    // Non-glass surfaces & dividers
    pub const SURFACE_DIALOG_RGB: [u8; 3] = [0xF0, 0xF0, 0xF0];
    pub const SURFACE_CHROME_TINT_RGB: [u8; 3] = [0xF1, 0xF4, 0xFA];
    pub const DIVIDER_GROUPBOX_RGB: [u8; 3] = [0xCD, 0xD7, 0xDB];

    // Typography hierarchy
    pub const AERO_NAVY_HEADING_RGB: [u8; 3] = [0x00, 0x33, 0x99];
    pub const TEXT_CONTROL_RGB: [u8; 3] = [0x22, 0x22, 0x22];
    pub const TEXT_DISABLED_RGB: [u8; 3] = [0x83, 0x83, 0x83];

    // Interactive control states & borders
    pub const CONTROL_REST_STOPS_RGB: ([u8; 3], [u8; 3], [u8; 3]) =
        ([0xF2, 0xF2, 0xF2], [0xEB, 0xEB, 0xEB], [0xCF, 0xCF, 0xCF]);
    pub const CONTROL_REST_BORDER_RGB: [u8; 3] = [0x8E, 0x8F, 0x8F];
    pub const CONTROL_HOVER_STOPS_RGB: ([u8; 3], [u8; 3], [u8; 3]) =
        ([0xEA, 0xF6, 0xFD], [0xBE, 0xE6, 0xFD], [0xA7, 0xD9, 0xF5]);
    pub const CONTROL_HOVER_BORDER_RGB: [u8; 3] = [0x3C, 0x7F, 0xB1];
    pub const CONTROL_PRESSED_STOPS_RGB: ([u8; 3], [u8; 3], [u8; 3], [u8; 3]) = (
        [0xE5, 0xF4, 0xFC],
        [0xC4, 0xE5, 0xF6],
        [0x98, 0xD1, 0xEF],
        [0x68, 0xB3, 0xDB],
    );
    pub const CONTROL_PRESSED_BORDER_RGB: [u8; 3] = [0x6D, 0x91, 0xAB];
    pub const CONTROL_FOCUS_BORDER_RGB: [u8; 3] = [0x55, 0x86, 0xA3];
    pub const CONTROL_FOCUS_RING_RGB: [u8; 3] = [0x98, 0xD1, 0xEF];
    pub const LIST_HOVER_FILL_RGB: [u8; 3] = [0xE6, 0xEC, 0xF5];
    pub const LIST_HOVER_BORDER_RGB: [u8; 3] = [0xAA, 0xDD, 0xFA];

    // Semantic accents
    pub const ATTENTION_PUMPKIN_RGB: [u8; 3] = [0xFF, 0x9C, 0x00];
}

/// Clean Win7 Aero fallback hot-track tint from an `app_id` when icon pixels are not sampled.
/// Grayscale/monochrome apps (terminals, editors, settings) and unknown apps use clean
/// Windows 7 Aero sky-blue / cool-white tints instead of arbitrary hash hues (e.g. pink/red).
pub fn fallback_rgb_for_app_id(app_id: &str) -> [u8; 3] {
    if app_id.is_empty() {
        return DEFAULT_HOT_TRACK_RGB;
    }
    let lower = app_id.to_lowercase();
    if lower.contains("firefox") {
        return [0xFF, 0x8A, 0x24];
    }
    if lower.contains("cosmicfiles")
        || lower.contains("files")
        || lower.contains("dolphin")
        || lower.contains("nautilus")
    {
        return [0xF5, 0xBA, 0x3A];
    }
    if lower.contains("foot")
        || lower.contains("cosmicterm")
        || lower.contains("term")
        || lower.contains("konsole")
        || lower.contains("alacritty")
        || lower.contains("kitty")
        || lower.contains("wezterm")
        || lower.contains("ghostty")
        || lower.contains("cosmicedit")
        || lower.contains("cosmicsettings")
        || lower.contains("settings")
    {
        return DEFAULT_HOT_TRACK_RGB;
    }

    // Deterministic cool Win7 Aero sky-blue / ice-cyan tint for any other app (hue 190..220 deg).
    let mut hash: u32 = 2166136261;
    for b in lower.bytes() {
        hash ^= b as u32;
        hash = hash.wrapping_mul(16777619);
    }
    let hue = 190.0 + (hash % 31) as f32;
    let rgb = crate::dwm::hsv_to_rgb(hue, 58.0, 96.0);
    [
        (rgb[0] * 255.0).round() as u8,
        (rgb[1] * 255.0).round() as u8,
        (rgb[2] * 255.0).round() as u8,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_color_uses_cool_aero_blue_for_foot_and_terminals() {
        assert_eq!(fallback_rgb_for_app_id("foot"), DEFAULT_HOT_TRACK_RGB);
        assert_eq!(
            fallback_rgb_for_app_id("com.system76.CosmicTerm"),
            DEFAULT_HOT_TRACK_RGB
        );
        let other = fallback_rgb_for_app_id("unknown-monochrome-app");
        assert!(
            other[2] >= other[0],
            "unknown fallback should stay cool blue/cyan, got {other:?}"
        );
    }

    #[test]
    fn sky_glass_preset_matches_win7_sky_rgb() {
        assert_eq!(SKY_GLASS_PRESET.rgb, [0x74, 0xB8, 0xFC]);
        let f = SKY_GLASS_PRESET.rgb_f32();
        assert!((f[0] - (0x74 as f32 / 255.0)).abs() < 1e-6);
        assert!((f[1] - (0xB8 as f32 / 255.0)).abs() < 1e-6);
        assert!((f[2] - (0xFC as f32 / 255.0)).abs() < 1e-6);
    }
}
