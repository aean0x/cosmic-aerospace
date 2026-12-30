// SPDX-License-Identifier: GPL-3.0-only
//! Rasterised flat Aero glass label tiles for Superbar workspace buttons (Option A).
//! Each tile is a flat sheet of glass laid on the taskbar: a 1 px dark hairline outer edge,
//! a 1 px crisp inner bevel highlight, and a flat vertical glass sheen. No outer glow is drawn,
//! so nothing is painted outside the tile. The click illumination is a radial bloom that expands
//! from the tile centre and is clipped strictly inside the inner bevel.
//! Each (pixel size, state, hover step, bloom step) is rendered once and cached by the caller.

use crate::color::{SKY_GLASS_PRESET, aero_palette};
use crate::dwm::{hsv_to_rgb, rgb_to_hsv};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GlassTileState { Inactive, Active, Urgent }

/// Click illumination: snappy 150 ms centre-outward glow-in, then a smooth settle to active idle.
pub const CLICK_GLOW_IN_MS: f32 = 150.0;
pub const CLICK_SETTLE_MS: f32 = 260.0;
/// Short hover glow-in (and identical reverse glow-out) duration.
pub const HOVER_GLOW_MS: f32 = 140.0;
/// Quantised glow steps cached per tile.
pub const BLOOM_STEPS: u8 = 12;

/// Glow levels on the jewel scale: inactive idle 0, hover a minor stage, settled active bright,
/// click sparkle peaks at 1 and subsides only a little to the settled active level.
pub const HOVER_MINOR_GLOW: f32 = 0.36;
pub const ACTIVE_SETTLED_GLOW: f32 = 0.86;
pub const CLICK_PEAK_GLOW: f32 = 1.15;
/// Extra lift when hovering an already active tile (hover stays a little brighter than active idle).
pub const ACTIVE_HOVER_LIFT: f32 = 0.08;

/// Glow field of a tile: `outer` level outside the expanding sparkle front, `inner` level inside it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TileGlow { pub radius: f32, pub inner: f32, pub outer: f32 }

impl TileGlow {
    pub fn uniform(level: f32) -> Self { Self { radius: 1.0, inner: level, outer: level } }
}

/// Resting glow of a tile for its state and hover progress (0..=1).
pub fn resting_glow(state: GlassTileState, hover: f32) -> f32 {
    let hover = hover.clamp(0.0, 1.0);
    match state {
        GlassTileState::Active => (ACTIVE_SETTLED_GLOW + hover * ACTIVE_HOVER_LIFT).min(0.95),
        _ => hover * HOVER_MINOR_GLOW,
    }
}

/// Click sparkle at `elapsed_ms` after activation, starting from the glow level `start` the tile
/// currently shows (e.g. the minor hover glow) with no dip: the front expands from the centre and
/// the interior rises to the peak over 150 ms, then the whole tile settles slightly below the peak.
pub fn click_sparkle_at(elapsed_ms: f32, start: f32) -> TileGlow {
    let start = start.clamp(0.0, CLICK_PEAK_GLOW);
    if elapsed_ms <= 0.0 { return TileGlow::uniform(start); }
    // Already-active tile re-click: smoothly lift the entire tile uniformly from its idle active
    // peak up to CLICK_PEAK_GLOW (+15%) and settle back down to that idle active peak with no
    // radial wipe underneath and no dip below idle active.
    if start >= ACTIVE_SETTLED_GLOW - 1e-4 {
        let base = start.max(ACTIVE_SETTLED_GLOW);
        if elapsed_ms < CLICK_GLOW_IN_MS {
            let t = elapsed_ms / CLICK_GLOW_IN_MS;
            let e = 1.0 - (1.0 - t).powi(3);
            return TileGlow::uniform(base + (CLICK_PEAK_GLOW - base).max(0.0) * e);
        }
        let s = ((elapsed_ms - CLICK_GLOW_IN_MS) / CLICK_SETTLE_MS).clamp(0.0, 1.0);
        return TileGlow::uniform(CLICK_PEAK_GLOW + (base - CLICK_PEAK_GLOW) * smoothstep(s));
    }
    if elapsed_ms < CLICK_GLOW_IN_MS {
        let t = elapsed_ms / CLICK_GLOW_IN_MS;
        let e = 1.0 - (1.0 - t).powi(3); // ease-out: snappy start, soft arrival at the edges
        let inner = start + (CLICK_PEAK_GLOW - start).max(0.0) * e;
        return TileGlow { radius: e, inner, outer: start };
    }
    let s = ((elapsed_ms - CLICK_GLOW_IN_MS) / CLICK_SETTLE_MS).clamp(0.0, 1.0);
    TileGlow::uniform(CLICK_PEAK_GLOW + (ACTIVE_SETTLED_GLOW - CLICK_PEAK_GLOW) * smoothstep(s))
}
pub fn click_sparkle_done(elapsed_ms: f32) -> bool { elapsed_ms >= CLICK_GLOW_IN_MS + CLICK_SETTLE_MS }

/// Advance a hover glow progress toward hovered (1) or idle (0) at a constant rate, so hover-out
/// retraces the hover-in glow over the same `HOVER_GLOW_MS`.
pub fn step_hover_glow(progress: f32, hovered: bool, dt_ms: f32) -> f32 {
    crate::animation::step_toward(progress, hovered, dt_ms, HOVER_GLOW_MS)
}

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
use crate::animation::smoothstep;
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
/// Coverage of a one-logical-pixel band occupying `d` in [-1, 0] (just inside an edge at d = 0).
fn band_in(d: f32, scale: f32) -> f32 { cov(d, scale) * cov(-1.0 - d, scale) }
fn inset(b: [f32; 4], d: f32) -> [f32; 4] { [b[0] + d, b[1] + d, b[2] - d, b[3] - d] }

