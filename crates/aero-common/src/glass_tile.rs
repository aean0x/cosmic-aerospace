// SPDX-License-Identifier: GPL-3.0-only
//! Rasterised recessed Aero glass tiles for Superbar workspace buttons (Option A).
//! Each (pixel size, state, hover step) is rendered once and cached by the caller, so
//! steady-state frames only composite cached textures.

use crate::color::{SKY_GLASS_PRESET, aero_palette};
use crate::dwm::{hsv_to_rgb, rgb_to_hsv};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GlassTileState { Inactive, Active, Urgent }

type Rgba = [f32; 4];
const WHITE: [u8; 3] = [255, 255, 255];

fn c8(rgb: [u8; 3], a: f32) -> Rgba { [rgb[0] as f32, rgb[1] as f32, rgb[2] as f32, a] }
fn a8(a: f32) -> f32 { a / 255.0 }
fn lerp(a: Rgba, b: Rgba, t: f32) -> Rgba { let t = t.clamp(0.0, 1.0); std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t) }
fn over(dst: &mut Rgba, src: Rgba) {
    let (sa, da) = (src[3].clamp(0.0, 1.0), dst[3]);
    let oa = sa + da * (1.0 - sa);
    if oa <= 0.0 { *dst = [0.0; 4]; return; }
    for i in 0..3 { dst[i] = (src[i] * sa + dst[i] * da * (1.0 - sa)) / oa; }
    dst[3] = oa;
}
fn with_a(mut c: Rgba, k: f32) -> Rgba { c[3] *= k; c }
/// Piecewise-linear vertical gradient through `s` (offsets ascending).
fn stops(s: &[(f32, Rgba)], t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    for w in s.windows(2) {
        if t <= w[1].0 { return lerp(w[0].1, w[1].1, if w[1].0 <= w[0].0 { 0.0 } else { (t - w[0].0) / (w[1].0 - w[0].0) }); }
    }
    s.last().map_or([0.0; 4], |l| l.1)
}
/// Signed distance to a rounded rectangle `b` = [x0, y0, x1, y1] (negative inside).
fn sd_rrect(px: f32, py: f32, b: [f32; 4], r: f32) -> f32 {
    let r = r.max(0.0);
    let (cx, cy) = ((b[0] + b[2]) * 0.5, (b[1] + b[3]) * 0.5);
    let (hx, hy) = (((b[2] - b[0]) * 0.5 - r).max(0.0), ((b[3] - b[1]) * 0.5 - r).max(0.0));
    let (qx, qy) = ((px - cx).abs() - hx, (py - cy).abs() - hy);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}
/// Coverage of the interior, antialiased over one device pixel (`scale` = device px per logical px).
fn cov(d: f32, scale: f32) -> f32 { (0.5 - d * scale).clamp(0.0, 1.0) }
/// Coverage of a one-device-pixel stroke centred on the edge.
fn stroke(d: f32, scale: f32) -> f32 { (1.0 - d.abs() * scale).clamp(0.0, 1.0) }
/// One-device-pixel horizontal line coverage at logical `ly`, spanning [x0, x1].
fn hline(px: f32, py: f32, ly: f32, x0: f32, x1: f32, scale: f32) -> f32 {
    if px < x0 || px > x1 { 0.0 } else { (1.0 - (py - ly).abs() * scale).clamp(0.0, 1.0) }
}
fn glow_falloff(d: f32, blur: f32) -> f32 { if d <= 0.0 { 1.0 } else { (-(d * d) / (blur * blur * 1.1)).exp() } }
fn radial(px: f32, py: f32, cx: f32, cy: f32, rx: f32, ry: f32, power: f32) -> f32 {
    let d = ((px - cx) / rx.max(0.01)).hypot((py - cy) / ry.max(0.01));
    if d < 1.0 { (1.0 - d).powf(power) } else { 0.0 }
}
fn inset(b: [f32; 4], d: f32) -> [f32; 4] { [b[0] + d, b[1] + d, b[2] - d, b[3] - d] }


