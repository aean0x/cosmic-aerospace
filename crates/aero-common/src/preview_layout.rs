// SPDX-License-Identifier: GPL-3.0-only
//! Shared Aero window-preview card layout, thumbnail downscaling, and card styling.
//! Used by the Superbar task grouping previews; reuse for Alt-Tab and workspace overview cards.
use std::sync::LazyLock;
use crate::prelude::*;
use crate::{dwm, ui};
pub const DEFAULT_PREVIEW_THUMB_W: f32 = 200.0;
pub const DEFAULT_PREVIEW_THUMB_H: f32 = 126.0;
pub const MIN_PREVIEW_THUMB_W: f32 = 104.0;
pub const MAX_PREVIEW_WINDOWS: usize = 12;
/// Shared screencopy thumbnail capture bounds across Alt-Tab and Workspaces previews.
pub const PREVIEW_CAPTURE_W: u32 = 320;
pub const PREVIEW_CAPTURE_H: u32 = 200;
/// Shared translucent dark backing behind live window/workspace thumbnails.
pub const PREVIEW_THUMB_FRAME_BG: Color = Color::from_rgba(0.03, 0.08, 0.14, 0.45);
/// Horizontal screen margin reserved around framed preview popups: both sides get
/// `GLASS_LAYER_FRAME_PAD_PX` (8 px) + `DEFAULT_FLYOUT_EDGE_MARGIN_PX` (8 px).
pub const PREVIEW_SCREEN_MARGIN_PX: f32 = 2.0 * (crate::config::GLASS_LAYER_FRAME_PAD_PX + crate::config::DEFAULT_FLYOUT_EDGE_MARGIN_PX) as f32;
pub const PREVIEW_HEADER_H: f32 = 20.0;
pub const PREVIEW_HEADER_SPACING: f32 = 5.0;
pub const PREVIEW_CARD_PAD_H: f32 = 5.0;
pub const PREVIEW_CARD_PAD_V: f32 = 5.0;
pub const PREVIEW_THUMB_FRAME_BORDER: f32 = 1.0;
pub const PREVIEW_CARD_GAP_RATIO: f32 = 0.075;
pub const PREVIEW_CLOSE_BTN_SIZE: f32 = 13.0;
pub const PREVIEW_CLOSE_ICON_SIZE: u16 = 7;
pub const PREVIEW_CLOSE_INSET_PX: f32 = 3.0;
/// White "x" glyph drawn inside the small red preview close button.
pub const PREVIEW_CLOSE_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="7" height="7" viewBox="0 0 7 7" fill="none"><path d="M1.4 1.4l4.2 4.2M5.6 1.4l-4.2 4.2" stroke="#ffffff" stroke-width="1.35" stroke-linecap="round"/></svg>"##;
static PREVIEW_CLOSE_ICON: LazyLock<widget::icon::Handle> = LazyLock::new(|| widget::icon::from_svg_bytes(PREVIEW_CLOSE_SVG).symbolic(false));

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewLayout {
    pub visible_count: usize, pub thumb_w: f32, pub thumb_h: f32, pub card_w: f32, pub card_h: f32,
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
    let card_gap = (thumb_w * PREVIEW_CARD_GAP_RATIO).round().max(6.0);
    let card_w = thumb_w + 2.0 * PREVIEW_THUMB_FRAME_BORDER + 2.0 * PREVIEW_CARD_PAD_H;
    let card_h = PREVIEW_HEADER_H + PREVIEW_HEADER_SPACING + thumb_h + 2.0 * PREVIEW_THUMB_FRAME_BORDER + 2.0 * PREVIEW_CARD_PAD_V;
    let popup_w = visible_count as f32 * card_w + visible_count.saturating_sub(1) as f32 * card_gap;
    PreviewLayout { visible_count, thumb_w, thumb_h, card_w, card_h, card_gap, popup_w, popup_h: card_h }
}

pub fn preview_screen_margin_px() -> f32 {
    2.0 * (crate::config::GLASS_LAYER_FRAME_PAD_PX + crate::config::load_flyout_edge_margin()) as f32
}

pub fn compute_preview_layout_with_margin(
    window_count: usize,
    output_width: Option<u32>,
    screen_margin_px: f32,
) -> PreviewLayout {
    let (mut count, max_w) = (window_count.clamp(1, MAX_PREVIEW_WINDOWS), (output_width.unwrap_or(1920).max(480) as f32 - screen_margin_px).max(260.0));
    let def = layout_for_w(count, DEFAULT_PREVIEW_THUMB_W);
    if def.popup_w <= max_w { return def; }
    while count > 1 && layout_for_w(count, MIN_PREVIEW_THUMB_W).popup_w > max_w { count -= 1; }
    let fixed = count as f32 * (2.0 * PREVIEW_THUMB_FRAME_BORDER + 2.0 * PREVIEW_CARD_PAD_H);
    let coeff = count as f32 + count.saturating_sub(1) as f32 * PREVIEW_CARD_GAP_RATIO;
    let mut tw = ((max_w - fixed) / coeff).floor().clamp(MIN_PREVIEW_THUMB_W, DEFAULT_PREVIEW_THUMB_W);
    let mut l = layout_for_w(count, tw);
    while l.popup_w > max_w && tw > MIN_PREVIEW_THUMB_W { tw -= 1.0; l = layout_for_w(count, tw); }
    l
}

