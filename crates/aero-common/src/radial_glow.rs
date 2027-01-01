// SPDX-License-Identifier: GPL-3.0-only
use crate::animation::smoothstep;

pub(crate) fn put_px(out: &mut [u8], idx: usize, r: f32, g: f32, b: f32, a: f32) {
    out[idx] = r.round().clamp(0.0, 255.0) as u8;
    out[idx + 1] = g.round().clamp(0.0, 255.0) as u8;
    out[idx + 2] = b.round().clamp(0.0, 255.0) as u8;
    out[idx + 3] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
}
fn corner_falloff(u: f32, v: f32, cx: f32, cy: f32, rx: f32, ry: f32, peak: f32) -> f32 {
    let f = (1.0 - ((u - cx) / rx).hypot((v - cy) / ry)).clamp(0.0, 1.0);
    peak * f * f
}

pub const HOT_TRACK_X_STEPS: u8 = 16;

/// Peak black alpha of the pressed tray-button depression shade.
pub const TRAY_PRESSED_PEAK_ALPHA: f32 = 0.11;
/// Fraction of the tray-button height used for the smoothstep ramp at each vertical edge.
pub const TRAY_PRESSED_RAMP_FRACTION: f32 = 0.30;

/// Normalize and quantize a button-local pointer x-coordinate to `[0.0, 1.0]`
/// so hover entry and motion map directly onto `render_hot_track_rgba`'s cache buckets.
pub fn hot_track_x_norm(local_x: f32, width: f32) -> f32 {
    if !local_x.is_finite() || !width.is_finite() || width <= 0.0 {
        return 0.5;
    }
    let steps = f32::from(HOT_TRACK_X_STEPS);
    ((local_x / width).clamp(0.0, 1.0) * steps).round() / steps
}

/// Render the full static underglow radiance at the cursor x. Warm-up and cool-down
/// animate the widget opacity, so the RGBA image stays cached across progress states.
pub fn render_hot_track_rgba(width: u32, height: u32, cursor_x_norm: f32, rgb: [u8; 3], intensity: f32) -> Vec<u8> {
    let (w, h, intensity) = (width.max(1) as usize, height.max(1) as usize, intensity.clamp(0.0, 1.0));
    let mut out = vec![0u8; w * h * 4];
    if intensity <= 0.001 { return out; }
    let (cx, cy) = (cursor_x_norm.clamp(0.0, 1.0) * w as f32, h as f32 * 0.85);
    let (rx, ry) = ((w as f32 * 0.65).max(1.0), (h as f32 * 1.15).max(1.0));
    let [rb, gb, bb] = rgb.map(|c| c as f32);
    let [rc, gc, bc] = [rb, gb, bb].map(|c| 234.0 * 0.80 + c * 0.20);
    for y in 0..h {
        let dy = (y as f32 + 0.5 - cy) / ry;
        for x in 0..w {
            let dist = ((x as f32 + 0.5 - cx) / rx).hypot(dy);
            if dist >= 1.25 { continue; }
            let d = dist.clamp(0.0, 1.0);
            let (r, g, b, sa) = if d < 0.50 {
                let t = d / 0.50;
                (rc + (rb - rc) * t, gc + (gb - gc) * t, bc + (bb - bc) * t, 1.0 - 0.25 * t)
            } else if d < 0.75 { (rb, gb, bb, 0.75 - 0.35 * ((d - 0.50) / 0.25)) }
            else { (rb, gb, bb, 0.40 - 0.25 * ((d - 0.75) / 0.25)) };
            let fade = if dist > 1.0 { 1.0 - (dist - 1.0) / 0.25 } else { 1.0 };
            put_px(&mut out, (y * w + x) * 4, r, g, b, (sa * fade * intensity).clamp(0.0, 1.0));
        }
    }
    out
}

