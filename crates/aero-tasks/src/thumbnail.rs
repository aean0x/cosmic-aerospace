// SPDX-License-Identifier: GPL-3.0-only

/// Default thumbnail dimensions (logical px) for taskbar live window previews.
pub const DEFAULT_PREVIEW_THUMB_W: f32 = 200.0;
pub const DEFAULT_PREVIEW_THUMB_H: f32 = 126.0;
/// Minimum thumbnail width (logical px) when shrinking side-by-side previews for large groups.
pub const MIN_PREVIEW_THUMB_W: f32 = 104.0;
/// Maximum number of side-by-side window previews shown in one grouped glass container.
pub const MAX_PREVIEW_WINDOWS: usize = 12;
/// Horizontal margin kept inside the output width so wide grouped previews never clip off-screen.
pub const PREVIEW_SCREEN_MARGIN_PX: f32 = 32.0;

/// Card header & frame geometry constants (logical px).
pub const PREVIEW_HEADER_H: f32 = 20.0;
pub const PREVIEW_HEADER_SPACING: f32 = 5.0;
pub const PREVIEW_CARD_PAD_H: f32 = 5.0;
pub const PREVIEW_CARD_PAD_V: f32 = 5.0;
pub const PREVIEW_THUMB_FRAME_BORDER: f32 = 1.0;
pub const PREVIEW_OUTER_BEVEL_PX: f32 = 1.0;

/// Measured Windows 7 Aero taskbar preview proportions relative to thumbnail width:
/// - Outer horizontal padding (outer border to preview card): `~0.080 * thumb_w`
/// - Outer vertical padding (outer border to preview card): `~0.082 * thumb_w`
/// - Inter-preview horizontal gap between adjacent cards: `~0.075 * thumb_w`
pub const PREVIEW_OUTER_PAD_H_RATIO: f32 = 0.080;
pub const PREVIEW_OUTER_PAD_V_RATIO: f32 = 0.082;
pub const PREVIEW_CARD_GAP_RATIO: f32 = 0.075;

/// Inset close button geometry inside the thumbnail frame (~28% smaller than the prior 18x18 / 9px glyph).
pub const PREVIEW_CLOSE_BTN_SIZE: f32 = 13.0;
pub const PREVIEW_CLOSE_ICON_SIZE: u16 = 7;
pub const PREVIEW_CLOSE_INSET_PX: f32 = 3.0;

/// Computed pixel-exact layout for a shared Aero glass taskbar preview container.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewLayout {
    pub visible_count: usize,
    pub thumb_w: f32,
    pub thumb_h: f32,
    pub card_w: f32,
    pub card_h: f32,
    /// Total distance from outer dark border edge to card edge (horizontal).
    pub outer_pad_h: f32,
    /// Total distance from outer dark border edge to card edge (vertical).
    pub outer_pad_v: f32,
    /// Padding applied inside the inner specular glass container (after the 1px outer bevel).
    pub inner_pad_h: f32,
    pub inner_pad_v: f32,
    /// Horizontal spacing between adjacent window preview cards.
    pub card_gap: f32,
    pub popup_w: f32,
    pub popup_h: f32,
}

/// Visual border/shading state of an individual window preview card inside the shared glass container.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewCardVisual {
    Normal,
    /// Currently active/focused window: thin blue-tinted shaded border.
    Active,
    /// Non-active window under cursor: thin grey-tinted shaded border.
    Hovered,
    /// Active window under cursor: elevated blue-tinted shaded border with crisp hover feedback.
    ActiveHovered,
}

pub fn preview_card_visual(is_active: bool, is_hovered: bool) -> PreviewCardVisual {
    match (is_active, is_hovered) {
        (true, true) => PreviewCardVisual::ActiveHovered,
        (true, false) => PreviewCardVisual::Active,
        (false, true) => PreviewCardVisual::Hovered,
        (false, false) => PreviewCardVisual::Normal,
    }
}

