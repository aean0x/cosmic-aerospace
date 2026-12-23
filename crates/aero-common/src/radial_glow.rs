// SPDX-License-Identifier: GPL-3.0-only

/// Renders Windows 7 Superbar 4-stop elliptical radial hot-track glow into an RGBA8 pixel buffer
/// suitable for `iced::widget::image::Handle::from_rgba(width, height, bytes)`.
///
/// Matches ATP `Task.qml:930, 959-962`:
/// - `0.00`: `mix(#EAEAEA, rgb, 0.20)` @ `1.00` alpha
/// - `0.50`: `rgb` @ `0.75` alpha
/// - `0.75`: `rgb` @ `0.40` alpha
/// - `1.00`: `rgb` @ `0.15` alpha
///
/// Runs identically on both `tiny-skia` and `wgpu` (avoiding `iced::Gradient::Radial` absence).
pub fn render_hot_track_rgba(
    width: u32,
    height: u32,
    cursor_x_norm: f32,
    rgb: [u8; 3],
    intensity: f32,
) -> Vec<u8> {
    let w = width.max(1) as usize;
    let h = height.max(1) as usize;
    let mut out = vec![0u8; w * h * 4];
    let intensity = intensity.clamp(0.0, 1.0);
    if intensity <= 0.001 {
        return out;
    }

    let cx = cursor_x_norm.clamp(0.0, 1.0) * (w as f32);
    let cy = (h as f32) * 0.85;
    let rx = ((w as f32) * 0.65).max(1.0);
    let ry = ((h as f32) * 1.15).max(1.0);

    let r_base = rgb[0] as f32;
    let g_base = rgb[1] as f32;
    let b_base = rgb[2] as f32;

    // Qt.tint("#eaeaea", opacify(glowColor, 0.20))
    let r_center = 234.0 * 0.80 + r_base * 0.20;
    let g_center = 234.0 * 0.80 + g_base * 0.20;
    let b_center = 234.0 * 0.80 + b_base * 0.20;

    for y in 0..h {
        let dy = ((y as f32 + 0.5) - cy) / ry;
        let dy2 = dy * dy;
        for x in 0..w {
            let dx = ((x as f32 + 0.5) - cx) / rx;
            let dist = (dx * dx + dy2).sqrt();
            if dist >= 1.25 {
                continue;
            }
            let d = dist.clamp(0.0, 1.0);

            let (r, g, b, stop_alpha) = if d < 0.50 {
                let t = d / 0.50;
                (
                    r_center + (r_base - r_center) * t,
                    g_center + (g_base - g_center) * t,
                    b_center + (b_base - b_center) * t,
                    1.0 + (0.75 - 1.0) * t,
                )
            } else if d < 0.75 {
                let t = (d - 0.50) / 0.25;
                (r_base, g_base, b_base, 0.75 + (0.40 - 0.75) * t)
            } else {
                let t = (d - 0.75) / 0.25;
                (r_base, g_base, b_base, 0.40 + (0.15 - 0.40) * t)
            };

            // Smooth outer feather between 1.0 and 1.25 to eliminate rectangular edge clip
            let edge_fade = if dist > 1.0 {
                1.0 - ((dist - 1.0) / 0.25)
            } else {
                1.0
            };

            let alpha = (stop_alpha * edge_fade * intensity).clamp(0.0, 1.0);
            let idx = (y * w + x) * 4;
            // iced::widget::image::Handle::from_rgba expects straight RGBA8
            out[idx] = r.round().clamp(0.0, 255.0) as u8;
            out[idx + 1] = g.round().clamp(0.0, 255.0) as u8;
            out[idx + 2] = b.round().clamp(0.0, 255.0) as u8;
            out[idx + 3] = (alpha * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }

    out
}

/// Renders Windows 7 Aero taskbar button 3D convex glass sheen and corner glows into a
/// straight RGBA8 pixel buffer suitable for iced::widget::image::Handle::from_rgba.
///
/// Applied to BOTH unfocused and focused running tiles:
/// - Curved/slanted upper-half glass specular highlight (~0%..48% height with soft horizon bend)
/// - Luminous top-left corner radial glass bloom (gives unfocused and focused buttons 3D depth)
/// - Secondary top-right corner bloom and subtle bottom-edge internal glass bounce
pub fn render_tile_glass_glow_rgba(width: u32, height: u32, active: bool) -> Vec<u8> {
    let w = width.max(1) as usize;
    let h = height.max(1) as usize;
    let mut out = vec![0u8; w * h * 4];

    let (sky_r, sky_g, sky_b) = (224.0_f32, 243.0_f32, 255.0_f32);
    let (top_band_peak, tl_peak, tr_peak, bottom_peak) = if active {
        (0.28_f32, 0.44_f32, 0.28_f32, 0.24_f32)
    } else {
        (0.17_f32, 0.28_f32, 0.11_f32, 0.08_f32)
    };

    for y in 0..h {
        let v = (y as f32 + 0.5) / (h as f32);
        for x in 0..w {
            let u = (x as f32 + 0.5) / (w as f32);

            // 1. Curved/slanted upper-half Aero glass reflection band.
            let horizon = 0.50 - 0.07 * u;
            let band_alpha = if v < horizon + 0.06 {
                let edge = ((horizon + 0.06 - v) / 0.12).clamp(0.0, 1.0);
                let smooth_edge = edge * edge * (3.0 - 2.0 * edge);
                let vert = (1.0 - (v / horizon.max(0.01)).clamp(0.0, 1.0) * 0.48).clamp(0.0, 1.0);
                let horiz = 0.72 + 0.28 * (1.0 - u);
                top_band_peak * smooth_edge * vert * horiz
            } else {
                0.0
            };

            // 2. Top-left corner radial glass glow.
            let dx_tl = (u - 0.04) / 0.46;
            let dy_tl = (v - 0.06) / 0.80;
            let d_tl = (dx_tl * dx_tl + dy_tl * dy_tl).sqrt();
            let tl_falloff = (1.0 - d_tl).clamp(0.0, 1.0);
            let tl_alpha = tl_peak * tl_falloff * tl_falloff;

            // 3. Top-right corner radial glass glow.
            let dx_tr = (u - 0.96) / 0.36;
            let dy_tr = (v - 0.08) / 0.70;
            let d_tr = (dx_tr * dx_tr + dy_tr * dy_tr).sqrt();
            let tr_falloff = (1.0 - d_tr).clamp(0.0, 1.0);
            let tr_alpha = tr_peak * tr_falloff * tr_falloff;

            // 4. Soft bottom-edge internal glass bounce.
            let dx_b = (u - 0.50) / 0.68;
            let dy_b = (v - 1.02) / 0.42;
            let d_b = (dx_b * dx_b + dy_b * dy_b).sqrt();
            let b_falloff = (1.0 - d_b).clamp(0.0, 1.0);
            let b_alpha = bottom_peak * b_falloff * b_falloff;

            let total_alpha = (1.0
                - (1.0 - band_alpha) * (1.0 - tl_alpha) * (1.0 - tr_alpha) * (1.0 - b_alpha))
                .clamp(0.0, 0.78);
            if total_alpha <= 0.002 {
                continue;
            }

            let sky_mix = (b_alpha / (total_alpha + 1e-4)).clamp(0.0, 0.65);
            let r = 255.0 * (1.0 - sky_mix) + sky_r * sky_mix;
            let g = 255.0 * (1.0 - sky_mix) + sky_g * sky_mix;
            let b = 255.0 * (1.0 - sky_mix) + sky_b * sky_mix;

            let idx = (y * w + x) * 4;
            out[idx] = r.round().clamp(0.0, 255.0) as u8;
            out[idx + 1] = g.round().clamp(0.0, 255.0) as u8;
            out[idx + 2] = b.round().clamp(0.0, 255.0) as u8;
            out[idx + 3] = (total_alpha * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radial_lut_bounds_and_peak_at_cursor() {
        let bytes = render_hot_track_rgba(60, 40, 0.5, [0x33, 0xC2, 0xFF], 1.0);
        assert_eq!(bytes.len(), 60 * 40 * 4);
        // Peak near (30, 34) -> bright center tint with near-255 alpha
        let peak_idx = (34 * 60 + 30) * 4;
        assert!(bytes[peak_idx + 3] >= 245);
        assert!(bytes[peak_idx] > 180);
        // Far top-left corner (0, 0) has lower alpha than center
        assert!(bytes[3] < bytes[peak_idx + 3]);
    }

    #[test]
    fn radial_lut_zero_intensity_is_transparent() {
        let bytes = render_hot_track_rgba(60, 40, 0.5, [0x33, 0xC2, 0xFF], 0.0);
        assert!(bytes.iter().all(|&b| b == 0));
    }

    #[test]
    fn tile_glass_glow_has_corner_bloom_on_both_unfocused_and_focused() {
        let unfocused = render_tile_glass_glow_rgba(160, 40, false);
        let focused = render_tile_glass_glow_rgba(160, 40, true);
        assert_eq!(unfocused.len(), 160 * 40 * 4);
        assert_eq!(focused.len(), 160 * 40 * 4);

        let alpha_at = |buf: &[u8], x: usize, y: usize| buf[(y * 160 + x) * 4 + 3];
        assert!(alpha_at(&unfocused, 4, 3) > alpha_at(&unfocused, 140, 28) + 30);
        assert!(alpha_at(&focused, 4, 3) > alpha_at(&unfocused, 4, 3));
        assert!(alpha_at(&unfocused, 80, 4) > alpha_at(&unfocused, 80, 26));
    }
}

/// Renders the authentic Windows 7 taskbar tray/notification widget hover into a straight
/// RGBA8 pixel buffer (`iced::widget::image::Handle::from_rgba`).
///
/// Two motifs, matching the Win7 tray hover:
/// - Twin 1px subtle frosted-glass vertical hairlines on the left and right edges of the
///   widget cell, spanning about 80% of the taskbar height and fading out before the top
///   and bottom edges (no box outline).
/// - A triangular blue-white spike rising from the very bottom edge of the taskbar: widest
///   at the bottom edge and narrowing linearly to a point behind the icon.
///
/// `pressed` (or active/popup-open) strengthens the glow and adds a subtle interior tint.
/// `scale` is the render scale factor so the 1px borders stay crisp on HiDPI outputs.
pub fn render_tray_widget_hover_rgba(
    width: u32,
    height: u32,
    pressed: bool,
    scale: f32,
) -> Vec<u8> {
    let w = width.max(1) as usize;
    let h = height.max(1) as usize;
    let mut out = vec![0u8; w * h * 4];
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    // Border thickness: one physical pixel expressed in buffer pixels.
    let line_px = (1.0 / scale).max(1.0 / 4.0);

    let (glow_peak, tint_peak, line_peak) = if pressed {
        (0.644_f32, 0.12_f32, 0.25_f32)
    } else {
        (0.532_f32, 0.0_f32, 0.20_f32)
    };

    let wf = w as f32;
    let hf = h as f32;
    let cx = wf * 0.5;
    // Triangular spike anchored flush at the bottom edge. Its base width follows the taskbar
    // height (capped by the cell width) so wide cells such as the clock keep a spike, not a band.
    let base_half = (wf * 0.40).min(hf * 0.36).max(1.0);
    let spike_h = (hf * 0.55 * 0.70).max(1.0);
    let glow_rgb = [214.0_f32, 232.0_f32, 250.0_f32];

    for y in 0..h {
        let py = y as f32 + 0.5;
        let v = py / hf;
        for x in 0..w {
            let px = x as f32 + 0.5;

            // t: 0 at the bottom edge, 1 at the tip of the spike.
            let t = (hf - py) / spike_h;
            let glow = if t < 1.0 {
                let half = base_half * (1.0 - t) + 0.6;
                let dx = (px - cx).abs();
                if dx < half {
                    let side = 1.0 - dx / half;
                    glow_peak * side * (1.0 - t)
                } else {
                    0.0
                }
            } else {
                0.0
            };
            let tint = tint_peak * (0.35 + 0.65 * v);
            let mut a = 1.0 - (1.0 - glow) * (1.0 - tint);
            let mut rgb = glow_rgb;

            // Twin vertical glass borders with coverage for fractional physical pixels.
            let dist_edge = px.min(wf - px);
            let coverage = (line_px - dist_edge + 0.5).clamp(0.0, 1.0);
            if coverage > 0.0 {
                // ~67% span, centered: invisible within ~16.5% of each edge (about 6-7px on a
                // 40px bar). The top and bottom ~28% of the border's length dissolve smoothly
                // (smoothstep ramp) into the glass instead of ending sharply.
                let ramp = |t: f32| {
                    let t = t.clamp(0.0, 1.0);
                    t * t * (3.0 - 2.0 * t)
                };
                let top = ramp((v - 0.165) / 0.19);
                let bottom = ramp((0.835 - v) / 0.19);
                let line_a = line_peak * top * bottom * coverage;
                if line_a > 0.0 {
                    let out_a = line_a + a * (1.0 - line_a);
                    if out_a > 0.0 {
                        for c in 0..3 {
                            rgb[c] = (255.0 * line_a + rgb[c] * a * (1.0 - line_a)) / out_a;
                        }
                    }
                    a = out_a;
                }
            }

            if a <= 0.002 {
                continue;
            }
            let idx = (y * w + x) * 4;
            out[idx] = rgb[0].round().clamp(0.0, 255.0) as u8;
            out[idx + 1] = rgb[1].round().clamp(0.0, 255.0) as u8;
            out[idx + 2] = rgb[2].round().clamp(0.0, 255.0) as u8;
            out[idx + 3] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }

    out
}

#[cfg(test)]
mod tray_widget_hover_tests {
    use super::*;

    fn alpha(buf: &[u8], w: usize, x: usize, y: usize) -> u8 {
        buf[(y * w + x) * 4 + 3]
    }

    fn glow_half_width(buf: &[u8], w: usize, y: usize) -> usize {
        (1..w - 1).filter(|&x| alpha(buf, w, x, y) > 12).count()
    }

    #[test]
    fn tray_hover_has_twin_vertical_borders_and_bottom_spike() {
        let (w, h) = (26usize, 40usize);
        let buf = render_tray_widget_hover_rgba(w as u32, h as u32, false, 1.0);
        assert_eq!(buf.len(), w * h * 4);
        // Twin 1px vertical hairlines at mid-height, visible but subtler than the spike.
        let mid_line = alpha(&buf, w, 0, 20);
        assert!(mid_line > alpha(&buf, w, 2, 20) + 30);
        assert!(alpha(&buf, w, w - 1, 20) > alpha(&buf, w, w - 3, 20) + 30);
        assert!(mid_line < 100, "borders stay subtle, got {mid_line}");
        // Hairlines span ~80% of the height: gone near the top and bottom edges.
        for y in [0usize, 1, h - 2, h - 1] {
            assert!(alpha(&buf, w, 0, y) < 8, "left hairline reaches edge row {y}");
            assert!(alpha(&buf, w, w - 1, y) < 8, "right hairline reaches edge row {y}");
        }
        // No horizontal box outline: top middle stays clean.
        assert!(alpha(&buf, w, w / 2, 0) < 8);
        assert!(alpha(&buf, w, w / 2, 3) < 8);
        // Bottom-center spike is the brightest interior point and fades upward.
        let bottom = alpha(&buf, w, w / 2, h - 1);
        assert!(bottom > 120);
        assert!(bottom > alpha(&buf, w, w / 2, h / 2) + 80);
        // Spike: widest at the bottom edge, narrowing upward (triangular, not round).
        let w_bottom = glow_half_width(&buf, w, h - 1);
        let w_lower = glow_half_width(&buf, w, h - 6);
        let w_mid = glow_half_width(&buf, w, h - 14);
        assert!(w_bottom > w_lower && w_lower > w_mid, "{w_bottom} {w_lower} {w_mid}");
        // Spike fades out well before the top of the cell.
        assert_eq!(alpha(&buf, w, w / 2, h / 4), 0);
    }

    #[test]
    fn tray_hover_spike_width_does_not_grow_with_wide_cells() {
        let wide = render_tray_widget_hover_rgba(80, 40, false, 1.0);
        let wider = render_tray_widget_hover_rgba(120, 40, false, 1.0);
        let a = glow_half_width(&wide, 80, 39);
        let b = glow_half_width(&wider, 120, 39);
        assert!(a > 0 && b <= a + 2, "wider cell spike {b} vs wide {a}");
        // Base stays well under the cell width instead of stretching across it.
        assert!(a < 40, "wide cell spike base {a} too broad");
    }

    #[test]
    fn tray_hover_pressed_is_stronger_than_hover() {
        let (w, h) = (26usize, 40usize);
        let hover = render_tray_widget_hover_rgba(w as u32, h as u32, false, 1.0);
        let pressed = render_tray_widget_hover_rgba(w as u32, h as u32, true, 1.0);
        assert!(alpha(&pressed, w, w / 2, h - 1) > alpha(&hover, w, w / 2, h - 1));
        // Pressed adds a subtle interior tint in the upper area.
        assert!(alpha(&pressed, w, w / 2, 6) > alpha(&hover, w, w / 2, 6));
        // Same twin border motif.
        assert!(alpha(&pressed, w, 0, 20) > 50);
    }
}
