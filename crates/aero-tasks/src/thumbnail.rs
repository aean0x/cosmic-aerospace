// SPDX-License-Identifier: GPL-3.0-only
pub const DEFAULT_PREVIEW_THUMB_W: f32 = 200.0;
pub const DEFAULT_PREVIEW_THUMB_H: f32 = 126.0;
pub const MIN_PREVIEW_THUMB_W: f32 = 104.0;
pub const MAX_PREVIEW_WINDOWS: usize = 12;
pub const PREVIEW_SCREEN_MARGIN_PX: f32 = 32.0;
pub const PREVIEW_HEADER_H: f32 = 20.0;
pub const PREVIEW_HEADER_SPACING: f32 = 5.0;
pub const PREVIEW_CARD_PAD_H: f32 = 5.0;
pub const PREVIEW_CARD_PAD_V: f32 = 5.0;
pub const PREVIEW_THUMB_FRAME_BORDER: f32 = 1.0;
pub const PREVIEW_OUTER_BEVEL_PX: f32 = 1.0;
pub const PREVIEW_OUTER_PAD_H_RATIO: f32 = 0.080;
pub const PREVIEW_OUTER_PAD_V_RATIO: f32 = 0.082;
pub const PREVIEW_CARD_GAP_RATIO: f32 = 0.075;
pub const PREVIEW_CLOSE_BTN_SIZE: f32 = 13.0;
pub const PREVIEW_CLOSE_ICON_SIZE: u16 = 7;
pub const PREVIEW_CLOSE_INSET_PX: f32 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewLayout {
    pub visible_count: usize, pub thumb_w: f32, pub thumb_h: f32, pub card_w: f32, pub card_h: f32,
    pub outer_pad_h: f32, pub outer_pad_v: f32, pub inner_pad_h: f32, pub inner_pad_v: f32,
    pub card_gap: f32, pub popup_w: f32, pub popup_h: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewCardVisual { Normal, Active, Hovered, ActiveHovered }
pub fn preview_card_visual(active: bool, hovered: bool) -> PreviewCardVisual {
    match (active, hovered) { (true, true) => PreviewCardVisual::ActiveHovered, (true, false) => PreviewCardVisual::Active, (false, true) => PreviewCardVisual::Hovered, (false, false) => PreviewCardVisual::Normal }
}

fn layout_for_w(visible_count: usize, thumb_w: f32) -> PreviewLayout {
    let thumb_w = thumb_w.round().max(MIN_PREVIEW_THUMB_W);
    let thumb_h = (thumb_w * (DEFAULT_PREVIEW_THUMB_H / DEFAULT_PREVIEW_THUMB_W)).round().max(64.0);
    let (outer_pad_h, outer_pad_v) = ((thumb_w * PREVIEW_OUTER_PAD_H_RATIO).round().max(6.0), (thumb_w * PREVIEW_OUTER_PAD_V_RATIO).round().max(6.0));
    let (inner_pad_h, inner_pad_v) = ((outer_pad_h - PREVIEW_OUTER_BEVEL_PX).max(1.0), (outer_pad_v - PREVIEW_OUTER_BEVEL_PX).max(1.0));
    let card_gap = (thumb_w * PREVIEW_CARD_GAP_RATIO).round().max(6.0);
    let card_w = thumb_w + 2.0 * PREVIEW_THUMB_FRAME_BORDER + 2.0 * PREVIEW_CARD_PAD_H;
    let card_h = PREVIEW_HEADER_H + PREVIEW_HEADER_SPACING + thumb_h + 2.0 * PREVIEW_THUMB_FRAME_BORDER + 2.0 * PREVIEW_CARD_PAD_V;
    let popup_w = 2.0 * outer_pad_h + visible_count as f32 * card_w + visible_count.saturating_sub(1) as f32 * card_gap;
    PreviewLayout { visible_count, thumb_w, thumb_h, card_w, card_h, outer_pad_h, outer_pad_v, inner_pad_h, inner_pad_v, card_gap, popup_w, popup_h: 2.0 * outer_pad_v + card_h }
}

pub fn compute_preview_layout(window_count: usize, output_width: Option<u32>) -> PreviewLayout {
    let (mut count, max_w) = (window_count.clamp(1, MAX_PREVIEW_WINDOWS), (output_width.unwrap_or(1920).max(480) as f32 - PREVIEW_SCREEN_MARGIN_PX).max(260.0));
    let def = layout_for_w(count, DEFAULT_PREVIEW_THUMB_W);
    if def.popup_w <= max_w { return def; }
    while count > 1 && layout_for_w(count, MIN_PREVIEW_THUMB_W).popup_w > max_w { count -= 1; }
    let fixed = count as f32 * (2.0 * PREVIEW_THUMB_FRAME_BORDER + 2.0 * PREVIEW_CARD_PAD_H);
    let coeff = count as f32 + 2.0 * PREVIEW_OUTER_PAD_H_RATIO + count.saturating_sub(1) as f32 * PREVIEW_CARD_GAP_RATIO;
    let mut tw = ((max_w - fixed) / coeff).floor().clamp(MIN_PREVIEW_THUMB_W, DEFAULT_PREVIEW_THUMB_W);
    let mut l = layout_for_w(count, tw);
    while l.popup_w > max_w && tw > MIN_PREVIEW_THUMB_W { tw -= 1.0; l = layout_for_w(count, tw); }
    l
}

pub fn downscale_rgba_fit(src: &[u8], sw: u32, sh: u32, mw: u32, mh: u32) -> Option<(u32, u32, Vec<u8>)> {
    if sw == 0 || sh == 0 || src.len() < sw as usize * sh as usize * 4 { return None; }
    let sc = (mw as f32 / sw as f32).min(mh as f32 / sh as f32).min(1.0);
    let (dw, dh) = (((sw as f32 * sc).round() as u32).max(1), ((sh as f32 * sc).round() as u32).max(1));
    let mut dst = vec![0u8; (dw * dh * 4) as usize];
    for dy in 0..dh {
        let sy = ((dy as u64 * sh as u64) / dh as u64).min(sh as u64 - 1) as usize;
        for dx in 0..dw {
            let sx = ((dx as u64 * sw as u64) / dw as u64).min(sw as u64 - 1) as usize;
            let (si, di) = ((sy * sw as usize + sx) * 4, (dy as usize * dw as usize + dx as usize) * 4);
            dst[di..di + 4].copy_from_slice(&src[si..si + 4]);
            dst[di + 3] = 255;
        }
    }
    Some((dw, dh, dst))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn downscale_preserves_aspect_ratio_and_bounds() {
        let (w, h, out) = downscale_rgba_fit(&vec![128u8; 400 * 200 * 4], 400, 200, 200, 120).unwrap();
        assert_eq!((w, h, out.len()), (200, 100, 200 * 100 * 4));
    }
    #[test]
    fn preview_layout_proportions_match_win7_ratios_for_1_2_3_windows() {
        for n in 1..=3 {
            let l = compute_preview_layout(n, Some(1920));
            assert_eq!((l.visible_count, l.thumb_w, l.thumb_h), (n, DEFAULT_PREVIEW_THUMB_W, DEFAULT_PREVIEW_THUMB_H));
            assert!((l.outer_pad_h / l.thumb_w - PREVIEW_OUTER_PAD_H_RATIO).abs() < 0.005 && (l.outer_pad_v / l.thumb_w - PREVIEW_OUTER_PAD_V_RATIO).abs() < 0.005 && (l.card_gap / l.thumb_w - PREVIEW_CARD_GAP_RATIO).abs() < 0.005);
            assert_eq!((l.popup_w, l.popup_h, l.inner_pad_h + PREVIEW_OUTER_BEVEL_PX, l.inner_pad_v + PREVIEW_OUTER_BEVEL_PX), (2.0 * l.outer_pad_h + n as f32 * l.card_w + (n - 1) as f32 * l.card_gap, 2.0 * l.outer_pad_v + l.card_h, l.outer_pad_h, l.outer_pad_v));
        }
    }
    #[test]
    fn preview_layout_shrinks_proportionally_for_many_windows_without_overflow() {
        let max_1920 = 1920.0 - PREVIEW_SCREEN_MARGIN_PX;
        let (l9, l12, nar) = (compute_preview_layout(9, Some(1920)), compute_preview_layout(12, Some(1920)), compute_preview_layout(12, Some(1024)));
        assert!(l9.visible_count == 9 && l9.popup_w <= max_1920 && l9.thumb_w < DEFAULT_PREVIEW_THUMB_W && l9.thumb_w >= MIN_PREVIEW_THUMB_W);
        assert!((l9.thumb_h / l9.thumb_w - DEFAULT_PREVIEW_THUMB_H / DEFAULT_PREVIEW_THUMB_W).abs() < 0.02 && (l9.outer_pad_h / l9.thumb_w - PREVIEW_OUTER_PAD_H_RATIO).abs() < 0.01 && (l9.card_gap / l9.thumb_w - PREVIEW_CARD_GAP_RATIO).abs() < 0.01);
        assert!(l12.visible_count == 12 && l12.popup_w <= max_1920 && l12.thumb_w < l9.thumb_w && l12.thumb_w >= MIN_PREVIEW_THUMB_W);
        assert!((1..12).contains(&nar.visible_count) && nar.popup_w <= 1024.0 - PREVIEW_SCREEN_MARGIN_PX && nar.thumb_w >= MIN_PREVIEW_THUMB_W);
    }
    #[test]
    fn preview_close_button_is_downsized_about_30_percent_and_inset() {
        assert!((0.65..=0.75).contains(&(PREVIEW_CLOSE_BTN_SIZE / 18.0)) && (3.0..=4.0).contains(&PREVIEW_CLOSE_INSET_PX) && PREVIEW_CLOSE_ICON_SIZE < 9);
    }
    #[test]
    fn preview_card_visual_distinguishes_active_hovered_and_both() {
        for ((a, h), w) in [((false, false), PreviewCardVisual::Normal), ((true, false), PreviewCardVisual::Active), ((false, true), PreviewCardVisual::Hovered), ((true, true), PreviewCardVisual::ActiveHovered)] {
            assert_eq!(preview_card_visual(a, h), w);
        }
    }
}
