// SPDX-License-Identifier: GPL-3.0-only
//! Taskbar window-preview glass frame: the same translucent Aero glass tint as the
//! Start menu plus the shared top-left corner glow sprite (no flat top glow band).
use std::sync::LazyLock;

use crate::color::SKY_GLASS_PRESET;
use crate::dwm::{glass_overlay_stops, hsv_to_rgb};
use crate::pins::xdg_config_dir;
use crate::prelude::*;
use ::image as image_crate;
use cosmic::iced::ContentFit;

/// Matches `AERO_CORNER_GLOW_INTENSITY` in the compositor shader and the Start menu.
pub const AERO_CORNER_GLOW_INTENSITY: f32 = 0.62;
pub const AERO_CORNER_GLOW_ACTIVE_ALPHA: f32 = 0.80;

pub struct CornerGlowSprites { pub top_left: image::Handle, pub top_right: image::Handle, pub tex_w: f32, pub tex_h: f32 }

static CORNER_GLOW: LazyLock<CornerGlowSprites> = LazyLock::new(load_corner_glow_sprites);

fn glass_key(key: &str) -> Option<String> {
    std::fs::read_to_string(xdg_config_dir().join("cosmic/com.aerospace.AeroGlass/v1").join(key)).ok().map(|s| s.trim().to_string())
}

fn glass_key_f32(key: &str, default: f32) -> f32 {
    glass_key(key).and_then(|s| s.parse::<f32>().ok()).unwrap_or(default)
}

/// Same tint source as the Aero window frames (`cosmic-comp`): the COSMIC accent when
/// `follow_cosmic_accent` is on, otherwise the user's configured Aero glass hue/saturation/brightness.
pub fn preview_glass_accent(follow_cosmic_accent: bool, system_accent_rgb: [f32; 3]) -> Option<[f32; 3]> {
    if follow_cosmic_accent { return Some(system_accent_rgb); }
    let (h, s, v) = (glass_key_f32("hue", 210.0), glass_key_f32("saturation", 54.0), glass_key_f32("brightness", 98.8));
    let rgb = hsv_to_rgb(h, s, v);
    Some(if rgb.iter().all(|c| c.is_finite()) { rgb } else { SKY_GLASS_PRESET.rgb_f32() })
}

fn corner_glow_enabled() -> bool {
    glass_key("enable_corner_glow").map_or(true, |s| s != "false")
}

pub fn corner_glow_opacity(is_dark: bool) -> f32 {
    AERO_CORNER_GLOW_INTENSITY * if is_dark { 0.70 } else { AERO_CORNER_GLOW_ACTIVE_ALPHA }
}

/// Start menu glass background: `glass_overlay_stops` at their native translucent alphas.
fn preview_glass_background(accent: Option<[f32; 3]>) -> Background {
    ui::vgrad(&glass_overlay_stops(accent).map(|(o, c)| (o, Color::from_rgba(c[0], c[1], c[2], c[3]))))
}

pub fn mask_and_mirror_corner_rgba(src: &[u8], w: u32, h: u32, r: f32) -> (Vec<u8>, Vec<u8>) {
    let (mut l, mut rt) = (vec![0u8; (w * h * 4) as usize], vec![0u8; (w * h * 4) as usize]);
    for y in 0..h {
        let yf = y as f32 + 0.5;
        for x in 0..w {
            let xf = x as f32 + 0.5;
            let mask = if xf < r && yf < r { 1.0 - crate::animation::smoothstep((xf - r).hypot(yf - r) - (r - 0.5)) } else { 1.0 };
            let (li, ri) = (((y * w + x) * 4) as usize, ((y * w + (w - 1 - x)) * 4) as usize);
            let px = [src[li], src[li + 1], src[li + 2], (src[li + 3] as f32 * mask).round() as u8];
            l[li..li + 4].copy_from_slice(&px);
            rt[ri..ri + 4].copy_from_slice(&px);
        }
    }
    (l, rt)
}

pub fn build_procedural_corner_glow_rgba(w: u32, h: u32, r: f32) -> (Vec<u8>, Vec<u8>) {
    let (mut base, wf, hf) = (vec![0u8; (w * h * 4) as usize], w.max(1) as f32, h.max(1) as f32);
    for y in 0..h {
        let ny = (y as f32 + 0.5) / hf;
        for x in 0..w {
            let (nx, d) = ((x as f32 + 0.5) / wf, ((x as f32 + 0.5) / wf * 1.15).hypot(ny * 1.35));
            let bloom = (1.0 - d).clamp(0.0, 1.0).powf(2.2);
            let rib = (1.0 - ny * 2.8).clamp(0.0, 1.0).powf(2.0) * (1.0 - nx * 1.1).clamp(0.0, 1.0).powf(1.5) * 0.42;
            let fade = ((1.0 - nx) * 5.0).clamp(0.0, 1.0) * ((1.0 - ny) * 5.0).clamp(0.0, 1.0);
            let m = (1.0 - d).clamp(0.0, 1.0);
            let i = ((y * w + x) * 4) as usize;
            base[i..i + 4].copy_from_slice(&[(116.0 + 130.0 * m).round() as u8, (184.0 + 67.0 * m).round() as u8, 255, ((bloom * 0.85 + rib).clamp(0.0, 1.0) * fade * 255.0).round() as u8]);
        }
    }
    mask_and_mirror_corner_rgba(&base, w, h, r)
}

