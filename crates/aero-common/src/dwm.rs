// SPDX-License-Identifier: GPL-3.0-only
// Aero+ Windows 7 DWM Colorization Math — Achaean Engineering LLC (achaean.dev)

use crate::color::SKY_GLASS_PRESET;

pub fn hsv_to_rgb(h_deg: f32, s_pct: f32, v_pct: f32) -> [f32; 3] {
    let s = (s_pct / 100.0).clamp(0.0, 1.0);
    let v = (v_pct / 100.0).clamp(0.0, 1.0);
    let c = v * s;
    let h_prime = h_deg.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - ((h_prime % 2.0) - 1.0).abs());
    let m = v - c;
    let (r, g, b) = if h_prime < 1.0 {
        (c, x, 0.0)
    } else if h_prime < 2.0 {
        (x, c, 0.0)
    } else if h_prime < 3.0 {
        (0.0, c, x)
    } else if h_prime < 4.0 {
        (0.0, x, c)
    } else if h_prime < 5.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    [r + m, g + m, b + m]
}

/// Converts linear/sRGB `[0.0..=1.0]` RGB into HSV `(hue_deg [0..360), sat_pct [0..100], val_pct [0..100])`.
pub fn rgb_to_hsv(rgb: [f32; 3]) -> (f32, f32, f32) {
    let r = rgb[0].clamp(0.0, 1.0);
    let g = rgb[1].clamp(0.0, 1.0);
    let b = rgb[2].clamp(0.0, 1.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;

    let h = if delta <= 1e-6 {
        0.0
    } else if (max - r).abs() <= 1e-6 {
        60.0 * (((g - b) / delta).rem_euclid(6.0))
    } else if (max - g).abs() <= 1e-6 {
        60.0 * (((b - r) / delta) + 2.0)
    } else {
        60.0 * (((r - g) / delta) + 4.0)
    };
    let s = if max <= 1e-6 {
        0.0
    } else {
        (delta / max) * 100.0
    };
    let v = max * 100.0;
    (
        h.rem_euclid(360.0),
        s.clamp(0.0, 100.0),
        v.clamp(0.0, 100.0),
    )
}

/// Maps a COSMIC theme accent RGB `[0.0..=1.0]` into a Windows 7 Aero Glass-safe
/// `(hue_deg, saturation_pct, brightness_pct)` tuple so extreme neon or dark accents
/// stay crisp, luminous, and translucent like Win7 DWM glass.
pub fn glass_hsv_from_accent(accent_rgb: [f32; 3]) -> (f32, f32, f32) {
    let (h, s, v) = rgb_to_hsv(accent_rgb);
    let clamped_s = if s < 8.0 {
        s.clamp(0.0, 12.0)
    } else {
        s.clamp(22.0, 58.0)
    };
    let clamped_v = v.clamp(62.0, 90.0);
    (h, clamped_s, clamped_v)
}

/// Extracts `[r, g, b]` in `[0.0..=1.0]` from a COSMIC theme's live accent color.
pub fn system_accent_rgb(theme: &cosmic::cosmic_theme::Theme) -> [f32; 3] {
    let c = theme.accent_color();
    [c.red, c.green, c.blue]
}

/// Returns the 3-stop translucent Windows 7 Aero glass overlay curve (`0.24..0.36` alpha)
/// shared by the Superbar (`cosmic-panel`) and Start Menu (`aero-start`).
/// Pass `Some(accent_rgb)` when `follow_cosmic_accent` is enabled, or `None` for the
/// verified Windows 7 Sky (`#74B8FC`) fallback.
pub fn glass_overlay_stops(accent_rgb: Option<[f32; 3]>) -> [(f32, [f32; 4]); 3] {
    let rgb = accent_rgb.unwrap_or_else(|| SKY_GLASS_PRESET.rgb_f32());
    let (h, s, v) = glass_hsv_from_accent(rgb);
    let top = hsv_to_rgb(h, (s * 0.45).clamp(0.0, 32.0), 96.0);
    let mid = hsv_to_rgb(
        h,
        (s * 1.15).clamp(10.0, 68.0),
        (v * 0.68).clamp(32.0, 68.0),
    );
    let bot = hsv_to_rgb(
        h,
        (s * 1.25).clamp(10.0, 74.0),
        (v * 0.56).clamp(24.0, 58.0),
    );
    [
        (0.00, [top[0], top[1], top[2], 0.24]),
        (0.12, [mid[0], mid[1], mid[2], 0.30]),
        (1.00, [bot[0], bot[1], bot[2], 0.36]),
    ]
}

/// Builds the translucent 3-stop Windows 7 Aero glass rim gradient for unblurred popup flyouts
/// (`aero-tasks` preview/jump-list popups, `aero-clock` calendar popup), harmonized with
/// [`glass_overlay_stops`].
pub fn flyout_glass_background(accent_rgb: Option<[f32; 3]>) -> cosmic::iced::Background {
    use std::f32::consts::PI;
    use cosmic::iced::gradient::{ColorStop, Linear};
    use cosmic::iced::{Background, Color, Gradient, Radians};

    let stops = glass_overlay_stops(accent_rgb);
    Background::Gradient(Gradient::Linear(Linear::new(Radians(PI)).add_stops([
        ColorStop {
            offset: stops[0].0,
            color: Color::from_rgba(stops[0].1[0], stops[0].1[1], stops[0].1[2], 0.76),
        },
        ColorStop {
            offset: 0.25,
            color: Color::from_rgba(stops[1].1[0], stops[1].1[1], stops[1].1[2], 0.82),
        },
        ColorStop {
            offset: stops[2].0,
            color: Color::from_rgba(stops[2].1[0], stops[2].1[1], stops[2].1[2], 0.84),
        },
    ])))
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsv_primary_and_sky_blue() {
        assert_eq!(hsv_to_rgb(0.0, 100.0, 100.0), [1.0, 0.0, 0.0]);
        assert_eq!(hsv_to_rgb(120.0, 100.0, 100.0), [0.0, 1.0, 0.0]);
        assert_eq!(hsv_to_rgb(240.0, 100.0, 100.0), [0.0, 0.0, 1.0]);
        let sky = hsv_to_rgb(210.0, 54.0, 98.8);
        let sky8 = [
            (sky[0] * 255.0).round() as u8,
            (sky[1] * 255.0).round() as u8,
            (sky[2] * 255.0).round() as u8,
        ];
        assert_eq!(sky8, SKY_GLASS_PRESET.rgb);
    }

    #[test]
    fn accent_glass_hsv_and_sky_overlay_stops() {
        // Neon magenta (1.0, 0.0, 1.0) -> hue 300, sat clamped to <= 58, val clamped to <= 90
        let (h, s, v) = glass_hsv_from_accent([1.0, 0.0, 1.0]);
        assert!((h - 300.0).abs() < 0.5);
        assert!((22.0..=58.0).contains(&s));
        assert!((62.0..=90.0).contains(&v));

        // Very dark emerald -> hue ~120, brightness lifted into translucent glass range
        let (h2, s2, v2) = glass_hsv_from_accent([0.0, 0.12, 0.0]);
        assert!((h2 - 120.0).abs() < 0.5);
        assert!((22.0..=58.0).contains(&s2));
        assert!((62.0..=90.0).contains(&v2));

        // Neutral gray stays low saturation
        let (_, s3, v3) = glass_hsv_from_accent([0.5, 0.5, 0.5]);
        assert!(s3 <= 12.0);
        assert!((62.0..=90.0).contains(&v3));

        // Overlay stops stay in the exact 0.24..0.36 translucent Aero glass alpha curve
        let stops = glass_overlay_stops(Some([0.2, 0.6, 1.0]));
        assert!((stops[0].1[3] - 0.24).abs() < 1e-6);
        assert!((stops[1].1[3] - 0.30).abs() < 1e-6);
        assert!((stops[2].1[3] - 0.36).abs() < 1e-6);

        // None fallback matches Win7 Sky (#74B8FC) exactly while preserving 0.24..0.36 alpha
        let fallback = glass_overlay_stops(None);
        let sky_stops = glass_overlay_stops(Some(SKY_GLASS_PRESET.rgb_f32()));
        assert_eq!(fallback, sky_stops);
        assert!((fallback[0].1[3] - 0.24).abs() < 1e-6);
        assert!((fallback[1].1[3] - 0.30).abs() < 1e-6);
        assert!((fallback[2].1[3] - 0.36).abs() < 1e-6);
        let (top_h, _, _) = rgb_to_hsv([fallback[0].1[0], fallback[0].1[1], fallback[0].1[2]]);
        assert!((top_h - 210.0).abs() < 0.5);
    }
}
