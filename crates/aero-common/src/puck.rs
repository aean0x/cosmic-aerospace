// SPDX-License-Identifier: GPL-3.0-only
//! Shared notification puck: a white disk with a soft radial halo.
//! Used by AeroClock (tray unread indicator) and AeroWorkspaces (collapsed icon activity badge)
//! so both applets draw the exact same styling, scaled to their own icon size.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use cosmic::iced::alignment::{Horizontal, Vertical};
use cosmic::iced::widget::image;
use cosmic::iced::{Length, Padding};
use cosmic::widget::container;
use cosmic::Element;

/// Core diameters for [small, large] icons on the 30 px and 40 px Superbar.
pub const PUCK_CORE_PX: [f32; 2] = [4.0, 4.8];
/// The halo reaches `PUCK_GLOW_PX` beyond each edge of the core at the reference icon size.
pub const PUCK_GLOW_PX: f32 = 2.8;
/// Standard 40 px Superbar icon size where [`PuckMetrics::scaled_to_icon`] matches the large puck.
pub const PUCK_REFERENCE_ICON_PX: f32 = 24.0;
/// Supersample factor baked into cached puck bitmaps; iced downsamples linearly.
pub const PUCK_SUPERSAMPLE: f32 = 4.0;

/// Logical puck geometry: white core diameter and halo span beyond each core edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PuckMetrics {
    pub core_px: f32,
    pub glow_px: f32,
}

impl PuckMetrics {
    /// Clock tray puck for small (30 px bar) or standard (40 px bar) icons.
    pub fn for_small_icons(small_icons: bool) -> Self {
        Self { core_px: PUCK_CORE_PX[usize::from(!small_icons)], glow_px: PUCK_GLOW_PX }
    }

    /// Same styling scaled proportionally to an applet's own icon edge.
    pub fn scaled_to_icon(icon_px: f32) -> Self {
        let icon_px = if icon_px.is_finite() && icon_px > 0.0 { icon_px } else { PUCK_REFERENCE_ICON_PX };
        let scale = icon_px / PUCK_REFERENCE_ICON_PX;
        Self { core_px: scale * PUCK_CORE_PX[1], glow_px: scale * PUCK_GLOW_PX }
    }

    /// Total logical side of the square bitmap: core diameter plus the halo on both sides.
    pub fn side_px(&self) -> f32 { self.core_px + self.glow_px * 2.0 }
}

/// Bake the white puck and its soft glow directly into one straight-alpha RGBA bitmap.
pub fn render_notification_puck_rgba(metrics: PuckMetrics, scale: f32) -> Vec<u8> {
    let side = ((metrics.side_px() * scale).round() as u32).max(1);
    let mut out = vec![0u8; (side * side * 4) as usize];
    let (cx, cy) = (side as f32 * 0.5, side as f32 * 0.5);
    let (core_r, glow_span) = (metrics.core_px * 0.5 * scale, (metrics.glow_px * scale).max(0.001));
    let glow_end = core_r + glow_span;
    for y in 0..side {
        for x in 0..side {
            let dist = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy);
            if dist >= glow_end + 0.5 { continue; }
            let core_a = (core_r - dist + 0.5).clamp(0.0, 1.0);
            let glow_t = if dist <= core_r { 1.0 } else { (1.0 - (dist - core_r) / glow_span).clamp(0.0, 1.0) };
            let a = 1.0 - (1.0 - core_a) * (1.0 - 0.32 * glow_t * glow_t);
            if a > 0.002 {
                let i = ((y * side + x) * 4) as usize;
                out[i..i + 4].copy_from_slice(&[255, 255, 255, (a * 255.0).round() as u8]);
            }
        }
    }
    out
}

/// Cached puck bitmap. When `visible` is false, returns a transparent bitmap of the same
/// dimensions so the widget layer keeps identical bounds and tree shape across visibility changes.
pub fn puck_handle(metrics: PuckMetrics, visible: bool) -> image::Handle {
    type PuckCache = Mutex<HashMap<(u32, u32, bool), image::Handle>>;
    static CACHE: LazyLock<PuckCache> = LazyLock::new(|| Mutex::new(HashMap::new()));
    let key = (metrics.core_px.to_bits(), metrics.glow_px.to_bits(), visible);
    let side = ((metrics.side_px() * PUCK_SUPERSAMPLE).round() as u32).max(1);
    crate::ui::cached_rgba(&CACHE, key, 32, side, side, || {
        if visible { render_notification_puck_rgba(metrics, PUCK_SUPERSAMPLE) } else { vec![0u8; (side * side * 4) as usize] }
    })
}