/// Re-hue a mockup colour (authored against the Win7 sky glass preset) onto the live glass tint.
/// Near-neutral colours (whites, blacks) and the warm urgent amber are left untouched by callers.
fn retint(rgb: [u8; 3], tint: [f32; 3]) -> [u8; 3] {
    let (h, s, v) = rgb_to_hsv(rgb.map(|c| c as f32 / 255.0));
    if s < 4.0 { return rgb; }
    let (th, ts, _) = rgb_to_hsv(tint);
    let (sh, ss, _) = rgb_to_hsv(SKY_GLASS_PRESET.rgb_f32());
    let s2 = if ss > 1.0 { (s * (ts / ss)).clamp(0.0, 100.0) } else { s };
    hsv_to_rgb(h + (th - sh), s2, v).map(|c| (c * 255.0).round().clamp(0.0, 255.0) as u8)
}
fn tc(rgb: [u8; 3], a: f32, tint: [f32; 3]) -> Rgba { c8(retint(rgb, tint), a) }

struct Lit { fill: Vec<(f32, Rgba)>, bloom: (f32, f32, Rgba, f32), outer: Rgba, bevel: Rgba, spec: f32, glows: Vec<(Rgba, f32, f32)> }

fn lit_style(state: GlassTileState, tint: [f32; 3]) -> Lit {
    match state {
        GlassTileState::Urgent => {
            let p = aero_palette::ATTENTION_PUMPKIN_RGB;
            Lit {
                fill: vec![(0.0, c8([255, 236, 190], a8(190.0))), (0.45, c8(p, a8(190.0))), (1.0, c8([255, 206, 110], a8(200.0)))],
                bloom: (0.9, 0.45, c8([255, 220, 120], 0.45), 1.4),
                outer: c8([120, 62, 0], a8(200.0)), bevel: c8([255, 226, 170], a8(220.0)), spec: a8(120.0),
                glows: vec![(c8([255, 150, 0], 0.55), 3.0, 0.5), (c8([255, 176, 40], 0.35), 1.2, 0.0)],
            }
        }
        GlassTileState::Active => Lit {
            fill: vec![(0.0, tc([226, 244, 255], a8(150.0), tint)), (0.34, tc([150, 212, 250], a8(110.0), tint)), (0.60, tc([70, 170, 236], a8(110.0), tint)), (1.0, tc([110, 206, 252], a8(160.0), tint))],
            bloom: (1.0, 0.42, tc([190, 235, 255], 0.55, tint), 1.4),
            outer: c8([0, 0, 0], a8(150.0)), bevel: c8(WHITE, a8(205.0)), spec: a8(120.0),
            glows: vec![(tc([150, 215, 255], 0.42, tint), 2.6, 0.5)],
        },
        // Hover lift: soft white glass.
        GlassTileState::Inactive => Lit {
            fill: vec![(0.0, c8(WHITE, a8(128.0))), (0.45, tc([214, 236, 253], a8(74.0), tint)), (1.0, tc([196, 228, 252], a8(90.0), tint))],
            bloom: (0.62, 0.55, c8(WHITE, 0.30), 1.6),
            outer: c8([0, 0, 0], a8(150.0)), bevel: c8(WHITE, a8(150.0)), spec: a8(90.0),
            glows: vec![(tc([170, 220, 255], 0.28, tint), 2.2, 0.3)],
        },
    }
}