pub fn render_tile_glass_glow_rgba(width: u32, height: u32, active: bool) -> Vec<u8> {
    let (w, h) = (width.max(1) as usize, height.max(1) as usize);
    let mut out = vec![0u8; w * h * 4];
    let (bp, tlp, trp, botp) = if active { (0.28, 0.44, 0.28, 0.24) } else { (0.17, 0.28, 0.11, 0.08) };
    for y in 0..h {
        let v = (y as f32 + 0.5) / h as f32;
        for x in 0..w {
            let (u, hor) = ((x as f32 + 0.5) / w as f32, 0.50 - 0.07 * ((x as f32 + 0.5) / w as f32));
            let band = if v < hor + 0.06 {
                bp * smoothstep((hor + 0.06 - v) / 0.12) * (1.0 - (v / hor.max(0.01)).clamp(0.0, 1.0) * 0.48).clamp(0.0, 1.0) * (0.72 + 0.28 * (1.0 - u))
            } else { 0.0 };
            let (tl, tr, bot) = (corner_falloff(u, v, 0.04, 0.06, 0.46, 0.80, tlp), corner_falloff(u, v, 0.96, 0.08, 0.36, 0.70, trp), corner_falloff(u, v, 0.50, 1.02, 0.68, 0.42, botp));
            let a = (1.0 - (1.0 - band) * (1.0 - tl) * (1.0 - tr) * (1.0 - bot)).clamp(0.0, 0.78);
            if a <= 0.002 { continue; }
            let m = (bot / (a + 1e-4)).clamp(0.0, 0.65);
            put_px(&mut out, (y * w + x) * 4, 255.0 - 31.0 * m, 255.0 - 12.0 * m, 255.0, a);
        }
    }
    out
}

/// Neutral black depression alpha at normalized row center `v`: 0 at the top and
/// bottom edges, a smoothstep ramp over `TRAY_PRESSED_RAMP_FRACTION`, and a flat peak
/// through the middle.
fn tray_pressed_alpha_at(v: f32) -> f32 {
    let edge = TRAY_PRESSED_RAMP_FRACTION.clamp(1e-3, 0.5);
    let profile = if v < edge {
        smoothstep(v / edge)
    } else if v > 1.0 - edge {
        smoothstep((1.0 - v) / edge)
    } else {
        1.0
    };
    TRAY_PRESSED_PEAK_ALPHA * profile
}

/// Render the hover layer: twin 1px vertical glass borders with smoothstep-faded ends
/// plus a bottom-anchored glow spike, as straight-alpha RGBA.
fn render_tray_hover_layer_rgba(w: usize, h: usize, scale: f32) -> Vec<u8> {
    let mut out = vec![0u8; w * h * 4];
    let line_px = if scale.is_finite() && scale > 0.0 { scale.max(1.0) } else { 1.0 };
    let (gp, tp, lp) = (0.532, 0.0, 0.20);
    let (wf, hf) = (w as f32, h as f32);
    let (cx, bh, sh) = (wf * 0.5, (wf * 0.40).min(hf * 0.36).max(1.0), (hf * 0.385).max(1.0));
    for y in 0..h {
        let (py, v) = (y as f32 + 0.5, (y as f32 + 0.5) / hf);
        let (t, lv) = ((hf - py) / sh, smoothstep((v - 0.165) / 0.19) * smoothstep((0.835 - v) / 0.19));
        for x in 0..w {
            let px = x as f32 + 0.5;
            let glow = if t < 1.0 { let half = bh * (1.0 - t) + 0.6; let dx = (px - cx).abs(); if dx < half { gp * (1.0 - dx / half) * (1.0 - t) } else { 0.0 } } else { 0.0 };
            let (mut a, mut rgb) = (1.0 - (1.0 - glow) * (1.0 - tp * (0.35 + 0.65 * v)), [214.0_f32, 232.0, 250.0]);
            let la = lp * lv * (line_px - px.min(wf - px) + 0.5).clamp(0.0, 1.0);
            if la > 0.0 {
                let oa = la + a * (1.0 - la);
                if oa > 0.0 { for c in &mut rgb { *c = (255.0 * la + *c * a * (1.0 - la)) / oa; } }
                a = oa;
            }
            if a > 0.002 { put_px(&mut out, (y * w + x) * 4, rgb[0], rgb[1], rgb[2], a); }
        }
    }
    out
}