/// Shared puck image widget. The widget type, bounds and filter method stay identical for
/// visible and hidden states so the caller's widget tree shape never changes.
pub fn notification_puck<'a, M: 'a>(metrics: PuckMetrics, visible: bool) -> Element<'a, M> {
    let side = metrics.side_px();
    image(puck_handle(metrics, visible))
        .width(Length::Fixed(side)).height(Length::Fixed(side))
        .filter_method(image::FilterMethod::Linear).into()
}

/// Overlay the puck at the bottom-right of a `box_px` square icon box, centered at 80% of the box
/// like the workspace badge, clamped so the halo stays inside the box.
pub fn badge_in_box<'a, M: 'a>(box_px: f32, metrics: PuckMetrics, visible: bool) -> Element<'a, M> {
    let side = metrics.side_px();
    let inset = (box_px * 0.80 - side * 0.5).clamp(0.0, (box_px - side).max(0.0));
    let pad = (box_px - inset - side).max(0.0);
    container(notification_puck(metrics, visible))
        .width(Length::Fixed(box_px)).height(Length::Fixed(box_px))
        .align_x(Horizontal::Right)
        .align_y(Vertical::Bottom)
        .padding(Padding::new(0.0).right(pad).bottom(pad)).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_and_workspaces_pucks_share_styling() {
        let clock = PuckMetrics::for_small_icons(false);
        let workspaces = PuckMetrics::scaled_to_icon(PUCK_REFERENCE_ICON_PX);
        assert_eq!(clock, workspaces);
        assert_eq!(render_notification_puck_rgba(clock, PUCK_SUPERSAMPLE), render_notification_puck_rgba(workspaces, PUCK_SUPERSAMPLE));
        // Scaled to a smaller icon keeps the exact core/glow ratio.
        let small = PuckMetrics::scaled_to_icon(18.0);
        assert!((small.core_px / small.glow_px - clock.core_px / clock.glow_px).abs() < 1e-5);
        // Visible and hidden handles have identical dimensions; the hidden bitmap is fully transparent.
        let vis = puck_handle(clock, true);
        let hid = puck_handle(clock, false);
        assert_eq!(vis.id(), puck_handle(clock, true).id());
        assert_ne!(vis.id(), hid.id());
        let side = (clock.side_px() * PUCK_SUPERSAMPLE).round() as u32;
        let visible_bytes = render_notification_puck_rgba(clock, PUCK_SUPERSAMPLE);
        assert_eq!(visible_bytes.len(), (side * side * 4) as usize);
        assert!(visible_bytes.iter().any(|b| *b != 0));
    }

    #[test]
    fn puck_bitmap_is_white_with_subtle_glow() {
        let metrics = PuckMetrics::for_small_icons(false);
        let buf = render_notification_puck_rgba(metrics, PUCK_SUPERSAMPLE);
        let side = (metrics.side_px() * PUCK_SUPERSAMPLE).round() as usize;
        assert_eq!(buf.len(), side * side * 4);
        let center = ((side / 2) * side + side / 2) * 4;
        assert_eq!(&buf[center..center + 4], &[255, 255, 255, 255]);
        let glow_x = (side as f32 * 0.5 + (metrics.core_px * 0.5 + metrics.glow_px * 0.5) * PUCK_SUPERSAMPLE) as usize;
        let glow_a = buf[((side / 2) * side + glow_x) * 4 + 3];
        assert!(glow_a > 5 && glow_a < 80, "glow alpha {glow_a}");
        assert_eq!(buf[((side - 1) * side + side - 1) * 4 + 3], 0);
        // No blue dominance: the shared puck is neutral white in every painted pixel.
        for px in buf.chunks_exact(4) {
            if px[3] > 0 { assert!(px[0] == 255 && px[1] == 255 && px[2] == 255); }
        }
    }

    #[test]
    fn scaled_puck_keeps_proportional_geometry() {
        for icon_px in [16.0, 18.0, 20.0, 24.0] {
            let m = PuckMetrics::scaled_to_icon(icon_px);
            let refm = PuckMetrics::for_small_icons(false);
            assert!((m.core_px / icon_px - refm.core_px / PUCK_REFERENCE_ICON_PX).abs() < 1e-5);
            assert!((m.glow_px / icon_px - refm.glow_px / PUCK_REFERENCE_ICON_PX).abs() < 1e-5);
        }
    }
}