/// Render one tile of `tile` logical px square into a `(tile + 2 * pad)` square straight-alpha
/// RGBA buffer at `scale` device px per logical px. `pad` leaves room for the outer glow.
/// `hover` (0..=1) blends toward the soft white glass lift.
pub fn render_glass_tile_rgba(tile: u32, pad: u32, scale: f32, state: GlassTileState, hover: f32, tint: [f32; 3]) -> (u32, u32, Vec<u8>) {
    let scale = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    let side = (((tile + 2 * pad) as f32) * scale).round().max(1.0) as u32;
    let mut out = vec![0u8; (side * side * 4) as usize];
    let hover = hover.clamp(0.0, 1.0);
    let (t, p) = (tile as f32, pad as f32);
    let g = [p, p, p + t, p + t];
    let r = 2.0;
    let recessed = state == GlassTileState::Inactive;
    let base = lit_style(state, tint);
    let lift = lit_style(GlassTileState::Inactive, tint);
    // Weight of the recessed look versus the lit look.
    let rec_w = if recessed { 1.0 - hover } else { 0.0 };
    let lit_w = 1.0 - rec_w;
    // Lit style: inactive+hover uses the lift style; active/urgent blend slightly toward it on hover.
    let hover_mix = if recessed { 0.0 } else { hover * 0.4 };

    for y in 0..side {
        for x in 0..side {
            let (px, py) = ((x as f32 + 0.5) / scale, (y as f32 + 0.5) / scale);
            let d = sd_rrect(px, py, g, r);
            let inside = cov(d, scale);
            let v = ((py - p) / t).clamp(0.0, 1.0);
            let mut o: Rgba = [0.0; 4];

            if rec_w > 0.0 {
                let od = sd_rrect(px, py, inset(g, -0.5), r + 0.5);
                over(&mut o, [0.0, 0.0, 0.0, a8(120.0) * stroke(od, scale) * rec_w]);
                if inside > 0.0 {
                    let f = stops(&[(0.0, tc([0, 12, 32], a8(70.0), tint)), (0.45, tc([0, 16, 40], a8(40.0), tint)), (1.0, tc([200, 230, 255], a8(30.0), tint))], v);
                    over(&mut o, with_a(f, inside * rec_w));
                    let gi = inset(g, 1.0);
                    let di = sd_rrect(px, py, gi, r - 0.5);
                    let vi = ((py - gi[1]) / (t - 2.0)).clamp(0.0, 1.0);
                    let sh = stops(&[(0.0, [0.0, 0.0, 0.0, a8(110.0)]), (0.18, [0.0, 0.0, 0.0, a8(30.0)]), (0.5, [0.0; 4]), (1.0, [0.0; 4])], vi);
                    over(&mut o, [0.0, 0.0, 0.0, sh[3] * cov(di, scale) * rec_w]);
                    over(&mut o, c8(WHITE, a8(46.0) * stroke(di, scale) * rec_w));
                }
                over(&mut o, c8(WHITE, a8(70.0) * hline(px, py, g[3] + 0.5, g[0] + 2.0, g[2] - 2.0, scale) * rec_w));
            }

            if lit_w > 0.0 {
                let glow_w = if recessed { lit_w } else { 1.0 };
                let mut glows: Vec<(Rgba, f32, f32)> = if recessed { lift.glows.clone() } else { base.glows.clone() };
                if !recessed && hover > 0.0 { glows.push(with_glow(lift.glows[0], hover * 0.6)); }
                for (col, blur, spread) in glows {
                    let gd = sd_rrect(px, py, inset(g, -spread), r + spread);
                    if gd > -0.5 { over(&mut o, with_a(col, glow_falloff(gd.max(0.0), blur) * glow_w * (1.0 - inside))); }
                }
                let outer = lerp(base.outer, lift.outer, hover_mix);
                let od = sd_rrect(px, py, inset(g, -0.5), r + 0.5);
                over(&mut o, with_a(outer, stroke(od, scale) * lit_w));
                if inside > 0.0 {
                    let f0 = if recessed { stops(&lift.fill, v) } else { stops(&base.fill, v) };
                    let f = if hover_mix > 0.0 { lerp(f0, stops(&lift.fill, v), hover_mix) } else { f0 };
                    over(&mut o, with_a(f, inside * lit_w));
                    let (by, bh, bc, bp) = if recessed { lift.bloom } else { base.bloom };
                    let bl = radial(px, py, p + t * 0.5, p + t * by, t * 0.62, t * bh, bp);
                    let bc = if hover_mix > 0.0 { lerp(bc, lift.bloom.2, hover_mix) } else { bc };
                    over(&mut o, with_a(bc, bl * inside * lit_w));
                    let di = sd_rrect(px, py, inset(g, 1.0), r - 0.5);
                    let bevel = if recessed { lift.bevel } else { lerp(base.bevel, lift.bevel, hover_mix) };
                    over(&mut o, with_a(bevel, stroke(di, scale) * lit_w));
                    let top = [g[0] + 2.0, g[1] + 1.5, g[2] - 2.0, g[1] + t * 0.46];
                    let tv = ((py - top[1]) / (top[3] - top[1])).clamp(0.0, 1.0);
                    let spec = if recessed { lift.spec } else { base.spec };
                    over(&mut o, c8(WHITE, spec * (1.0 - tv) * cov(sd_rrect(px, py, top, 1.2), scale) * lit_w));
                    if state == GlassTileState::Active {
                        over(&mut o, c8(WHITE, a8(150.0) * hline(px, py, g[1] + 1.5, g[0] + 2.0, g[2] - 2.0, scale) * lit_w));
                    }
                }
            }
            let i = ((y * side + x) * 4) as usize;
            for k in 0..3 { out[i + k] = o[k].round().clamp(0.0, 255.0) as u8; }
            out[i + 3] = (o[3] * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    (side, side, out)
}

fn with_glow(g: (Rgba, f32, f32), k: f32) -> (Rgba, f32, f32) { (with_a(g.0, k), g.1, g.2) }

#[cfg(test)]
mod tests {
    use super::*;
    const SKY: [f32; 3] = [0x74 as f32 / 255.0, 0xB8 as f32 / 255.0, 0xFC as f32 / 255.0];
    fn px(buf: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] { let i = ((y * w + x) * 4) as usize; [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]] }
    fn weight(s: GlassTileState, hv: f32) -> u32 {
        let (w, _, b) = render_glass_tile_rgba(28, 3, 2.0, s, hv, SKY);
        let p = px(&b, w, w / 2, w / 2);
        (p[0] as u32 + p[1] as u32 + p[2] as u32) * p[3] as u32
    }
    #[test]
    fn tiles_render_at_scaled_size_with_transparent_corners() {
        let (w, h, b) = render_glass_tile_rgba(28, 3, 2.0, GlassTileState::Inactive, 0.0, SKY);
        assert_eq!((w, h, b.len()), (68, 68, 68 * 68 * 4));
        assert_eq!(px(&b, w, 0, 0)[3], 0);
    }
    #[test]
    fn inactive_tile_is_recessed_darker_and_hover_lifts_it() {
        let (inactive, hovered, active) = (weight(GlassTileState::Inactive, 0.0), weight(GlassTileState::Inactive, 1.0), weight(GlassTileState::Active, 0.0));
        assert!(hovered > inactive && active > inactive, "{inactive} {hovered} {active}");
    }
    #[test]
    fn urgent_tile_is_warm_amber() {
        let (w, _, b) = render_glass_tile_rgba(28, 3, 2.0, GlassTileState::Urgent, 0.0, SKY);
        let p = px(&b, w, w / 2, w / 2 + 6);
        assert!(p[0] > p[2] + 40 && p[3] > 120, "{p:?}");
    }

    #[test]
    fn active_tile_hue_follows_the_glass_tint() {
        let hue = |tint| {
            let (w, _, b) = render_glass_tile_rgba(28, 3, 2.0, GlassTileState::Active, 0.0, tint);
            let p = px(&b, w, w / 2, w / 2 + 8);
            rgb_to_hsv([p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0]).0
        };
        let green = hue([0.25, 0.80, 0.35]);
        let sky = hue(SKY);
        assert!((sky - 205.0).abs() < 25.0, "sky hue {sky}");
        assert!((green - 130.0).abs() < 35.0, "green hue {green}");
    }
}