#[derive(Clone, Copy)]
struct TintHsv { th: f32, ts: f32, sh: f32, ss: f32 }

impl TintHsv {
    fn new(tint: [f32; 3]) -> Self {
        let (th, ts, _) = rgb_to_hsv(tint);
        let (sh, ss, _) = rgb_to_hsv(SKY_GLASS_PRESET.rgb_f32());
        Self { th, ts, sh, ss }
    }
}

/// Re-hue a mockup colour (authored against the Win7 sky glass preset) onto the live glass tint.
fn retint(rgb: [u8; 3], tint: TintHsv) -> [u8; 3] {
    let (h, s, v) = rgb_to_hsv(rgb.map(|c| c as f32 / 255.0));
    if s < 4.0 { return rgb; }
    let s2 = if tint.ss > 1.0 { (s * (tint.ts / tint.ss)).clamp(0.0, 100.0) } else { s };
    hsv_to_rgb(h + (tint.th - tint.sh), s2, v).map(|c| (c * 255.0).round().clamp(0.0, 255.0) as u8)
}

fn tc(rgb: [u8; 3], a: f32, tint: TintHsv) -> Rgba { c8(retint(rgb, tint), a) }

#[derive(Clone, Copy)]
struct Sheet { fill: [(f32, Rgba); 4], sheen: f32, hairline: Rgba, bevel_top: f32, bevel_side: f32, bloom: Rgba }

fn sheet_style(state: GlassTileState, tint: TintHsv) -> Sheet {
    match state {
        // Subtle flat glass lying on the taskbar.
        GlassTileState::Inactive => Sheet {
            fill: [(0.0, c8(WHITE, a8(62.0))), (0.48, c8(WHITE, a8(30.0))), (0.52, tc([210, 232, 252], a8(26.0), tint)), (1.0, tc([200, 228, 252], a8(44.0), tint))],
            sheen: a8(34.0), hairline: c8([0, 8, 20], a8(120.0)), bevel_top: a8(120.0), bevel_side: a8(70.0),
            bloom: c8(WHITE, 0.0),
        },
        // Active idle: calm accent-tinted glow, brighter than inactive but calmer than hover.
        GlassTileState::Active => Sheet {
            fill: [(0.0, tc([236, 248, 255], a8(225.0), tint)), (0.48, tc([190, 228, 253], a8(190.0), tint)), (0.52, tc([120, 196, 244], a8(195.0), tint)), (1.0, tc([160, 220, 253], a8(220.0), tint))],
            sheen: a8(80.0), hairline: c8([0, 10, 26], a8(150.0)), bevel_top: a8(225.0), bevel_side: a8(160.0),
            bloom: lerp(c8(WHITE, 0.92), tc([200, 236, 255], 0.92, tint), 0.35),
        },
        GlassTileState::Urgent => { let p = aero_palette::ATTENTION_PUMPKIN_RGB; Sheet {
            fill: [(0.0, c8([255, 236, 190], a8(200.0))), (0.48, c8(p, a8(180.0))), (0.52, c8(p, a8(190.0))), (1.0, c8([255, 206, 110], a8(210.0)))],
            sheen: a8(80.0), hairline: c8([90, 44, 0], a8(170.0)), bevel_top: a8(220.0), bevel_side: a8(160.0),
            bloom: c8([255, 236, 190], 0.9),
        } },
    }
}

/// Render one tile of `tile` logical px square into a `(tile + 2 * pad)` square straight-alpha
/// RGBA buffer at `scale` device px per logical px. `hover` (0..=1) brightens the sheet.
/// `bloom` = (radius, intensity) from [`click_bloom_at`]; intensity 0 draws no bloom.
pub fn render_glass_tile_rgba(tile: u32, pad: u32, scale: f32, state: GlassTileState, glow: TileGlow, tint: [f32; 3]) -> (u32, u32, Vec<u8>) {
    render_glass_tile_rgba_ex(tile, pad, scale, state, glow, tint, false)
}