fn preview_layout_for_thumb_w(visible_count: usize, thumb_w: f32) -> PreviewLayout {
    let thumb_w = thumb_w.round().max(MIN_PREVIEW_THUMB_W);
    let aspect = DEFAULT_PREVIEW_THUMB_H / DEFAULT_PREVIEW_THUMB_W;
    let thumb_h = (thumb_w * aspect).round().max(64.0);
    let outer_pad_h = (thumb_w * PREVIEW_OUTER_PAD_H_RATIO).round().max(6.0);
    let outer_pad_v = (thumb_w * PREVIEW_OUTER_PAD_V_RATIO).round().max(6.0);
    let inner_pad_h = (outer_pad_h - PREVIEW_OUTER_BEVEL_PX).max(1.0);
    let inner_pad_v = (outer_pad_v - PREVIEW_OUTER_BEVEL_PX).max(1.0);
    let card_gap = (thumb_w * PREVIEW_CARD_GAP_RATIO).round().max(6.0);
    let card_w = thumb_w + 2.0 * PREVIEW_THUMB_FRAME_BORDER + 2.0 * PREVIEW_CARD_PAD_H;
    let card_h = PREVIEW_HEADER_H
        + PREVIEW_HEADER_SPACING
        + (thumb_h + 2.0 * PREVIEW_THUMB_FRAME_BORDER)
        + 2.0 * PREVIEW_CARD_PAD_V;
    let popup_w = 2.0 * outer_pad_h
        + (visible_count as f32) * card_w
        + (visible_count.saturating_sub(1) as f32) * card_gap;
    let popup_h = 2.0 * outer_pad_v + card_h;

    PreviewLayout {
        visible_count,
        thumb_w,
        thumb_h,
        card_w,
        card_h,
        outer_pad_h,
        outer_pad_v,
        inner_pad_h,
        inner_pad_v,
        card_gap,
        popup_w,
        popup_h,
    }
}

/// Computes proportional Win7 Aero taskbar preview container dimensions for `window_count` windows.
///
/// Keeps default thumbnail dimensions (`200x126`) whenever all cards fit within
/// `output_width - PREVIEW_SCREEN_MARGIN_PX`, otherwise shrinks thumbnails proportionally (with
/// proportional outer padding and inter-card gap) down to `MIN_PREVIEW_THUMB_W`, and finally caps
/// `visible_count` so the popup never overflows off-screen.
pub fn compute_preview_layout(window_count: usize, output_width: Option<u32>) -> PreviewLayout {
    let mut count = window_count.clamp(1, MAX_PREVIEW_WINDOWS);
    let max_popup_w = (output_width.unwrap_or(1920).max(480) as f32 - PREVIEW_SCREEN_MARGIN_PX)
        .max(260.0);

    let default_layout = preview_layout_for_thumb_w(count, DEFAULT_PREVIEW_THUMB_W);
    if default_layout.popup_w <= max_popup_w {
        return default_layout;
    }

    // Cap count if even MIN_PREVIEW_THUMB_W cards cannot fit inside max_popup_w.
    while count > 1 && preview_layout_for_thumb_w(count, MIN_PREVIEW_THUMB_W).popup_w > max_popup_w
    {
        count -= 1;
    }

    let per_card_fixed = 2.0 * PREVIEW_THUMB_FRAME_BORDER + 2.0 * PREVIEW_CARD_PAD_H;
    let fixed_w = (count as f32) * per_card_fixed;
    let coeff = (count as f32)
        + 2.0 * PREVIEW_OUTER_PAD_H_RATIO
        + (count.saturating_sub(1) as f32) * PREVIEW_CARD_GAP_RATIO;
    let mut thumb_w = ((max_popup_w - fixed_w) / coeff)
        .floor()
        .clamp(MIN_PREVIEW_THUMB_W, DEFAULT_PREVIEW_THUMB_W);

    let mut layout = preview_layout_for_thumb_w(count, thumb_w);
    while layout.popup_w > max_popup_w && thumb_w > MIN_PREVIEW_THUMB_W {
        thumb_w -= 1.0;
        layout = preview_layout_for_thumb_w(count, thumb_w);
    }
    layout
}