pub fn compute_preview_layout(window_count: usize, output_width: Option<u32>) -> PreviewLayout {
    compute_preview_layout_with_margin(window_count, output_width, preview_screen_margin_px())
}

#[cfg(test)]
fn downscale_rgba_fit(src: &[u8], sw: u32, sh: u32, mw: u32, mh: u32) -> Option<(u32, u32, Vec<u8>)> {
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
            assert!((l.card_gap / l.thumb_w - PREVIEW_CARD_GAP_RATIO).abs() < 0.005);
            assert_eq!((l.popup_w, l.popup_h), (n as f32 * l.card_w + (n - 1) as f32 * l.card_gap, l.card_h));
        }
    }
    #[test]
    fn preview_layout_shrinks_proportionally_for_many_windows_without_overflow() {
        let max_1920 = 1920.0 - PREVIEW_SCREEN_MARGIN_PX;
        let (l9, l12, nar) = (compute_preview_layout(9, Some(1920)), compute_preview_layout(12, Some(1920)), compute_preview_layout(12, Some(1024)));
        assert!(l9.visible_count == 9 && l9.popup_w <= max_1920 && l9.thumb_w < DEFAULT_PREVIEW_THUMB_W && l9.thumb_w >= MIN_PREVIEW_THUMB_W);
        assert!((l9.thumb_h / l9.thumb_w - DEFAULT_PREVIEW_THUMB_H / DEFAULT_PREVIEW_THUMB_W).abs() < 0.02 && (l9.card_gap / l9.thumb_w - PREVIEW_CARD_GAP_RATIO).abs() < 0.01);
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

/// Win7-style red Aero close button for preview cards (normal, hover, pressed).
pub fn preview_close_btn_style() -> ButtonClass {
    ui::btn_class(|h, p| {
        let (bg, bc) = if p { (ui::vgrad(&[(0.0, Color::from_rgb8(204, 72, 46)), (0.48, Color::from_rgb8(168, 36, 18)), (1.0, Color::from_rgb8(186, 48, 24))]), Color::from_rgb8(102, 22, 12)) }
            else if h { (ui::vgrad(&[(0.0, Color::from_rgb8(251, 157, 139)), (0.46, Color::from_rgb8(238, 109, 86)), (0.50, Color::from_rgb8(212, 40, 9)), (1.0, Color::from_rgb8(232, 72, 34))]), Color::from_rgba(1.0, 0.86, 0.78, 0.92)) }
            else { (ui::vgrad(&[(0.0, Color::from_rgba(0.88, 0.54, 0.48, 0.82)), (0.48, Color::from_rgba(0.81, 0.34, 0.25, 0.86)), (1.0, Color::from_rgba(0.76, 0.24, 0.16, 0.84))]), Color::from_rgba(0.32, 0.06, 0.04, 0.72)) };
        ui::btn_style(Some(bg), bc, 1.0, 2.5, Some(Color::WHITE))
    })
}

/// Small red Aero `[x]` button for preview cards; place it with [`preview_corner_overlay`] in the top-right.
pub fn preview_close_button<'a, M: Clone + 'static>(on_press: M) -> Element<'a, M> {
    widget::button::custom(ui::centered(widget::icon::icon(PREVIEW_CLOSE_ICON.clone()).size(PREVIEW_CLOSE_ICON_SIZE)))
        .width(Length::Fixed(PREVIEW_CLOSE_BTN_SIZE)).height(Length::Fixed(PREVIEW_CLOSE_BTN_SIZE)).padding(0)
        .class(preview_close_btn_style()).on_press(on_press).into()
}

/// Overlay `child` in the top-right (`right`) or top-left corner of a `w` x `h` preview frame,
/// inset by [`PREVIEW_CLOSE_INSET_PX`].
pub fn preview_corner_overlay<'a, M: 'a>(child: impl Into<Element<'a, M>>, w: f32, h: f32, right: bool) -> Element<'a, M> {
    let pad = if right { Padding::new(0.0).top(PREVIEW_CLOSE_INSET_PX).right(PREVIEW_CLOSE_INSET_PX) } else { Padding::new(0.0).top(PREVIEW_CLOSE_INSET_PX).left(PREVIEW_CLOSE_INSET_PX) };
    container(child).width(Length::Fixed(w)).height(Length::Fixed(h)).padding(pad)
        .align_x(if right { Horizontal::Right } else { Horizontal::Left }).align_y(Vertical::Top).into()
}
/// Shared thumbnail inner frame backed by `PREVIEW_THUMB_FRAME_BG` with live `radius_xs`.
pub fn preview_thumb_frame_class(border_color: Color) -> ContainerClass<'static> {
    ContainerClass::custom(move |t| {
        let r = t.cosmic().corner_radii.radius_xs[0];
        ui::box_style(Some(Background::Color(PREVIEW_THUMB_FRAME_BG)), border_color, PREVIEW_THUMB_FRAME_BORDER, r)
    })
}