/// Same as [`render_glass_tile_rgba`], plus the occupied-workspace miniature window silhouette
/// (a smaller faded white outline with a lightly shaded interior) when `occupied` is true.
pub fn render_glass_tile_rgba_ex(tile: u32, pad: u32, scale: f32, state: GlassTileState, glow: TileGlow, tint: [f32; 3], occupied: bool) -> (u32, u32, Vec<u8>) {
    let scale = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    let side = (((tile + 2 * pad) as f32) * scale).round().max(1.0) as u32;
    let mut out = vec![0u8; (side * side * 4) as usize];
    let br = glow.radius.clamp(0.0, 1.0);
    let (g_in, g_out) = (glow.inner.clamp(0.0, CLICK_PEAK_GLOW), glow.outer.clamp(0.0, CLICK_PEAK_GLOW));
    let (t, p) = (tile as f32, pad as f32);
    let g = [p, p, p + t, p + t];
    let r = 1.5;
    let urgent = state == GlassTileState::Urgent;
    let thsv = TintHsv::new(tint);
    let (st, dim, jewel) = if urgent {
        let u = sheet_style(GlassTileState::Urgent, thsv);
        (u, u, u)
    } else {
        let dim = sheet_style(GlassTileState::Inactive, thsv);
        let jewel = sheet_style(GlassTileState::Active, thsv);
        let st = if state == GlassTileState::Active { jewel } else { dim };
        (st, dim, jewel)
    };
    let lift = g_out;
    let (cx, cy) = (p + t * 0.5, p + t * 0.5);
    let corner = (t * 0.5) * std::f32::consts::SQRT_2;
    // Front of the expanding bloom, in normalised centre distance; soft leading edge.
    let front = br * 1.15;

    for y in 0..side {
        for x in 0..side {
            let (px, py) = ((x as f32 + 0.5) / scale, (y as f32 + 0.5) / scale);
            let d = sd_rrect(px, py, g, r);
            let inside = cov(d, scale);
            if inside <= 0.0 { continue; } // nothing is painted outside the tile boundary
            let v = ((py - p) / t).clamp(0.0, 1.0);
            let mut o: Rgba = [0.0; 4];

            // Glow level at this pixel: the sparkle front expands from the centre; the glow itself is
            // clipped inside the inner bevel (2 px in), fading to the outer level across the bevel.
            let mut level = g_out;
            if (g_in - g_out).abs() > 0.001 {
                let clip = cov(sd_rrect(px, py, inset(g, 2.0), (r - 1.0).max(0.0)), scale);
                let nd = (px - cx).hypot(py - cy) / corner;
                let lead = if br >= 0.999 { 1.0 } else { 1.0 - smoothstep((nd - (front - 0.30)) / 0.30) };
                level = g_out + (g_in - g_out) * lead * clip;
            }
            if urgent {
                // Urgent stays amber; hover adds only a minor lift.
                let mut f = stops(&st.fill, v);
                if g_out > 0.0 { f = lerp(f, c8([255, 236, 190], (f[3] + 0.3).min(0.97)), g_out * 0.5); }
                over(&mut o, with_a(f, inside));
                if v < 0.5 { over(&mut o, c8(WHITE, st.sheen * (1.0 - v / 0.5) * 0.6 * inside)); }
                if level > g_out {
                    over(&mut o, with_a(st.bloom, (level - g_out) * inside));
                }
            } else {
                // Flat glass fill with the classic Aero top/bottom sheen split, brightened by the glow level
                // from subtle inactive glass toward the bright jewel peak.
                let level_base = level.min(1.0);
                let overdrive = (level - 1.0).max(0.0);
                let f = lerp(stops(&dim.fill, v), stops(&jewel.fill, v), level_base);
                over(&mut o, with_a(f, inside));
                if v < 0.5 {
                    let sheen = dim.sheen + (jewel.sheen - dim.sheen) * level_base;
                    over(&mut o, c8(WHITE, (sheen * (1.0 - v / 0.5) * 0.6 + overdrive * 0.95 * (1.0 - v / 0.5)) * inside));
                }
                if overdrive > 0.0 {
                    over(&mut o, c8(WHITE, (overdrive * 1.15).min(0.45) * inside));
                }
                // Real cut-glass variance (subtle, not skeuomorphic): a soft diagonal reflection
                // band running from the upper-left toward the lower-right, a brighter upper-left
                // specular catch, and a faint bottom bounce of light off the taskbar.
                let u = ((px - p) / t).clamp(0.0, 1.0);
                let diag = u * 0.55 + v * 0.45;
                let band = (1.0 - ((diag - 0.34) / 0.20).abs()).max(0.0);
                let band2 = (1.0 - ((diag - 0.70) / 0.10).abs()).max(0.0);
                over(&mut o, c8(WHITE, (band * band * 0.085 + band2 * 0.035) * (0.7 + 0.3 * level) * inside));
                let ul = (1.0 - (u * 1.25).hypot(v * 1.45)).max(0.0);
                over(&mut o, c8(WHITE, ul * ul * 0.16 * inside));
                if v > 0.78 { over(&mut o, c8(WHITE, ((v - 0.78) / 0.22) * 0.07 * (0.6 + 0.4 * (1.0 - u)) * inside)); }
                // Jewel core: soft white-hot centre that grows with the glow level.
                if level > 0.0 {
                    let clip = cov(sd_rrect(px, py, inset(g, 2.0), (r - 1.0).max(0.0)), scale);
                    let nd = (px - cx).hypot(py - cy) / corner;
                    let core = (1.0 - nd).max(0.0).powf(1.2);
                    over(&mut o, with_a(jewel.bloom, (level * level * core * 0.55).min(1.0) * clip));
                }
            }

            // Crisp 1 px inner bevel highlight just inside the hairline, brighter along the top.
            let di = d + 1.0;
            let bev = band_in(di, scale);
            if bev > 0.0 {
                let u = ((px - p) / t).clamp(0.0, 1.0);
                let topness = (1.0 - v).powf(0.7);
                let mut a = st.bevel_side + (st.bevel_top - st.bevel_side) * topness;
                // Edge variance: the left cut catches more light than the right, the upper-left
                // corner glints, and the bottom edge carries a faint reflected bounce.
                let leftness = (1.0 - u).powf(1.4) * (1.0 - topness);
                a += (1.0 - a) * 0.22 * leftness;
                let corner = (1.0 - (u / 0.28).hypot(v / 0.28)).max(0.0);
                a += (1.0 - a) * 0.35 * corner;
                if v > 0.85 { a += (1.0 - a) * 0.18 * ((v - 0.85) / 0.15) * (0.5 + 0.5 * u); }
                // Gentle luminance ripple along the bevel so the edge is not perfectly uniform.
                let along = if v < 0.12 || v > 0.88 { u } else { v };
                a *= 0.94 + 0.06 * (along * std::f32::consts::TAU * 1.5 + 0.8).sin().abs();
                over(&mut o, c8(WHITE, (a + (1.0 - a) * lift * 0.6).clamp(0.0, 1.0) * bev));
            }
            // Occupied workspace: miniature window silhouette strictly inside the inner bevel.
            if occupied {
                let wb = [p + t * 0.27, p + t * 0.29, p + t * 0.73, p + t * 0.71];
                let dw = sd_rrect(px, py, wb, 0.6);
                let win = cov(dw, scale);
                if win > 0.0 {
                    over(&mut o, c8(WHITE, 0.14 * win));
                    // Title-bar hint: the top strip of the mini window is a touch more shaded.
                    if py < wb[1] + t * 0.11 { over(&mut o, c8(WHITE, 0.12 * win)); }
                    let outline = band_in(dw, scale);
                    if outline > 0.0 { over(&mut o, c8(WHITE, 0.64 * outline)); }
                }
            }
            // 1 px dark hairline outer edge (the sheet's cut edge / separation from the taskbar).
            let hair = band_in(d, scale);
            if hair > 0.0 {
                // Slight variance along the cut edge: a touch lighter where light grazes the lower-right.
                let u = ((px - p) / t).clamp(0.0, 1.0);
                let graze = ((u + v) * 0.5).powf(2.0) * 0.18;
                over(&mut o, with_a(st.hairline, hair * inside.max(hair) * (1.0 - graze)));
            }

            crate::radial_glow::put_px(&mut out, ((y * side + x) * 4) as usize, o[0], o[1], o[2], o[3]);
        }
    }
    (side, side, out)
}

