// SPDX-License-Identifier: GPL-3.0-only
//! Taskbar window-preview glass frame: the same translucent Aero glass tint as the
//! Start menu plus the shared top-corner glow sprites (no flat top glow band).
use std::sync::LazyLock;

use aero_common::color::SKY_GLASS_PRESET;
use aero_common::dwm::{glass_overlay_stops, hsv_to_rgb};
use aero_common::pins::xdg_config_dir;
use aero_common::prelude::*;
use ::image as image_crate;
use cosmic::iced::ContentFit;

/// Matches `AERO_CORNER_GLOW_INTENSITY` in the compositor shader and the Start menu.
const AERO_CORNER_GLOW_INTENSITY: f32 = 0.62;
const AERO_CORNER_GLOW_ACTIVE_ALPHA: f32 = 0.80;

pub struct CornerGlowSprites { top_left: image::Handle, top_right: image::Handle, tex_w: f32, tex_h: f32 }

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

fn corner_glow_opacity(is_dark: bool) -> f32 {
    AERO_CORNER_GLOW_INTENSITY * if is_dark { 0.70 } else { AERO_CORNER_GLOW_ACTIVE_ALPHA }
}

/// Start menu glass background: `glass_overlay_stops` at their native translucent alphas.
fn preview_glass_background(accent: Option<[f32; 3]>) -> Background {
    ui::vgrad(&glass_overlay_stops(accent).map(|(o, c)| (o, Color::from_rgba(c[0], c[1], c[2], c[3]))))
}

fn mask_and_mirror_corner_rgba(src: &[u8], w: u32, h: u32, r: f32) -> (Vec<u8>, Vec<u8>) {
    let (mut l, mut rt) = (vec![0u8; (w * h * 4) as usize], vec![0u8; (w * h * 4) as usize]);
    for y in 0..h {
        let yf = y as f32 + 0.5;
        for x in 0..w {
            let xf = x as f32 + 0.5;
            let mask = if xf < r && yf < r { let t = ((xf - r).hypot(yf - r) - (r - 0.5)).clamp(0.0, 1.0); 1.0 - t * t * (3.0 - 2.0 * t) } else { 1.0 };
            let (li, ri) = (((y * w + x) * 4) as usize, ((y * w + (w - 1 - x)) * 4) as usize);
            let px = [src[li], src[li + 1], src[li + 2], (src[li + 3] as f32 * mask).round() as u8];
            l[li..li + 4].copy_from_slice(&px); rt[ri..ri + 4].copy_from_slice(&px);
        }
    }
    (l, rt)
}

fn build_procedural_corner_glow_rgba(w: u32, h: u32, r: f32) -> (Vec<u8>, Vec<u8>) {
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

fn load_corner_glow_sprites() -> CornerGlowSprites {
    let (w, h, l, r) = aero_common::find_asset("framecornereffect.png").and_then(|p| image_crate::open(&p).ok())
        .map(|im| im.to_rgba8()).filter(|im| im.width() > 0 && im.height() > 0)
        .map(|im| { let (w, h) = im.dimensions(); let (l, r) = mask_and_mirror_corner_rgba(im.as_raw(), w, h, 7.0); (w, h, l, r) })
        .unwrap_or_else(|| { let (l, r) = build_procedural_corner_glow_rgba(220, 96, 7.0); (220, 96, l, r) });
    CornerGlowSprites { top_left: image::Handle::from_rgba(w, h, l), top_right: image::Handle::from_rgba(w, h, r), tex_w: w as f32, tex_h: h as f32 }
}

/// Preview popup frame: translucent Start menu glass + shared top corner-glow sprites,
/// wrapped in the same 1 px white inner / 1 px dark outer borders as before.
pub fn preview_glass_frame<'a, M: 'a>(content: impl Into<Element<'a, M>>, accent: Option<[f32; 3]>, pad: Padding, width: f32, height: f32) -> Element<'a, M> {
    let body: Element<'a, M> = container(content).width(Length::Fill).height(Length::Fill).padding(pad).into();
    let inner: Element<'a, M> = if corner_glow_enabled() {
        let sprites = &*CORNER_GLOW;
        let (ga, gw, gh) = (corner_glow_opacity(cosmic::theme::active().cosmic().is_dark), (width * 0.48).min(sprites.tex_w).max(64.0), (height * 0.45).min(sprites.tex_h).max(48.0));
        let gimg = |h: &image::Handle| image(h.clone()).width(Length::Fixed(gw)).height(Length::Fixed(gh)).content_fit(ContentFit::Fill).opacity(ga).into();
        let glow: Element<'a, M> = container(row::with_children(vec![gimg(&sprites.top_left), widget::space::horizontal().width(Length::Fill).into(), gimg(&sprites.top_right)]).width(Length::Fill).height(Length::Fixed(gh)))
            .width(Length::Fill).height(Length::Fill).align_y(Vertical::Top).into();
        stack(vec![glow, body]).width(Length::Fill).height(Length::Fill).into()
    } else { body };
    let framed = container(inner).width(Length::Fill).height(Length::Fill)
        .class(ui::box_class(Some(preview_glass_background(accent)), Color::from_rgba(1.0, 1.0, 1.0, 0.58), 1.0, 6.0));
    container(framed).width(Length::Fixed(width)).height(Length::Fixed(height)).padding(1)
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
}