/// Shared white-on-glass header title for Superbar and Alt-Tab preview cards.
pub fn preview_header_title<'a, M: 'a>(title: String) -> Element<'a, M> {
    ui::shadow_txt1(title, 11.5, false, (1.0, 1.0), 0.65, true)
}

/// Preview card fill, border, and thumbnail-frame border for each card visual state.
/// `Active` and `ActiveHovered` inherit from the live COSMIC accent via `dwm::accent_shade`;
/// `Normal` and `Hovered` stay neutral white glass.
pub fn preview_card_colors(v: PreviewCardVisual, accent_rgb: [f32; 3]) -> (Background, Color, Color) {
    match v {
        PreviewCardVisual::ActiveHovered => (
            ui::vgrad(&[
                (0.0, dwm::accent_shade(Color::WHITE, accent_rgb, 0.12, 0.42)),
                (0.48, dwm::accent_shade(Color::WHITE, accent_rgb, 0.56, 0.25)),
                (1.0, dwm::accent_shade(Color::WHITE, accent_rgb, 0.72, 0.33)),
            ]),
            dwm::accent_shade(Color::WHITE, accent_rgb, 0.46, 0.95),
            dwm::accent_shade(Color::WHITE, accent_rgb, 0.42, 0.84),
        ),
        PreviewCardVisual::Active => (
            ui::vgrad(&[
                (0.0, dwm::accent_shade(Color::WHITE, accent_rgb, 0.20, 0.34)),
                (0.48, dwm::accent_shade(Color::WHITE, accent_rgb, 0.70, 0.18)),
                (1.0, dwm::accent_shade(Color::WHITE, accent_rgb, 0.84, 0.26)),
            ]),
            dwm::accent_shade(Color::WHITE, accent_rgb, 0.68, 0.86),
            dwm::accent_shade(Color::WHITE, accent_rgb, 0.56, 0.72),
        ),
        PreviewCardVisual::Hovered => (
            ui::vgrad(&[
                (0.0, Color::from_rgba(0.94, 0.95, 0.96, 0.28)),
                (0.48, Color::from_rgba(0.75, 0.78, 0.81, 0.17)),
                (1.0, Color::from_rgba(0.66, 0.69, 0.73, 0.23)),
            ]),
            Color::from_rgba(0.84, 0.86, 0.89, 0.82),
            Color::from_rgba(0.88, 0.90, 0.92, 0.66),
        ),
        PreviewCardVisual::Normal => (
            ui::vgrad(&[
                (0.0, Color::from_rgba(1.0, 1.0, 1.0, 0.07)),
                (1.0, Color::from_rgba(1.0, 1.0, 1.0, 0.03)),
            ]),
            Color::from_rgba(1.0, 1.0, 1.0, 0.16),
            Color::from_rgba(1.0, 1.0, 1.0, AERO_BEVEL_WHITE_ALPHA),
        ),
    }
}

#[cfg(test)]
mod card_style_tests {
    use super::*;
    #[test]
    fn preview_card_colors_give_each_state_a_distinct_look() {
        let accent = crate::color::SKY_GLASS_PRESET.rgb_f32();
        let states = [PreviewCardVisual::Normal, PreviewCardVisual::Active, PreviewCardVisual::Hovered, PreviewCardVisual::ActiveHovered];
        let colors: Vec<_> = states.iter().map(|&v| preview_card_colors(v, accent)).collect();
        for i in 0..colors.len() { for j in i + 1..colors.len() { assert_ne!(colors[i], colors[j], "states {i} and {j} must look different"); } }
        assert_ne!(preview_card_colors(PreviewCardVisual::Active, accent), preview_card_colors(PreviewCardVisual::Active, [0.18, 0.55, 0.23]));
        assert_eq!(preview_card_colors(PreviewCardVisual::Normal, accent), preview_card_colors(PreviewCardVisual::Normal, [0.18, 0.55, 0.23]));
    }
    #[test]
    fn downscale_rejects_empty_or_short_sources_and_never_upscales() {
        assert!(downscale_rgba_fit(&[], 0, 10, 5, 5).is_none());
        assert!(downscale_rgba_fit(&[0u8; 8], 4, 4, 2, 2).is_none());
        let (w, h, out) = downscale_rgba_fit(&vec![7u8; 10 * 10 * 4], 10, 10, 50, 50).unwrap();
        assert_eq!((w, h, out.len()), (10, 10, 10 * 10 * 4));
        assert!(out.chunks(4).all(|p| p[3] == 255));
    }
}