/// Collapsed-mode workspaces icon: four small flat glass panes in a 2x2 arrangement (each with a
/// 1 px dark hairline and crisp inner bevel, the upper-left pane catching the light), plus a small
/// blue activity dot in the lower-right when `activity` is set. Straight-alpha RGBA, `scale` device
/// px per logical px, nothing painted outside the icon box.
/// Collapsed-mode workspaces icon for `count` workspaces: one glass pane per workspace up to four
/// (1 centred, 2 side by side, 3 or 4 in the 2x2 arrangement); above four, the fourth (lower-right)
/// pane is replaced by a `+`. The upper-left pane is the lit one; `activity` adds the blue dot.
pub fn render_workspaces_icon_count_rgba(size: u32, scale: f32, tint: [f32; 3], activity: bool, count: usize) -> (u32, u32, Vec<u8>) {
    render_workspaces_icon_active_rgba(size, scale, tint, activity, count, 0)
}

/// Collapsed-mode workspaces icon whose lit pane follows the active workspace: pane `active`
/// (0-based, in reading order upper-left, upper-right, lower-left, lower-right) is drawn with the
/// lit jewel glass and every other pane is quiet glass. Above four workspaces the lower-right slot
/// is the `+`, which is lit when the active workspace is the fourth or later.
pub fn render_workspaces_icon_active_rgba(size: u32, scale: f32, tint: [f32; 3], activity: bool, count: usize, active: usize) -> (u32, u32, Vec<u8>) {
    let count = count.max(1);
    let active_slot = if count > 4 && active >= 3 { 3 } else { active.min(count.saturating_sub(1)).min(3) };
    let overflow = count > 4;
    let panes = count.min(4);
    let scale = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    let side = ((size as f32) * scale).round().max(1.0) as u32;
    let mut out = vec![0u8; (side * side * 4) as usize];
    let s = size as f32;
    let gap = (s * 0.09).max(1.5);
    let pane = (s * 0.86 - gap) * 0.5;
    let o0 = s * 0.07;
    let thsv = TintHsv::new(tint);
    let jewel = sheet_style(GlassTileState::Active, thsv);
    let dim = sheet_style(GlassTileState::Inactive, thsv);
    // Pane slots in 2x2 order: upper-left, upper-right, lower-left, lower-right.
    let slots: [(f32, f32); 4] = match panes {
        1 => [((s - pane) * 0.5, (s - pane) * 0.5); 4],
        2 => {
            let x0 = (s - 2.0 * pane - gap) * 0.5;
            let y0 = (s - pane) * 0.5;
            [(x0, y0), (x0 + pane + gap, y0), (x0, y0), (x0, y0)]
        }
        _ => [(o0, o0), (o0 + pane + gap, o0), (o0, o0 + pane + gap), (o0 + pane + gap, o0 + pane + gap)],
    };
    for y in 0..side {
        for x in 0..side {
            let (px, py) = ((x as f32 + 0.5) / scale, (y as f32 + 0.5) / scale);
            let mut o: Rgba = [0.0; 4];
            for (k, (_ci, _cj)) in [(0, 0), (1, 0), (0, 1), (1, 1)].into_iter().enumerate() {
                if k >= panes || (overflow && k == 3) { continue; }
                let (x0, y0) = slots[k];
                let b = [x0, y0, x0 + pane, y0 + pane];
                let d = sd_rrect(px, py, b, 1.0);
                let inside = cov(d, scale);
                if inside <= 0.0 { continue; }
                let v = ((py - y0) / pane).clamp(0.0, 1.0);
                let u = ((px - x0) / pane).clamp(0.0, 1.0);
                // Upper-left pane is the lit "current" pane; the others are quiet glass.
                let lit = k == active_slot;
                let f = if lit { stops(&jewel.fill, v) } else { lerp(stops(&dim.fill, v), c8(WHITE, a8(70.0)), 0.35) };
                over(&mut o, with_a(f, inside));
                let ul = (1.0 - (u * 1.3).hypot(v * 1.3)).max(0.0);
                over(&mut o, c8(WHITE, ul * 0.22 * inside));
                let bev = band_in(d + 1.0, scale);
                if bev > 0.0 { over(&mut o, c8(WHITE, (0.45 + 0.4 * (1.0 - v) + 0.1 * (1.0 - u)).min(0.95) * bev)); }
                let hair = band_in(d, scale);
                if hair > 0.0 { over(&mut o, with_a(dim.hairline, hair * 1.1)); }
            }
            if overflow {
                let (x0, y0) = slots[3];
                let (cx, cy) = (x0 + pane * 0.5, y0 + pane * 0.5);
                let arm = pane * 0.42;
                let th = (pane * 0.11).max(0.9);
                let dh = (px - cx).abs() - arm;
                let dv = (py - cy).abs() - th;
                let horiz = dh.max(dv);
                let vert = ((py - cy).abs() - arm).max((px - cx).abs() - th);
                let plus = cov(horiz.min(vert), scale);
                if plus > 0.0 {
                    let sh = cov(horiz.min(vert) - 0.6 / scale.max(0.5), scale);
                    over(&mut o, c8([8, 20, 40], 0.45 * (sh - plus).max(0.0)));
                    over(&mut o, c8(WHITE, 0.92 * plus));
                    if active_slot == 3 {
                        let glow = stops(&jewel.fill, ((py - y0) / pane).clamp(0.0, 1.0));
                        over(&mut o, with_a(glow, 0.55 * plus));
                    }
                }
            }
            if activity {
                let (cx, cy, rr) = (s * 0.80, s * 0.80, s * 0.15);
                let dd = (px - cx).hypot(py - cy) - rr;
                let dot = cov(dd, scale);
                if dot > 0.0 {
                    let shade = ((py - (cy - rr)) / (2.0 * rr)).clamp(0.0, 1.0);
                    let col = lerp(c8([150, 214, 255], 1.0), c8([24, 112, 214], 1.0), shade);
                    over(&mut o, with_a(col, dot));
                    let rim = cov(dd + 0.9, scale) * (1.0 - dot);
                    if rim > 0.0 { over(&mut o, c8([6, 30, 70], 0.55 * rim)); }
                    let glint = (1.0 - ((px - (cx - rr * 0.35)).hypot(py - (cy - rr * 0.4)) / (rr * 0.55))).max(0.0);
                    over(&mut o, c8(WHITE, glint * 0.7 * dot));
                }
            }
            crate::radial_glow::put_px(&mut out, ((y * side + x) * 4) as usize, o[0], o[1], o[2], o[3]);
        }
    }
    (side, side, out)
}