/// Straight-alpha RGBA tray-button state image. The hover layer is always drawn.
/// When pressed, the neutral black vertical-fade depression shade is composited
/// underneath it, so the layer order is glass -> depression -> hover glow and borders.
pub fn render_tray_widget_hover_rgba(width: u32, height: u32, pressed: bool, scale: f32) -> Vec<u8> {
    let (w, h) = (width.max(1) as usize, height.max(1) as usize);
    let mut out = render_tray_hover_layer_rgba(w, h, scale);
    if pressed {
        for y in 0..h {
            let a_d = tray_pressed_alpha_at((y as f32 + 0.5) / h as f32);
            if a_d <= 0.002 { continue; }
            for x in 0..w {
                let i = (y * w + x) * 4;
                let a_h = f32::from(out[i + 3]) / 255.0;
                // Hover OVER depression: the hover premultiplied contribution (rgb * a_h)
                // stays intact; only the glass term behind it is scaled by (1 - a_d).
                let a = a_d + a_h * (1.0 - a_d);
                let k = a_h / a;
                let (r, g, b) = (f32::from(out[i]) * k, f32::from(out[i + 1]) * k, f32::from(out[i + 2]) * k);
                put_px(&mut out, i, r, g, b, a);
            }
        }
    }
    out
}

/// Premultiplied BGRA bytes for smithay `MemoryRenderBuffer` (`Fourcc::Argb8888`).
pub fn render_tray_widget_hover_bgra(width: u32, height: u32, pressed: bool, scale: f32) -> Vec<u8> {
    let rgba = render_tray_widget_hover_rgba(width, height, pressed, scale);
    let mut out = vec![0u8; rgba.len()];
    for (src, dst) in rgba.chunks_exact(4).zip(out.chunks_exact_mut(4)) {
        let a = u32::from(src[3]);
        dst[0] = ((u32::from(src[2]) * a + 127) / 255) as u8;
        dst[1] = ((u32::from(src[1]) * a + 127) / 255) as u8;
        dst[2] = ((u32::from(src[0]) * a + 127) / 255) as u8;
        dst[3] = src[3];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn alpha(buf: &[u8], w: usize, x: usize, y: usize) -> u8 { buf[(y * w + x) * 4 + 3] }
    fn px(buf: &[u8], w: usize, x: usize, y: usize) -> [u8; 4] { let i = (y * w + x) * 4; [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]] }
    fn near(a: [u8; 4], b: [u8; 4], tol: i32) -> bool { a.iter().zip(b).all(|(x, y)| (i32::from(*x) - i32::from(y)).abs() <= tol) }
    fn glow_half_width(buf: &[u8], w: usize, y: usize) -> usize { (1..w - 1).filter(|&x| alpha(buf, w, x, y) > 12).count() }

    #[test]
    fn radial_lut_bounds_and_peak_at_cursor() {
        let b = render_hot_track_rgba(60, 40, 0.5, [0x33, 0xC2, 0xFF], 1.0);
        let p = (34 * 60 + 30) * 4;
        assert!(b.len() == 60 * 40 * 4 && b[p + 3] >= 245 && b[p] > 180 && b[3] < b[p + 3]);
    }
    #[test]
    fn radial_lut_zero_intensity_is_transparent() {
        assert!(render_hot_track_rgba(60, 40, 0.5, [0x33, 0xC2, 0xFF], 0.0).iter().all(|&b| b == 0));
    }
    #[test]
    fn hot_track_x_norm_preserves_entry_edges_and_peaks_at_entry_side() {
        assert_eq!(hot_track_x_norm(0.0, 160.0), 0.0);
        assert_eq!(hot_track_x_norm(2.0, 160.0), 0.0);
        assert_eq!(hot_track_x_norm(158.0, 160.0), 1.0);
        assert_eq!(hot_track_x_norm(160.0, 160.0), 1.0);
        assert_eq!(hot_track_x_norm(80.0, 160.0), 0.5);
        assert_eq!(hot_track_x_norm(-10.0, 160.0), 0.0);
        assert_eq!(hot_track_x_norm(200.0, 160.0), 1.0);
        assert_eq!(hot_track_x_norm(10.0, 0.0), 0.5);
        assert_eq!(hot_track_x_norm(f32::NAN, 160.0), 0.5);

        let left = render_hot_track_rgba(160, 40, hot_track_x_norm(1.0, 160.0), [0x33, 0xC2, 0xFF], 0.92);
        let right = render_hot_track_rgba(160, 40, hot_track_x_norm(159.0, 160.0), [0x33, 0xC2, 0xFF], 0.92);
        assert!(alpha(&left, 160, 4, 34) > alpha(&left, 160, 80, 34) + 40);
        assert!(alpha(&left, 160, 4, 34) > alpha(&left, 160, 155, 34) + 120);
        assert!(alpha(&right, 160, 155, 34) > alpha(&right, 160, 80, 34) + 40);
        assert!(alpha(&right, 160, 155, 34) > alpha(&right, 160, 4, 34) + 120);
    }
    #[test]
    fn hot_track_intensity_scales_alpha_without_moving_the_radiance() {
        let rgb = [0x33, 0xC2, 0xFF];
        let full = render_hot_track_rgba(160, 40, 0.5, rgb, 1.0);
        let half = render_hot_track_rgba(160, 40, 0.5, rgb, 0.5);
        assert!(alpha(&half, 160, 80, 34) < alpha(&full, 160, 80, 34));
        assert!(glow_half_width(&half, 160, 34) <= glow_half_width(&full, 160, 34));
        assert!(glow_half_width(&full, 160, 34) > 8);
    }
    #[test]
    fn tile_glass_glow_has_corner_bloom_on_both_unfocused_and_focused() {
        let (u, f) = (render_tile_glass_glow_rgba(160, 40, false), render_tile_glass_glow_rgba(160, 40, true));
        assert_eq!((u.len(), f.len()), (160 * 40 * 4, 160 * 40 * 4));
        assert!(alpha(&u, 160, 4, 3) > alpha(&u, 160, 140, 28) + 30 && alpha(&f, 160, 4, 3) > alpha(&u, 160, 4, 3) && alpha(&u, 160, 80, 4) > alpha(&u, 160, 80, 26));
    }
    #[test]
    fn tray_hover_has_twin_vertical_borders_and_bottom_spike() {
        let (w, h) = (26, 40);
        let buf = render_tray_widget_hover_rgba(26, 40, false, 1.0);
        let mid = alpha(&buf, w, 0, 20);
        assert!(buf.len() == w * h * 4 && mid > alpha(&buf, w, 2, 20) + 30 && alpha(&buf, w, w - 1, 20) > alpha(&buf, w, w - 3, 20) + 30 && mid < 100);
        for y in [0, 1, h - 2, h - 1] { assert!(alpha(&buf, w, 0, y) < 8 && alpha(&buf, w, w - 1, y) < 8); }
        let bot = alpha(&buf, w, w / 2, h - 1);
        assert!(alpha(&buf, w, w / 2, 0) < 8 && alpha(&buf, w, w / 2, 3) < 8 && bot > 120 && bot > alpha(&buf, w, w / 2, h / 2) + 80);
        assert!(glow_half_width(&buf, w, h - 1) > glow_half_width(&buf, w, h - 6) && glow_half_width(&buf, w, h - 6) > glow_half_width(&buf, w, h - 14) && alpha(&buf, w, w / 2, h / 4) == 0);
    }
    #[test]
    fn tray_hover_spike_width_does_not_grow_with_wide_cells() {
        let (a, b) = (glow_half_width(&render_tray_widget_hover_rgba(80, 40, false, 1.0), 80, 39), glow_half_width(&render_tray_widget_hover_rgba(120, 40, false, 1.0), 120, 39));
        assert!(a > 0 && b <= a + 2 && a < 40);
    }
    #[test]
    fn tray_pressed_draws_hover_marks_over_depression_shade() {
        for (wu, hu, scale) in [(29_u32, 40_u32, 1.0_f32), (36, 50, 1.25)] {
            let (w, h) = (wu as usize, hu as usize);
            let (mid, cx) = (h / 2, w / 2);
            let hov = render_tray_widget_hover_rgba(wu, hu, false, scale);
            let prs = render_tray_widget_hover_rgba(wu, hu, true, scale);
            let peak = (TRAY_PRESSED_PEAK_ALPHA * 255.0).round() as u8;
            assert_eq!(peak, 28, "approved pressed peak alpha 0.11");
            // Middle band, interior column: depression only, flat across rows.
            assert_eq!(alpha(&hov, w, cx, mid), 0);
            assert_eq!(px(&prs, w, cx, mid), [0, 0, 0, peak]);
            assert_eq!(alpha(&prs, w, cx, mid), alpha(&prs, w, cx, mid + 1));
            // Side border stays drawn: hover border (white, alpha 0.20) over depression.
            assert!(near(px(&hov, w, 0, mid), [255, 255, 255, 51], 1));
            assert!(near(px(&prs, w, 0, mid), [177, 177, 177, 73], 1), "pressed border {:?}", px(&prs, w, 0, mid));
            // Bottom underglow and both edge rows stay within 1 level of hover.
            assert!(alpha(&hov, w, cx, h - 1) > 120);
            assert!(near(px(&prs, w, cx, h - 1), px(&hov, w, cx, h - 1), 1));
            for x in [0, cx, w - 1] {
                for y in [0, h - 1] { assert!(near(px(&prs, w, x, y), px(&hov, w, x, y), 1)); }
            }
            // Mark-free column: pure depression ramp, row 1 <= 2 alpha, symmetric rows.
            let plain = 2;
            assert_eq!(alpha(&hov, w, plain, h - 1), 0);
            assert_eq!(alpha(&prs, w, plain, mid), peak);
            assert!(alpha(&prs, w, plain, 1) <= 2);
            for y in 0..h { assert!(alpha(&prs, w, plain, y).abs_diff(alpha(&prs, w, plain, h - 1 - y)) <= 1); }
            assert!(alpha(&prs, w, plain, 2) < peak);
            // Where hover draws nothing, the depression is neutral black.
            for i in (0..prs.len()).step_by(4) {
                if hov[i + 3] == 0 { assert_eq!(&prs[i..i + 3], &[0, 0, 0]); }
                assert!(prs[i + 3] >= hov[i + 3]);
            }
        }
    }
    #[test]
    fn tray_pressed_bgra_premultiplies_depression_under_hover_marks() {
        for (wu, hu, scale) in [(29_u32, 40_u32, 1.0_f32), (36, 50, 1.25)] {
            let (w, h) = (wu as usize, hu as usize);
            let (cx, mid) = (w / 2, h / 2);
            let hov = render_tray_widget_hover_bgra(wu, hu, false, scale);
            let prs = render_tray_widget_hover_bgra(wu, hu, true, scale);
            let at = |buf: &[u8], x: usize, y: usize| { let i = (y * w + x) * 4; [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]] };
            // Hover premultiplied mark contribution is unchanged by the depression.
            for i in (0..prs.len()).step_by(4) {
                for c in 0..3 { assert!(prs[i + c].abs_diff(hov[i + c]) <= 1); }
            }
            assert_eq!(at(&prs, cx, mid), [0, 0, 0, 28]);
            assert!(near(at(&prs, 0, mid), [51, 51, 51, 73], 1));
            assert!(near(at(&prs, cx, h - 1), at(&hov, cx, h - 1), 1));
            assert_eq!(&prs[0..4], &[0, 0, 0, 0]);
        }
    }
}
