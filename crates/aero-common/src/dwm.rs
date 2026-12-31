// SPDX-License-Identifier: GPL-3.0-only
use cosmic::iced::Color;

use crate::color::SKY_GLASS_PRESET;
pub fn hsv_to_rgb(h_deg: f32, s_pct: f32, v_pct: f32) -> [f32; 3] {
    let (s, v) = ((s_pct / 100.0).clamp(0.0, 1.0), (v_pct / 100.0).clamp(0.0, 1.0));
    let (c, hp) = (v * s, h_deg.rem_euclid(360.0) / 60.0);
    let (x, m) = (c * (1.0 - ((hp % 2.0) - 1.0).abs()), v - c);
    let (r, g, b) = match hp as u32 { 0 => (c, x, 0.0), 1 => (x, c, 0.0), 2 => (0.0, c, x), 3 => (0.0, x, c), 4 => (x, 0.0, c), _ => (c, 0.0, x) };
    [r + m, g + m, b + m]
}

pub fn rgb_to_hsv(rgb: [f32; 3]) -> (f32, f32, f32) {
    let [r, g, b] = rgb.map(|c| c.clamp(0.0, 1.0));
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    let h = if d <= 1e-6 { 0.0 }
        else if (max - r).abs() <= 1e-6 { 60.0 * (((g - b) / d).rem_euclid(6.0)) }
        else if (max - g).abs() <= 1e-6 { 60.0 * (((b - r) / d) + 2.0) }
        else { 60.0 * (((r - g) / d) + 4.0) };
    (h.rem_euclid(360.0), (if max <= 1e-6 { 0.0 } else { (d / max) * 100.0 }).clamp(0.0, 100.0), (max * 100.0).clamp(0.0, 100.0))
}

pub fn glass_hsv_from_accent(accent_rgb: [f32; 3]) -> (f32, f32, f32) {
    let (h, s, v) = rgb_to_hsv(accent_rgb);
    (h, if s < 8.0 { s.clamp(0.0, 12.0) } else { s.clamp(22.0, 58.0) }, v.clamp(62.0, 90.0))
}

/// Normalizes the live COSMIC accent to the same bounded HSV glass tone used by compositor Aero glass.
pub fn glass_tone_rgb(accent_rgb: [f32; 3]) -> [f32; 3] {
    let (h, s, v) = glass_hsv_from_accent(accent_rgb);
    hsv_to_rgb(h, s, v)
}

/// Converts normalized `[0.0..=1.0]` sRGB channels to `u8` RGB triples.
pub fn rgb_f32_to_u8(rgb: [f32; 3]) -> [u8; 3] {
    rgb.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// Linear sRGB blend matching GTK CSS `mix(base, tint, t)` with explicit output `alpha`.
pub fn mix_color(base: Color, tint: Color, t: f32, alpha: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    Color::from_rgba(
        base.r * inv + tint.r * t,
        base.g * inv + tint.g * t,
        base.b * inv + tint.b * t,
        alpha.clamp(0.0, 1.0),
    )
}

/// Shared accent-shading helper: mixes `surface` toward `glass_tone_rgb(accent_rgb)` by `strength`,
/// reusing the glass-tone derivation (`glass_hsv_from_accent`) so interactive shades follow the
/// live COSMIC color selector in Light and Dark while `strength == 0.0` stays neutral.
pub fn accent_shade(surface: Color, accent_rgb: [f32; 3], strength: f32, alpha: f32) -> Color {
    let [r, g, b] = glass_tone_rgb(accent_rgb);
    mix_color(surface, Color::from_rgb(r, g, b), strength, alpha)
}

pub fn system_accent_rgb(theme: &cosmic::cosmic_theme::Theme) -> [f32; 3] {
    let c = theme.accent_color();
    [c.red, c.green, c.blue]
}

pub fn glass_overlay_stops(accent_rgb: Option<[f32; 3]>) -> [(f32, [f32; 4]); 3] {
    let (h, s, v) = glass_hsv_from_accent(accent_rgb.unwrap_or_else(|| SKY_GLASS_PRESET.rgb_f32()));
    let top = hsv_to_rgb(h, (s * 0.45).clamp(0.0, 32.0), 96.0);
    let mid = hsv_to_rgb(h, (s * 1.15).clamp(10.0, 68.0), (v * 0.68).clamp(32.0, 68.0));
    let bot = hsv_to_rgb(h, (s * 1.25).clamp(10.0, 74.0), (v * 0.56).clamp(24.0, 58.0));
    [(0.00, [top[0], top[1], top[2], 0.24]), (0.12, [mid[0], mid[1], mid[2], 0.30]), (1.00, [bot[0], bot[1], bot[2], 0.36])]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hsv_primary_and_sky_blue() {
        assert_eq!((hsv_to_rgb(0.0, 100.0, 100.0), hsv_to_rgb(120.0, 100.0, 100.0), hsv_to_rgb(240.0, 100.0, 100.0)), ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]));
        assert_eq!(hsv_to_rgb(210.0, 54.0, 98.8).map(|c| (c * 255.0).round() as u8), SKY_GLASS_PRESET.rgb);
    }
    #[test]
    fn accent_glass_hsv_and_sky_overlay_stops() {
        let (h, s, v) = glass_hsv_from_accent([1.0, 0.0, 1.0]);
        assert!((h - 300.0).abs() < 0.5 && (22.0..=58.0).contains(&s) && (62.0..=90.0).contains(&v));
        let (h2, s2, v2) = glass_hsv_from_accent([0.0, 0.12, 0.0]);
        assert!((h2 - 120.0).abs() < 0.5 && (22.0..=58.0).contains(&s2) && (62.0..=90.0).contains(&v2));
        let (_, s3, v3) = glass_hsv_from_accent([0.5, 0.5, 0.5]);
        assert!(s3 <= 12.0 && (62.0..=90.0).contains(&v3));
        let (stops, fb) = (glass_overlay_stops(Some([0.2, 0.6, 1.0])), glass_overlay_stops(None));
        assert_eq!(fb, glass_overlay_stops(Some(SKY_GLASS_PRESET.rgb_f32())));
        for c in [stops, fb] { for (i, a) in [0.24_f32, 0.30, 0.36].into_iter().enumerate() { assert!((c[i].1[3] - a).abs() < 1e-6); } }
        assert!((rgb_to_hsv([fb[0].1[0], fb[0].1[1], fb[0].1[2]]).0 - 210.0).abs() < 0.5);
    }
    #[test]
    fn accent_shade_follows_accent_and_preserves_neutral_at_zero() {
        let light_bg = Color::WHITE;
        let dark_bg = Color::from_rgb8(0x1B, 0x1B, 0x1B);
        assert_eq!(accent_shade(light_bg, [0.2, 0.7, 0.3], 0.0, 1.0), light_bg);
        let blue_l = accent_shade(light_bg, [0.235, 0.498, 0.694], 0.24, 1.0);
        let green_l = accent_shade(light_bg, [0.18, 0.55, 0.23], 0.24, 1.0);
        assert!(blue_l.b > blue_l.r && green_l.g > green_l.r && blue_l != green_l);
        let blue_d = accent_shade(dark_bg, [0.388, 0.816, 0.875], 0.28, 1.0);
        let green_d = accent_shade(dark_bg, [0.18, 0.55, 0.23], 0.28, 1.0);
        assert!(blue_d.b > blue_d.r && green_d.g > green_d.r && blue_d != green_d);
    }
}