/// Collapsed-mode workspaces icon: four small flat glass panes in a 2x2 arrangement.
pub fn render_workspaces_icon_rgba(size: u32, scale: f32, tint: [f32; 3], activity: bool) -> (u32, u32, Vec<u8>) {
    render_workspaces_icon_count_rgba(size, scale, tint, activity, 4)
}

#[cfg(test)]
mod tests {
    use super::*;
    const SKY: [f32; 3] = [0x74 as f32 / 255.0, 0xB8 as f32 / 255.0, 0xFC as f32 / 255.0];
    fn rest(s: GlassTileState, hv: f32) -> TileGlow { TileGlow::uniform(resting_glow(s, hv)) }
    fn px(buf: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] { let i = ((y * w + x) * 4) as usize; [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]] }
    /// Mean luminance over the tile interior (composited over a dark taskbar).
    fn lum_at(s: GlassTileState, glow: TileGlow, x0: u32, y0: u32, x1: u32, y1: u32) -> f32 {
        let (w, _, b) = render_glass_tile_rgba(28, 0, 2.0, s, glow, SKY);
        let (mut sum, mut n) = (0.0, 0.0);
        for y in y0..y1 { for x in x0..x1 {
            let p = px(&b, w, x, y);
            let a = p[3] as f32 / 255.0;
            sum += a * (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) + (1.0 - a) * 40.0;
            n += 1.0;
        } }
        let _ = w;
        sum / n
    }
    fn lum(s: GlassTileState, glow: TileGlow) -> f32 { lum_at(s, glow, 8, 8, 48, 48) }

    #[test]
    fn tiles_render_at_scaled_size_with_transparent_corners() {
        let (w, h, b) = render_glass_tile_rgba(28, 0, 2.0, GlassTileState::Inactive, rest(GlassTileState::Inactive, 0.0), SKY);
        assert_eq!((w, h, b.len()), (56, 56, 56 * 56 * 4));
        assert_eq!(px(&b, w, 0, 0)[3], 0);
    }
    #[test]
    fn nothing_is_painted_outside_the_tile_even_with_padding_and_peak_sparkle() {
        let (w, _, b) = render_glass_tile_rgba(28, 3, 2.0, GlassTileState::Active, TileGlow::uniform(1.0), SKY);
        for y in 0..w { for x in 0..w {
            if x < 6 || y < 6 || x >= w - 6 || y >= w - 6 { assert_eq!(px(&b, w, x, y)[3], 0, "bleed at {x},{y}"); }
        } }
    }
    #[test]
    fn luminance_hierarchy_inactive_below_minor_hover_below_active_settled_below_peak() {
        let inactive = lum(GlassTileState::Inactive, rest(GlassTileState::Inactive, 0.0));
        let hover = lum(GlassTileState::Inactive, rest(GlassTileState::Inactive, 1.0));
        let active = lum(GlassTileState::Active, rest(GlassTileState::Active, 0.0));
        let active_hover = lum(GlassTileState::Active, rest(GlassTileState::Active, 1.0));
        let peak = lum(GlassTileState::Active, TileGlow::uniform(CLICK_PEAK_GLOW));
        assert!(inactive < hover, "{inactive} {hover}");
        assert!(hover < active, "minor hover {hover} active {active}");
        assert!(active < active_hover && active_hover < peak, "{active} {active_hover} {peak}");
        // Settled active is only a little below the peak.
        assert!(peak - active < (active - inactive) * 0.5, "settle drop {} vs range {}", peak - active, active - inactive);
    }
    #[test]
    fn click_sparkle_starts_from_current_hover_glow_without_dip_peaks_at_150ms_and_settles_slightly_lower() {
        let start = resting_glow(GlassTileState::Inactive, 1.0);
        let g0 = click_sparkle_at(0.0, start);
        assert!((g0.inner - start).abs() < 1e-6 && (g0.outer - start).abs() < 1e-6);
        let mut prev = start;
        for ms in [15.0, 40.0, 75.0, 110.0, 150.0] {
            let g = click_sparkle_at(ms, start);
            assert!(g.inner >= prev - 1e-6 && g.outer >= start - 1e-6, "dip at {ms}: {g:?}");
            prev = g.inner;
        }
        let peak = click_sparkle_at(CLICK_GLOW_IN_MS, start);
        assert!((peak.inner - CLICK_PEAK_GLOW).abs() < 1e-5 && (peak.radius - 1.0).abs() < 1e-5);
        let mid = click_sparkle_at(60.0, start);
        assert!(mid.radius > 0.5 && mid.radius < 1.0 && mid.inner > mid.outer, "{mid:?}");
        let settled = click_sparkle_at(CLICK_GLOW_IN_MS + CLICK_SETTLE_MS, start);
        assert!((settled.inner - ACTIVE_SETTLED_GLOW).abs() < 1e-5 && settled.inner < CLICK_PEAK_GLOW && settled.inner > start);
        assert!(click_sparkle_done(CLICK_GLOW_IN_MS + CLICK_SETTLE_MS) && !click_sparkle_done(200.0));
        // Clicking an already active tile also never dips below its settled glow.
        let a = click_sparkle_at(20.0, ACTIVE_SETTLED_GLOW);
        assert!(a.inner >= ACTIVE_SETTLED_GLOW && a.outer >= ACTIVE_SETTLED_GLOW);
    }
    #[test]
    fn hover_glow_in_and_out_are_symmetric_and_take_the_same_short_time() {
        let (mut p, mut q) = (0.0, 1.0);
        for _ in 0..4 { p = step_hover_glow(p, true, HOVER_GLOW_MS / 8.0); q = step_hover_glow(q, false, HOVER_GLOW_MS / 8.0); }
        assert!((p - 0.5).abs() < 1e-5 && (q - 0.5).abs() < 1e-5 && ((1.0 - p) - q).abs() < 1e-5, "{p} {q}");
        for _ in 0..4 { p = step_hover_glow(p, true, HOVER_GLOW_MS / 8.0); q = step_hover_glow(q, false, HOVER_GLOW_MS / 8.0); }
        assert_eq!((p, q), (1.0, 0.0));
        // Reversing mid-way continues smoothly from the current level instead of snapping.
        let mut r = step_hover_glow(0.0, true, HOVER_GLOW_MS * 0.5);
        r = step_hover_glow(r, false, HOVER_GLOW_MS * 0.25);
        assert!((r - 0.25).abs() < 1e-5, "{r}");
    }
    #[test]
    fn click_sparkle_starts_at_the_centre_and_grows_outward_inside_the_bevel() {
        let start = resting_glow(GlassTileState::Inactive, 1.0);
        let base = render_glass_tile_rgba(28, 0, 2.0, GlassTileState::Inactive, TileGlow::uniform(start), SKY).2;
        let early = render_glass_tile_rgba(28, 0, 2.0, GlassTileState::Inactive, click_sparkle_at(45.0, start), SKY).2;
        let w = 56;
        let diff = |b: &[u8], x: u32, y: u32| { let (p, q) = (px(b, w, x, y), px(&base, w, x, y)); (0..4).map(|k| (p[k] as i32 - q[k] as i32).max(0)).sum::<i32>() };
        assert!(diff(&early, 28, 28) > diff(&early, 28, 8) + 20, "centre {} edge {}", diff(&early, 28, 28), diff(&early, 28, 8));
        // The sparkle never reaches the outer hairline or inner bevel ring.
        for k in 0..w { for (x, y) in [(k, 0), (k, 1), (k, 2), (k, 3), (k, w - 1), (k, w - 2), (0, k), (1, k), (2, k), (3, k), (w - 1, k), (w - 2, k)] {
            assert_eq!(px(&early, w, x, y), px(&base, w, x, y), "border changed at {x},{y}");
        } }
        let peak = render_glass_tile_rgba(28, 0, 2.0, GlassTileState::Inactive, click_sparkle_at(CLICK_GLOW_IN_MS, start), SKY).2;
        assert!(diff(&peak, 28, 8) > 10);

    }
    #[test]
    fn edges_are_a_thin_dark_hairline_with_a_light_inner_bevel() {
        let (w, _, b) = render_glass_tile_rgba(28, 0, 2.0, GlassTileState::Active, rest(GlassTileState::Active, 0.0), SKY);
        let l = |x, y| { let p = px(&b, w, x, y); (p[0] as f32 + p[1] as f32 + p[2] as f32) / 3.0 * p[3] as f32 / 255.0 };
        let (hair, bevel, fill) = (l(w / 2, 0), l(w / 2, 3), l(w / 2, 8));
        assert!(bevel > hair + 40.0 && bevel > fill, "hair {hair} bevel {bevel} fill {fill}");
    }
    #[test]
    fn urgent_tile_is_warm_amber() {
        let (w, _, b) = render_glass_tile_rgba(28, 0, 2.0, GlassTileState::Urgent, rest(GlassTileState::Urgent, 0.0), SKY);
        let p = px(&b, w, w / 2, w / 2 + 6);
        assert!(p[0] > p[2] + 40 && p[3] > 120, "{p:?}");
    }
    #[test]
    fn active_tile_hue_follows_the_glass_tint() {
        let hue = |tint| {
            let (w, _, b) = render_glass_tile_rgba(28, 0, 2.0, GlassTileState::Active, rest(GlassTileState::Active, 0.0), tint);
            let p = px(&b, w, w / 2, w / 2 + 8);
            rgb_to_hsv([p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0]).0
        };
        let green = hue([0.25, 0.80, 0.35]);
        let sky = hue(SKY);
        assert!((sky - 205.0).abs() < 25.0, "sky hue {sky}");
        assert!((green - 130.0).abs() < 35.0, "green hue {green}");
    }
    #[test]
    fn specular_variance_makes_upper_left_catch_brighter_than_lower_right() {
        let (w, _, b) = render_glass_tile_rgba(28, 0, 2.0, GlassTileState::Inactive, rest(GlassTileState::Inactive, 0.0), SKY);
        let l = |x: u32, y: u32| { let p = px(&b, w, x, y); (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) * p[3] as f32 / 255.0 };
        let (ul, lr) = (l(12, 12), l(44, 44));
        assert!(ul > lr + 6.0, "upper-left {ul} lower-right {lr}");
        // Bevel edges are not perfectly uniform: left bevel differs from right bevel.
        let (lb, rb) = (l(3, 28), l(w - 4, 28));
        assert!((lb - rb).abs() > 1.5, "left bevel {lb} right bevel {rb}");
    }
    #[test]
    fn occupied_tile_draws_mini_window_outline_inside_the_bevel_only() {
        let g = rest(GlassTileState::Inactive, 0.0);
        let (w, _, empty) = render_glass_tile_rgba_ex(28, 0, 2.0, GlassTileState::Inactive, g, SKY, false);
        let (_, _, occ) = render_glass_tile_rgba_ex(28, 0, 2.0, GlassTileState::Inactive, g, SKY, true);
        let diff = |x: u32, y: u32| (0..4).map(|k| (px(&occ, w, x, y)[k] as i32 - px(&empty, w, x, y)[k] as i32).abs()).sum::<i32>();
        // Outline of the mini window (left edge near 0.27 * 56 = 15) differs, centre interior is lightly shaded.
        assert!((14..18).any(|x| diff(x, 28) > 20), "outline missing");
        assert!(diff(28, 28) > 4, "interior not shaded");
        // Nothing changes on the outer hairline / bevel ring or outside the mini window.
        for k in 0..w { for (x, y) in [(k, 0), (k, 1), (k, 2), (k, 3), (k, w - 1), (0, k), (w - 1, k)] { assert_eq!(diff(x, y), 0, "border changed at {x},{y}"); } }
        assert_eq!(diff(8, 8), 0);
        assert_eq!(render_glass_tile_rgba(28, 0, 2.0, GlassTileState::Inactive, g, SKY).2, empty);
    }
    #[test]
    fn collapsed_icon_has_four_panes_and_optional_blue_activity_dot() {
        let (w, h, a) = render_workspaces_icon_rgba(24, 2.0, SKY, false);
        let (_, _, b) = render_workspaces_icon_rgba(24, 2.0, SKY, true);
        assert_eq!((w, h), (48, 48));
        assert!(px(&a, w, 12, 12)[3] > 40 && px(&a, w, 36, 36)[3] > 40 && px(&a, w, 24, 24)[3] < 20, "panes / gap");
        let p = px(&b, w, 38, 38);
        assert!(p[2] > p[0] + 40 && p[3] > 150, "dot {p:?}");
        let q = px(&a, w, 38, 38);
        assert!(!(q[2] as i32 > q[0] as i32 + 40 && q[3] > 150), "dot without activity {q:?}");
    }
    #[test]
    fn collapsed_icon_follows_workspace_count_and_shows_plus_above_four() {
        let one = render_workspaces_icon_count_rgba(24, 2.0, SKY, false, 1).2;
        let two = render_workspaces_icon_count_rgba(24, 2.0, SKY, false, 2).2;
        let three = render_workspaces_icon_count_rgba(24, 2.0, SKY, false, 3).2;
        let four = render_workspaces_icon_count_rgba(24, 2.0, SKY, false, 4).2;
        let five = render_workspaces_icon_count_rgba(24, 2.0, SKY, false, 5).2;
        assert_eq!(four, render_workspaces_icon_rgba(24, 2.0, SKY, false).2);
        // One pane is centred; two panes sit side by side on the middle row.
        assert!(px(&one, 48, 24, 24)[3] > 40 && px(&one, 48, 12, 12)[3] < 20);
        assert!(px(&two, 48, 14, 24)[3] > 40 && px(&two, 48, 34, 24)[3] > 40 && px(&two, 48, 12, 8)[3] < 20);
        // Three panes leave the lower-right slot empty; four fill it.
        assert!(px(&three, 48, 36, 36)[3] < 20 && px(&four, 48, 36, 36)[3] > 40);
        // Above four the lower-right slot holds a white plus instead of a pane.
        assert_ne!(five, four);
        assert!(px(&five, 48, 12, 12)[3] > 40 && px(&five, 48, 36, 12)[3] > 40 && px(&five, 48, 12, 36)[3] > 40);
    }

    #[test]
    fn collapsed_icon_lights_the_pane_of_the_active_workspace() {
        // Centres of the four 2x2 slots at 24 logical px, 2x (48 px bitmap).
        let centres = [(12, 12), (36, 12), (12, 36), (36, 36)];
        let lum = |p: [u8; 4]| p[2] as i32 - p[0] as i32;
        for active in 0..4 {
            let img = render_workspaces_icon_active_rgba(24, 2.0, SKY, false, 4, active).2;
            let lums: Vec<i32> = centres.iter().map(|&(x, y)| lum(px(&img, 48, x, y))).collect();
            let brightest = lums.iter().enumerate().max_by_key(|(_, l)| **l).unwrap().0;
            assert_eq!(brightest, active, "active {active}: pane luminances {lums:?}");
            for (k, l) in lums.iter().enumerate() {
                if k != active { assert!(lums[active] > l + 30, "active {active} pane {k}: {lums:?}"); }
            }
        }
        // Workspace 2 of 3 (lower-left) and workspace 2 of 2 (right pane).
        let three = render_workspaces_icon_active_rgba(24, 2.0, SKY, false, 3, 2).2;
        assert!(lum(px(&three, 48, 12, 36)) > lum(px(&three, 48, 12, 12)) + 30);
        let two = render_workspaces_icon_active_rgba(24, 2.0, SKY, false, 2, 1).2;
        assert!(lum(px(&two, 48, 34, 24)) > lum(px(&two, 48, 14, 24)) + 30, "two panes, second active");
        // Default renderer keeps the upper-left pane lit.
        assert_eq!(render_workspaces_icon_count_rgba(24, 2.0, SKY, false, 4).2, render_workspaces_icon_active_rgba(24, 2.0, SKY, false, 4, 0).2);
    }

    #[test]
    fn active_reclick_rises_from_idle_peak_to_115_and_settles_without_dip() {
        assert!((CLICK_PEAK_GLOW - 1.15).abs() < 1e-6);
        let idle = ACTIVE_SETTLED_GLOW;
        let g0 = click_sparkle_at(0.0, idle);
        assert_eq!(g0, TileGlow::uniform(idle));
        let mut prev = idle;
        for step in 1..=15 {
            let ms = step as f32 * (CLICK_GLOW_IN_MS / 15.0);
            let g = click_sparkle_at(ms, idle);
            assert!((g.inner - g.outer).abs() < 1e-6, "active re-click must be uniform (no radial wipe flicker)");
            assert!(g.inner >= prev - 1e-6, "must rise monotonically during glow-in");
            prev = g.inner;
        }
        let peak = click_sparkle_at(CLICK_GLOW_IN_MS, idle);
        assert!((peak.inner - CLICK_PEAK_GLOW).abs() < 1e-5);
        for step in 1..=15 {
            let ms = CLICK_GLOW_IN_MS + step as f32 * (CLICK_SETTLE_MS / 15.0);
            let g = click_sparkle_at(ms, idle);
            assert!(g.inner >= idle - 1e-5, "must never dip below idle active peak");
            assert!(g.inner <= CLICK_PEAK_GLOW + 1e-5);
        }
        let settled = click_sparkle_at(CLICK_GLOW_IN_MS + CLICK_SETTLE_MS, idle);
        assert!((settled.inner - idle).abs() < 1e-5);
        // Rendered pixel brightness at CLICK_PEAK_GLOW must exceed ACTIVE_SETTLED_GLOW.
        let idle_px = render_glass_tile_rgba(28, 0, 2.0, GlassTileState::Active, TileGlow::uniform(idle), SKY).2;
        let peak_px = render_glass_tile_rgba(28, 0, 2.0, GlassTileState::Active, peak, SKY).2;
        let mean_luma = |px: &[u8]| -> f64 {
            px.as_chunks::<4>().0.iter().map(|c| 0.2126 * c[0] as f64 + 0.7152 * c[1] as f64 + 0.0722 * c[2] as f64).sum::<f64>() / (px.len() / 4) as f64
        };
        assert!(mean_luma(&peak_px) > mean_luma(&idle_px) + 5.0, "press peak must render visibly brighter than idle active");
    }
}