pub fn load_corner_glow_sprites() -> CornerGlowSprites {
    let (w, h, l, r) = crate::find_asset("framecornereffect.png").and_then(|p| image_crate::open(&p).ok())
        .map(|im| im.to_rgba8()).filter(|im| im.width() > 0 && im.height() > 0)
        .map(|im| { let (w, h) = im.dimensions(); let (l, r) = mask_and_mirror_corner_rgba(im.as_raw(), w, h, 7.0); (w, h, l, r) })
        .unwrap_or_else(|| { let (l, r) = build_procedural_corner_glow_rgba(220, 96, 7.0); (220, 96, l, r) });
    CornerGlowSprites { top_left: image::Handle::from_rgba(w, h, l), top_right: image::Handle::from_rgba(w, h, r), tex_w: w as f32, tex_h: h as f32 }
}

/// `(inner, outer)` lengths: fixed height fills the frame; `None` shrinks to fit the content.
fn frame_lengths(height: Option<f32>) -> (Length, Length) {
    height.map_or((Length::Shrink, Length::Shrink), |h| (Length::Fill, Length::Fixed(h)))
}

/// Corner-glow sprite height. Fixed-height frames scale with the frame (capped by the sprite,
/// floored at 48 px); shrink-to-fit frames use the sprite's native height capped at 96 px.
fn corner_glow_height(height: Option<f32>, tex_h: f32) -> f32 {
    height.map_or_else(|| tex_h.min(96.0), |h| (h * 0.45).min(tex_h).max(48.0))
}

/// Aero glass popup/flyout frame: translucent Start menu glass + shared 62% top-left corner-glow sprite,
/// wrapped in the same 1 px white inner / 1 px dark outer borders as before.
/// `height: Some(h)` fixes the frame height; `None` shrinks to fit (calendar and other autosized flyouts).
pub fn preview_glass_frame<'a, M: 'a>(content: impl Into<Element<'a, M>>, accent: Option<[f32; 3]>, pad: Padding, width: f32, height: Option<f32>) -> Element<'a, M> {
    let (inner_h, outer_h) = frame_lengths(height);
    let body: Element<'a, M> = container(content).width(Length::Fill).height(inner_h).padding(pad).into();
    let inner: Element<'a, M> = if corner_glow_enabled() {
        let sprite = &*CORNER_GLOW;
        let (ga, gw, gh) = (corner_glow_opacity(cosmic::theme::active().cosmic().is_dark), (width * 0.48).min(sprite.tex_w).max(64.0), corner_glow_height(height, sprite.tex_h));
        let glow: Element<'a, M> = container(
            image(sprite.top_left.clone()).width(Length::Fixed(gw)).height(Length::Fixed(gh)).content_fit(ContentFit::Fill).opacity(ga),
        ).width(Length::Fill).height(inner_h).align_x(Horizontal::Left).align_y(Vertical::Top).into();
        stack(vec![glow, body]).width(Length::Fill).height(inner_h).into()
    } else { body };
    let framed = container(inner).width(Length::Fill).height(inner_h)
        .class(ui::box_class(Some(preview_glass_background(accent)), Color::from_rgba(1.0, 1.0, 1.0, 0.58), 1.0, 6.0));
    container(framed).width(Length::Fixed(width)).height(outer_h).padding(1)
        .class(ContainerClass::custom(|_| container::Style {
            border: Border { color: Color::from_rgba(0.0, 0.0, 0.0, 0.62), width: 1.0, radius: Radius::from(7.0) },
            shadow: Shadow::default(), ..Default::default()
        })).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_glass_uses_start_menu_translucent_stops() {
        let stops = glass_overlay_stops(Some([0.235, 0.498, 0.694]));
        assert!(stops.iter().all(|(_, c)| c[3] <= 0.36), "preview glass must stay translucent like the Start menu");
    }
    #[test]
    fn corner_glow_respects_62_percent_intensity() {
        assert!((corner_glow_opacity(false) - 0.62 * 0.80).abs() < 1e-6);
        assert!((corner_glow_opacity(true) - 0.62 * 0.70).abs() < 1e-6);
    }
    #[test]
    fn top_left_mask_only_clips_top_left_corner() {
        let (w, h) = (16u32, 16u32);
        let src = vec![255u8; (w * h * 4) as usize];
        let (masked, _) = mask_and_mirror_corner_rgba(&src, w, h, 7.0);
        assert_eq!(masked[3], 0, "top-left corner pixel (0,0) should be clipped");
        let tr_alpha = masked[((w - 1) * 4 + 3) as usize];
        assert_eq!(tr_alpha, 255, "top-right pixel should remain unmasked");
    }
    #[test]
    fn fixed_height_frame_scales_corner_glow_with_frame() {
        assert_eq!(frame_lengths(Some(200.0)), (Length::Fill, Length::Fixed(200.0)));
        assert!((corner_glow_height(Some(200.0), 96.0) - 90.0).abs() < 1e-6);
        assert!((corner_glow_height(Some(400.0), 96.0) - 96.0).abs() < 1e-6, "capped by sprite height");
        assert!((corner_glow_height(Some(40.0), 96.0) - 48.0).abs() < 1e-6, "floored at 48 px");
        let _: Element<'_, ()> = preview_glass_frame(widget::space::horizontal(), None, Padding::from(4), 300.0, Some(180.0));
    }
    #[test]
    fn shrink_to_fit_frame_keeps_native_corner_glow() {
        assert_eq!(frame_lengths(None), (Length::Shrink, Length::Shrink));
        assert!((corner_glow_height(None, 120.0) - 96.0).abs() < 1e-6, "native sprite height capped at 96 px");
        assert!((corner_glow_height(None, 80.0) - 80.0).abs() < 1e-6);
        let _: Element<'_, ()> = preview_glass_frame(widget::space::horizontal(), Some([0.2, 0.5, 0.7]), Padding::from(7), 388.0, None);
    }
}