/// Fast box downscaler for SHM `Abgr8888` frames (`[R, G, B, A]` on little-endian) to fit
/// within `max_w x max_h` while preserving aspect ratio.
pub fn downscale_rgba_fit(
    src: &[u8],
    src_w: u32,
    src_h: u32,
    max_w: u32,
    max_h: u32,
) -> Option<(u32, u32, Vec<u8>)> {
    if src_w == 0 || src_h == 0 || src.len() < (src_w as usize * src_h as usize * 4) {
        return None;
    }
    let scale = (max_w as f32 / src_w as f32)
        .min(max_h as f32 / src_h as f32)
        .min(1.0);
    let dst_w = ((src_w as f32 * scale).round() as u32).max(1);
    let dst_h = ((src_h as f32 * scale).round() as u32).max(1);
    let mut dst = vec![0u8; (dst_w * dst_h * 4) as usize];

    for dy in 0..dst_h {
        let sy = ((dy as u64 * src_h as u64) / dst_h as u64).min(src_h as u64 - 1) as usize;
        for dx in 0..dst_w {
            let sx = ((dx as u64 * src_w as u64) / dst_w as u64).min(src_w as u64 - 1) as usize;
            let s_idx = (sy * src_w as usize + sx) * 4;
            let d_idx = (dy as usize * dst_w as usize + dx as usize) * 4;
            dst[d_idx..d_idx + 4].copy_from_slice(&src[s_idx..s_idx + 4]);
            dst[d_idx + 3] = 255;
        }
    }
    Some((dst_w, dst_h, dst))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downscale_preserves_aspect_ratio_and_bounds() {
        let src = vec![128u8; 400 * 200 * 4];
        let (w, h, out) = downscale_rgba_fit(&src, 400, 200, 200, 120).unwrap();
        assert_eq!((w, h), (200, 100));
        assert_eq!(out.len(), 200 * 100 * 4);
    }

    #[test]
    fn preview_layout_proportions_match_win7_ratios_for_1_2_3_windows() {
        for n in 1..=3 {
            let layout = compute_preview_layout(n, Some(1920));
            assert_eq!(layout.visible_count, n);
            assert_eq!(layout.thumb_w, DEFAULT_PREVIEW_THUMB_W);
            assert_eq!(layout.thumb_h, DEFAULT_PREVIEW_THUMB_H);
            assert!((layout.outer_pad_h / layout.thumb_w - PREVIEW_OUTER_PAD_H_RATIO).abs() < 0.005);
            assert!((layout.outer_pad_v / layout.thumb_w - PREVIEW_OUTER_PAD_V_RATIO).abs() < 0.005);
            assert!((layout.card_gap / layout.thumb_w - PREVIEW_CARD_GAP_RATIO).abs() < 0.005);
            let expected_w = 2.0 * layout.outer_pad_h
                + (n as f32) * layout.card_w
                + (n.saturating_sub(1) as f32) * layout.card_gap;
            let expected_h = 2.0 * layout.outer_pad_v + layout.card_h;
            assert_eq!(layout.popup_w, expected_w);
            assert_eq!(layout.popup_h, expected_h);
            assert_eq!(layout.inner_pad_h + PREVIEW_OUTER_BEVEL_PX, layout.outer_pad_h);
            assert_eq!(layout.inner_pad_v + PREVIEW_OUTER_BEVEL_PX, layout.outer_pad_v);
        }
    }

    #[test]
    fn preview_layout_shrinks_proportionally_for_many_windows_without_overflow() {
        let max_1920 = 1920.0 - PREVIEW_SCREEN_MARGIN_PX;
        let layout_9 = compute_preview_layout(9, Some(1920));
        assert_eq!(layout_9.visible_count, 9);
        assert!(layout_9.popup_w <= max_1920);
        assert!(layout_9.thumb_w < DEFAULT_PREVIEW_THUMB_W);
        assert!(layout_9.thumb_w >= MIN_PREVIEW_THUMB_W);
        let expected_aspect = DEFAULT_PREVIEW_THUMB_H / DEFAULT_PREVIEW_THUMB_W;
        assert!(((layout_9.thumb_h / layout_9.thumb_w) - expected_aspect).abs() < 0.02);
        assert!((layout_9.outer_pad_h / layout_9.thumb_w - PREVIEW_OUTER_PAD_H_RATIO).abs() < 0.01);
        assert!((layout_9.card_gap / layout_9.thumb_w - PREVIEW_CARD_GAP_RATIO).abs() < 0.01);

        let layout_12 = compute_preview_layout(12, Some(1920));
        assert_eq!(layout_12.visible_count, 12);
        assert!(layout_12.popup_w <= max_1920);
        assert!(layout_12.thumb_w < layout_9.thumb_w);
        assert!(layout_12.thumb_w >= MIN_PREVIEW_THUMB_W);

        // Narrow screen with many windows must cap visible_count and never overflow.
        let max_1024 = 1024.0 - PREVIEW_SCREEN_MARGIN_PX;
        let narrow = compute_preview_layout(12, Some(1024));
        assert!(narrow.visible_count >= 1 && narrow.visible_count < 12);
        assert!(narrow.popup_w <= max_1024);
        assert!(narrow.thumb_w >= MIN_PREVIEW_THUMB_W);
    }

    #[test]
    fn preview_close_button_is_downsized_about_30_percent_and_inset() {
        let ratio = PREVIEW_CLOSE_BTN_SIZE / 18.0;
        assert!((0.65..=0.75).contains(&ratio));
        assert!((3.0..=4.0).contains(&PREVIEW_CLOSE_INSET_PX));
        assert!(PREVIEW_CLOSE_ICON_SIZE < 9);
    }

    #[test]
    fn preview_card_visual_distinguishes_active_hovered_and_both() {
        assert_eq!(preview_card_visual(false, false), PreviewCardVisual::Normal);
        assert_eq!(preview_card_visual(true, false), PreviewCardVisual::Active);
        assert_eq!(preview_card_visual(false, true), PreviewCardVisual::Hovered);
        assert_eq!(preview_card_visual(true, true), PreviewCardVisual::ActiveHovered);
    }
}
