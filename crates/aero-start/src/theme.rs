// SPDX-License-Identifier: GPL-3.0-only
use std::time::Duration;
use aero_common::color::{SKY_GLASS_PRESET, aero_palette};
use aero_common::dwm::glass_overlay_stops;
use aero_common::prelude::*;
pub use aero_common::ui::{rgb8, rgba8 as rgb8_rgba};
use aero_common::ui::{box_style, btn_class, btn_style, vgrad};
use cosmic::iced::Vector;
use cosmic::theme::TextInput as TextInputClass;
use cosmic::widget::button::Style as ButtonStyle;
use crate::app::Message;

pub const AERO_CORNER_GLOW_INTENSITY: f32 = 0.62;
pub const AERO_CORNER_GLOW_ACTIVE_ALPHA: f32 = 0.80;
pub const COGWHEEL_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M6.8 1.4h2.4l.4 1.8a5.1 5.1 0 0 1 1.2.5l1.6-1 1.7 1.7-1 1.6c.2.4.4.8.5 1.2l1.8.4v2.4l-1.8.4c-.1.4-.3.8-.5 1.2l1 1.6-1.7 1.7-1.6-1c-.4.2-.8.4-1.2.5l-.4 1.8H6.8l-.4-1.8a5.1 5.1 0 0 1-1.2-.5l-1.6 1-1.7-1.7 1-1.6a5.1 5.1 0 0 1-.5-1.2L.6 9.2V6.8l1.8-.4c.1-.4.3-.8.5-1.2l-1-1.6 1.7-1.7 1.6 1c.4-.2.8-.4 1.2-.5l.4-1.8ZM8 5.4a2.6 2.6 0 1 0 0 5.2 2.6 2.6 0 0 0 0-5.2Z" fill="#eef5fc" fill-rule="evenodd" stroke="#18222c" stroke-opacity="0.45" stroke-width="0.65" stroke-linejoin="round"/></svg>"##;
pub const SEARCH_GLASS_LIGHT_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><circle cx="10" cy="6.5" r="4" fill="#74B8FC" fill-opacity="0.28" stroke="#3C7FB1" stroke-width="1.6"/><path d="M7 9.5L2.5 14" stroke="#2C628B" stroke-width="2" stroke-linecap="round"/></svg>"##;
pub const SEARCH_GLASS_DARK_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><circle cx="10" cy="6.5" r="4" fill="#74B8FC" fill-opacity="0.22" stroke="#88C4F8" stroke-width="1.6"/><path d="M7 9.5L2.5 14" stroke="#A4D2FB" stroke-width="2" stroke-linecap="round"/></svg>"##;

pub struct CornerGlowSprites { pub top_left: image::Handle, pub top_right: image::Handle, pub tex_w: f32, pub tex_h: f32 }
pub fn corner_glow_opacity(is_dark: bool) -> f32 { AERO_CORNER_GLOW_INTENSITY * if is_dark { 0.70 } else { AERO_CORNER_GLOW_ACTIVE_ALPHA } }

pub fn mask_and_mirror_corner_rgba(src: &[u8], w: u32, h: u32, r: f32) -> (Vec<u8>, Vec<u8>) {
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
    let (w, h, l, r) = aero_common::find_asset("framecornereffect.png").and_then(|p| ::image::open(&p).ok())
        .map(|im| im.to_rgba8()).filter(|im| im.width() > 0 && im.height() > 0)
        .map(|im| { let (w, h) = im.dimensions(); let (l, r) = mask_and_mirror_corner_rgba(im.as_raw(), w, h, 7.0); (w, h, l, r) })
        .unwrap_or_else(|| { let (l, r) = build_procedural_corner_glow_rgba(220, 96, 7.0); (220, 96, l, r) });
    CornerGlowSprites { top_left: image::Handle::from_rgba(w, h, l), top_right: image::Handle::from_rgba(w, h, r), tex_w: w as f32, tex_h: h as f32 }
}

#[derive(Debug, Clone, Copy)]
pub struct AeroPalette {
    pub is_dark: bool, pub glass_stops: [(f32, [f32; 4]); 3], pub accent_rgb: [f32; 3],
    pub col2_bg: Color, pub col3_bg: Color, pub search_well_bg: Color, pub input_bg: Color,
    pub input_border_rest: Color, pub input_border_focus: Color, pub divider: Color,
    pub text_primary: Color, pub text_secondary: Color, pub text_disabled: Color,
    pub heading: Color, pub card_dark_border: Color, pub card_white_halo: Color,
}
impl AeroPalette {
    pub fn resolve(is_dark: bool, glass_accent: Option<[f32; 3]>) -> Self {
        let (gs, ar) = (glass_overlay_stops(glass_accent), glass_accent.unwrap_or_else(|| SKY_GLASS_PRESET.rgb_f32()));
        let pick = |d: Color, l: Color| if is_dark { d } else { l };
        Self {
            is_dark, glass_stops: gs, accent_rgb: ar,
            col2_bg: pick(Color::from_rgb8(0x1D, 0x23, 0x2C), rgb8(aero_palette::SURFACE_CHROME_TINT_RGB)),
            col3_bg: pick(Color::from_rgb8(0x16, 0x1B, 0x22), Color::WHITE),
            search_well_bg: pick(Color::from_rgb8(0x1B, 0x20, 0x28), rgb8(aero_palette::SURFACE_CHROME_TINT_RGB)),
            input_bg: pick(Color::from_rgb8(0x10, 0x14, 0x1A), Color::WHITE),
            input_border_rest: pick(Color::from_rgba(1.0, 1.0, 1.0, 0.22), rgb8(aero_palette::CONTROL_REST_BORDER_RGB)),
            input_border_focus: pick(Color::from_rgb(ar[0], ar[1], ar[2]), rgb8(aero_palette::CONTROL_HOVER_BORDER_RGB)),
            divider: pick(Color::from_rgba(1.0, 1.0, 1.0, 0.11), rgb8(aero_palette::DIVIDER_GROUPBOX_RGB)),
            text_primary: pick(Color::from_rgb8(0xF2, 0xF6, 0xFA), Color::BLACK),
            text_secondary: pick(Color::from_rgb8(0x9B, 0xA8, 0xB8), Color::from_rgb8(0x5A, 0x64, 0x70)),
            text_disabled: pick(Color::from_rgb8(0x66, 0x72, 0x82), rgb8(aero_palette::TEXT_DISABLED_RGB)),
            heading: pick(Color::from_rgb8(0x74, 0xB8, 0xFC), rgb8(aero_palette::AERO_NAVY_HEADING_RGB)),
            card_dark_border: Color::from_rgba(0.0, 0.0, 0.0, if is_dark { 0.56 } else { 0.27 }),
            card_white_halo: Color::from_rgba(1.0, 1.0, 1.0, if is_dark { 0.16 } else { 0.36 }),
        }
    }
    fn accent(self, a: f32) -> Color { Color::from_rgba(self.accent_rgb[0], self.accent_rgb[1], self.accent_rgb[2], a) }
}

pub fn aero_tooltip<'a>(content: impl Into<Element<'a, Message>>, tip: impl Into<String>, pos: widget::tooltip::Position, p: AeroPalette) -> Element<'a, Message> {
    let tip = tip.into();
    if tip.trim().is_empty() { return content.into(); }
    let fg = if p.is_dark { Color::from_rgb8(0xF2, 0xF6, 0xFA) } else { Color::from_rgb8(0x1E, 0x24, 0x2B) };
    widget::tooltip(content, container(ui::txt(tip, 11.0, fg, false)).max_width(300.0).padding([2, 4]), pos)
        .delay(Duration::from_millis(320)).gap(6).padding(5).snap_within_viewport(true)
        .class(ContainerClass::custom(move |_| {
            let (bg, bc, sh) = if p.is_dark {
                (vgrad(&[(0.0, Color::from_rgb8(0x27, 0x2F, 0x3A)), (1.0, Color::from_rgb8(0x1B, 0x20, 0x28))]), Color::from_rgba(1.0, 1.0, 1.0, 0.22), Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.48), offset: Vector::new(0.0, 3.0), blur_radius: 8.0 })
            } else {
                (vgrad(&[(0.0, Color::WHITE), (1.0, Color::from_rgb8(0xEB, 0xEB, 0xEB))]), Color::from_rgba(0.0, 0.0, 0.0, 0.40), Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.30), offset: Vector::new(2.0, 3.0), blur_radius: 6.0 })
            };
            container::Style { shadow: sh, ..box_style(Some(bg), bc, 1.0, 3.0) }
        })).into()
}

pub fn theme_divider_hline<'a>() -> Element<'a, Message> {
    container(widget::space::horizontal().width(Length::Fill)).width(Length::Fill).height(Length::Fixed(1.0))
        .class(ContainerClass::custom(|t| container::Style { background: Some(Color::from(t.cosmic().background(false).divider).into()), ..Default::default() })).into()
}

pub fn glass_shadow_label(label: impl Into<String>, size: f32, semibold: bool) -> Element<'static, Message> { ui::shadow_txt1(label.into(), size, semibold, (1.0, 1.0), 0.72, false) }
pub fn glass_etched_separator() -> Element<'static, Message> { column::with_children(vec![ui::hline(Color::from_rgba(0.0, 0.0, 0.0, 0.30)), ui::hline(Color::from_rgba(1.0, 1.0, 1.0, 0.14))]).spacing(0).into() }

pub fn cosmic_menu_card_style(blur: Option<f32>) -> ContainerClass<'static> {
    ContainerClass::custom(move |t| {
        let c = t.cosmic(); let bg = c.background(false);
        container::Style {
            background: Some(Color::from(bg.base).into()), text_color: Some(Color::from(bg.on)),
            border: Border { color: Color::from(bg.divider), width: 1.0, radius: c.corner_radii.radius_s.into() },
            shadow: blur.map_or_else(Shadow::default, |blur_radius| Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.42), offset: Vector::new(0.0, 4.0), blur_radius }),
            ..Default::default()
        }
    })
}

pub fn search_input_style(p: AeroPalette) -> TextInputClass {
    let mk = move || cosmic::widget::text_input::Appearance {
        background: p.input_bg.into(), border_radius: Radius::from(0.0), border_offset: None, border_width: 0.0, border_color: Color::TRANSPARENT,
        label_color: p.text_primary, placeholder_color: p.text_secondary, selected_text_color: if p.is_dark { Color::WHITE } else { Color::BLACK },
        icon_color: None, text_color: Some(p.text_primary), selected_fill: if p.is_dark { p.accent(0.45) } else { rgb8(aero_palette::CONTROL_FOCUS_RING_RGB) },
    };
    TextInputClass::Custom { active: Box::new(move |_| mk()), error: Box::new(move |_| mk()), hovered: Box::new(move |_| mk()), focused: Box::new(move |_| mk()), disabled: Box::new(move |_| mk()) }
}

pub fn settings_input_style(p: AeroPalette) -> TextInputClass {
    let mk = move |bc: Color| cosmic::widget::text_input::Appearance {
        background: p.input_bg.into(), border_radius: Radius::from(2.0), border_offset: None, border_width: 1.0, border_color: bc,
        label_color: p.text_primary, placeholder_color: p.text_secondary, selected_text_color: if p.is_dark { Color::WHITE } else { Color::BLACK },
        icon_color: None, text_color: Some(p.text_primary), selected_fill: if p.is_dark { p.accent(0.45) } else { rgb8(aero_palette::CONTROL_FOCUS_RING_RGB) },
    };
    let rest = if p.is_dark { Color::from_rgba(1.0, 1.0, 1.0, 0.24) } else { Color::from_rgb8(0xAB, 0xAD, 0xB3) };
    let hover = if p.is_dark { Color::from_rgba(1.0, 1.0, 1.0, 0.42) } else { Color::from_rgb8(0x57, 0x94, 0xBF) };
    let focus = if p.is_dark { p.accent(0.90) } else { Color::from_rgb8(0x3D, 0x7B, 0xAD) };
    let err = Color::from_rgb8(0xC9, 0x3B, 0x3B);
    TextInputClass::Custom {
        active: Box::new(move |_| mk(rest)), error: Box::new(move |_| mk(err)),
        hovered: Box::new(move |_| mk(hover)), focused: Box::new(move |_| mk(focus)),
        disabled: Box::new(move |_| mk(p.divider)),
    }
}

pub fn sidebar_item_style(p: AeroPalette, sel: bool) -> ButtonClass {
    let tc = move |a| Color::from_rgba(p.glass_stops[0].1[0], p.glass_stops[0].1[1], p.glass_stops[0].1[2], a);
    btn_class(move |h, pr| {
        let (bg, bw, bc) = if pr { (vgrad(&[(0.0, tc(0.34)), (1.0, tc(0.20))]), 1.0, Color::from_rgba(1.0, 1.0, 1.0, 0.56)) }
            else if h || sel { (vgrad(&[(0.0, Color::from_rgba(1.0, 1.0, 1.0, 0.28)), (0.45, tc(0.18)), (1.0, Color::from_rgba(1.0, 1.0, 1.0, 0.20))]), 1.0, Color::from_rgba(1.0, 1.0, 1.0, 0.48)) }
            else { (Background::Color(Color::TRANSPARENT), 0.0, Color::TRANSPARENT) };
        btn_style(Some(bg), bc, bw, 3.0, Some(Color::WHITE))
    })
}

pub fn category_item_style(p: AeroPalette, act: bool, kb: bool, grey: bool) -> ButtonClass {
    btn_class(move |h, pr| {
        if grey { return btn_style(Some(Background::Color(Color::TRANSPARENT)), Color::TRANSPARENT, 0.0, 3.0, Some(p.text_disabled)); }
        let emp = act || kb || pr;
        let (bg, bw, bc) = if p.is_dark {
            if emp { (vgrad(&[(0.0, p.accent(0.36)), (0.45, p.accent(0.28)), (1.0, p.accent(0.20))]), 1.0, p.accent(0.78)) }
            else if h { (Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.09)), 1.0, Color::from_rgba(1.0, 1.0, 1.0, 0.20)) }
            else { (Background::Color(Color::TRANSPARENT), 0.0, Color::TRANSPARENT) }
        } else if emp {
            let (s0, s1, s2) = aero_palette::CONTROL_HOVER_STOPS_RGB;
            (vgrad(&[(0.0, rgb8(s0)), (0.45, rgb8(s1)), (1.0, rgb8(s2))]), 1.0, rgb8(aero_palette::CONTROL_HOVER_BORDER_RGB))
        } else if h {
            (vgrad(&[(0.0, Color::from_rgba(1.0, 1.0, 1.0, 0.75)), (0.90, rgb8_rgba(aero_palette::LIST_HOVER_FILL_RGB, 0.85)), (1.0, Color::from_rgba(1.0, 1.0, 1.0, 0.85))]), 1.0, rgb8(aero_palette::LIST_HOVER_BORDER_RGB))
        } else { (Background::Color(Color::TRANSPARENT), 0.0, Color::TRANSPARENT) };
        btn_style(Some(bg), bc, bw, 3.0, Some(p.text_primary))
    })
}

pub fn result_row_style(p: AeroPalette, sel: bool) -> ButtonClass {
    btn_class(move |h, pr| {
        let (bg, bw, bc) = if !(h || sel || pr) { (Background::Color(Color::TRANSPARENT), 0.0, Color::TRANSPARENT) }
            else if p.is_dark { (vgrad(&[(0.0, p.accent(if pr { 0.36 } else { 0.24 })), (1.0, p.accent(if pr { 0.26 } else { 0.16 }))]), 1.0, p.accent(0.65)) }
            else { let h0 = rgb8(aero_palette::CONTROL_HOVER_STOPS_RGB.0); (vgrad(&[(0.0, h0), (0.55, rgb8(aero_palette::LIST_HOVER_FILL_RGB)), (1.0, h0)]), 1.0, rgb8(aero_palette::LIST_HOVER_BORDER_RGB)) };
        btn_style(Some(bg), bc, bw, 3.0, Some(p.text_primary))
    })
}

pub fn power_rail_button_style(p: AeroPalette, d: bool, f: bool) -> ButtonClass { power_btn(p, d, f, Radius::from(5.0), d) }
pub fn power_split_primary_style(p: AeroPalette, f: bool) -> ButtonClass { power_btn(p, true, f, Radius::from([5.0, 0.0, 0.0, 5.0]), true) }
pub fn power_split_chevron_style(p: AeroPalette, f: bool, o: bool) -> ButtonClass { power_btn(p, false, f || o, Radius::from([0.0, 5.0, 5.0, 0.0]), true) }

fn power_btn(p: AeroPalette, dest: bool, foc: bool, rad: Radius, tile: bool) -> ButtonClass {
    let (top, mid) = (p.glass_stops[0].1, p.glass_stops[1].1);
    let tc = |c: [f32; 4], a| Color::from_rgba(c[0], c[1], c[2], a);
    btn_class(move |h, pr| {
        let (bg, bw, bc) = if dest {
            if pr { (vgrad(&[(0.0, Color::from_rgba(0.84, 0.42, 0.36, 0.96)), (0.45, Color::from_rgba(0.50, 0.06, 0.02, 0.98)), (1.0, Color::from_rgba(0.80, 0.28, 0.20, 0.96))]), 1.0, Color::from_rgba(1.0, 0.84, 0.78, 0.90)) }
            else if h || foc { (vgrad(&[(0.0, Color::from_rgba(1.0, 0.74, 0.68, 0.96)), (0.44, Color::from_rgba(0.98, 0.44, 0.34, 0.96)), (0.45, Color::from_rgba(0.84, 0.14, 0.06, 0.98)), (1.0, Color::from_rgba(1.0, 0.56, 0.42, 0.96))]), 1.0, Color::from_rgba(1.0, 0.84, 0.78, 0.88)) }
            else { (vgrad(&[(0.0, Color::from_rgba(0.88, 0.63, 0.59, 0.88)), (0.48, Color::from_rgba(0.81, 0.47, 0.42, 0.90)), (0.50, Color::from_rgba(0.84, 0.31, 0.21, 0.92)), (1.0, Color::from_rgba(0.76, 0.25, 0.16, 0.92))]), 1.0, Color::from_rgba(1.0, 1.0, 1.0, 0.52)) }
        } else if pr { (vgrad(&[(0.0, tc(top, 0.36)), (1.0, tc(mid, 0.46))]), 1.0, Color::from_rgba(1.0, 1.0, 1.0, 0.68)) }
        else if h || foc { (vgrad(&[(0.0, Color::from_rgba(1.0, 1.0, 1.0, 0.30)), (0.45, tc(top, 0.22)), (1.0, tc(top, 0.28))]), 1.0, Color::from_rgba(1.0, 1.0, 1.0, 0.58)) }
        else if tile { (Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.08)), 1.0, Color::from_rgba(1.0, 1.0, 1.0, 0.26)) }
        else { (Background::Color(Color::TRANSPARENT), 0.0, Color::TRANSPARENT) };
        btn_style(Some(bg), bc, bw, rad, Some(Color::WHITE))
    })
}

pub fn settings_pill_btn_style(p: AeroPalette, sel: bool) -> ButtonClass {
    btn_class(move |h, pr| {
        if p.is_dark {
            let (bg, bc) = if pr || sel { (p.accent(0.34), p.accent(0.80)) } else if h { (Color::from_rgba(1.0, 1.0, 1.0, 0.14), Color::from_rgba(1.0, 1.0, 1.0, 0.32)) } else { (Color::from_rgba(1.0, 1.0, 1.0, 0.06), Color::from_rgba(1.0, 1.0, 1.0, 0.20)) };
            return btn_style(Some(Background::Color(bg)), bc, 1.0, 3.0, Some(p.text_primary));
        }
        let (bg, bc) = if pr { let (p0, p1, p2, p3) = aero_palette::CONTROL_PRESSED_STOPS_RGB; (vgrad(&[(0.0, rgb8(p0)), (0.45, rgb8(p1)), (0.50, rgb8(p2)), (1.0, rgb8(p3))]), rgb8(aero_palette::CONTROL_PRESSED_BORDER_RGB)) }
            else if sel || h { let (h0, h1, h2) = aero_palette::CONTROL_HOVER_STOPS_RGB; (vgrad(&[(0.0, rgb8(h0)), (0.45, rgb8(h1)), (1.0, rgb8(h2))]), rgb8(aero_palette::CONTROL_HOVER_BORDER_RGB)) }
            else { let (r0, r1, r2) = aero_palette::CONTROL_REST_STOPS_RGB; (vgrad(&[(0.0, rgb8(r0)), (0.45, rgb8(r1)), (1.0, rgb8(r2))]), rgb8(aero_palette::CONTROL_REST_BORDER_RGB)) };
        btn_style(Some(bg), bc, 1.0, 3.0, Some(rgb8(aero_palette::TEXT_CONTROL_RGB)))
    })
}

pub fn settings_glass_pane_style(p: AeroPalette) -> ContainerClass<'static> {
    let bg = if p.is_dark { vgrad(&[(0.0, Color::from_rgba(0.13, 0.16, 0.20, 0.62)), (1.0, Color::from_rgba(0.09, 0.11, 0.14, 0.70))]) }
        else { vgrad(&[(0.0, Color::from_rgba(1.0, 1.0, 1.0, 0.50)), (0.5, Color::from_rgba(0.95, 0.97, 1.0, 0.56)), (1.0, Color::from_rgba(0.90, 0.94, 0.98, 0.62))]) };
    ui::box_class(Some(bg), p.card_dark_border, 1.0, 4.0)
}
pub fn settings_header_bar_style(p: AeroPalette) -> ContainerClass<'static> {
    ContainerClass::custom(move |_| {
        let (bg, bc, sa) = if p.is_dark { (vgrad(&[(0.0, Color::from_rgba(1.0, 1.0, 1.0, 0.14)), (0.48, Color::from_rgba(1.0, 1.0, 1.0, 0.07)), (0.50, p.accent(0.20)), (1.0, p.accent(0.10))]), Color::from_rgba(1.0, 1.0, 1.0, 0.22), 0.10) }
            else { (vgrad(&[(0.0, Color::from_rgba(1.0, 1.0, 1.0, 0.92)), (0.48, Color::from_rgba(0.93, 0.97, 1.0, 0.80)), (0.50, Color::from_rgba(0.80, 0.89, 0.98, 0.74)), (1.0, Color::from_rgba(0.72, 0.84, 0.96, 0.70))]), Color::from_rgba(0.40, 0.55, 0.72, 0.55), 0.55) };
        container::Style { shadow: Shadow { color: Color::from_rgba(1.0, 1.0, 1.0, sa), offset: Vector::new(0.0, 1.0), blur_radius: 0.0 }, ..box_style(Some(bg), bc, 1.0, 4.0) }
    })
}
pub fn settings_card_style(p: AeroPalette) -> ContainerClass<'static> {
    ContainerClass::custom(move |_| {
        let (bg, bc, sa) = if p.is_dark { (vgrad(&[(0.0, Color::from_rgba(1.0, 1.0, 1.0, 0.07)), (1.0, Color::from_rgba(1.0, 1.0, 1.0, 0.035))]), Color::from_rgba(1.0, 1.0, 1.0, 0.16), 0.08) }
            else { (vgrad(&[(0.0, Color::from_rgba(1.0, 1.0, 1.0, 0.78)), (1.0, Color::from_rgba(0.95, 0.97, 1.0, 0.66))]), Color::from_rgba(0.45, 0.58, 0.72, 0.45), 0.70) };
        container::Style { shadow: Shadow { color: Color::from_rgba(1.0, 1.0, 1.0, sa), offset: Vector::new(0.0, 1.0), blur_radius: 0.0 }, ..box_style(Some(bg), bc, 1.0, 5.0) }
    })
}
pub fn settings_segment_track_style(p: AeroPalette) -> ContainerClass<'static> {
    let (bg, bc) = if p.is_dark { (Color::from_rgba(0.0, 0.0, 0.0, 0.30), Color::from_rgba(1.0, 1.0, 1.0, 0.18)) } else { (Color::from_rgba(0.30, 0.42, 0.56, 0.14), Color::from_rgba(0.40, 0.52, 0.66, 0.50)) };
    ui::box_class(Some(Background::Color(bg)), bc, 1.0, 5.0)
}
pub fn settings_segment_style(p: AeroPalette, sel: bool) -> ButtonClass {
    btn_class(move |h, pr| {
        let bg = if sel { Some(if p.is_dark { Background::Color(p.accent(if pr { 0.62 } else { 0.50 })) } else { vgrad(&[(0.0, Color::from_rgb8(0xF4, 0xFB, 0xFF)), (0.46, Color::from_rgb8(0xCF, 0xEA, 0xFC)), (0.50, Color::from_rgb8(0xA9, 0xD8, 0xF6)), (1.0, Color::from_rgb8(0xC6, 0xE7, 0xFB))]) }) }
            else if pr { Some(Background::Color(if p.is_dark { Color::from_rgba(1.0, 1.0, 1.0, 0.18) } else { Color::from_rgba(0.66, 0.82, 0.95, 0.70) })) }
            else if h { Some(vgrad(&[(0.0, Color::from_rgba(1.0, 1.0, 1.0, if p.is_dark { 0.20 } else { 0.98 })), (1.0, Color::from_rgba(0.86, 0.94, 1.0, if p.is_dark { 0.10 } else { 0.86 }))])) } else { None };
        let bc = if sel { if p.is_dark { p.accent(0.95) } else { Color::from_rgb8(0x2F, 0x7C, 0xB8) } }
            else if h { if p.is_dark { Color::from_rgba(1.0, 1.0, 1.0, 0.36) } else { Color::from_rgba(0.30, 0.55, 0.78, 0.60) } } else { Color::TRANSPARENT };
        let tc = if sel && !p.is_dark { Color::from_rgb8(0x06, 0x2A, 0x4A) } else { p.text_primary };
        ButtonStyle { text_color: Some(tc), ..btn_style(bg, bc, 1.0, 3.0, Some(p.text_primary)) }
    })
}
pub fn settings_bare_btn_style() -> ButtonClass { btn_class(|_, _| btn_style(None, Color::TRANSPARENT, 0.0, 10.0, None)) }
pub fn settings_switch_track_style(p: AeroPalette, on: bool) -> ContainerClass<'static> {
    let (bg, bc) = if on { (vgrad(&[(0.0, Color::from_rgb8(0x2E, 0x7F, 0xBE)), (0.5, Color::from_rgb8(0x4C, 0xA6, 0xDE)), (1.0, Color::from_rgb8(0x7C, 0xC6, 0xF0))]), Color::from_rgb8(0x1F, 0x5F, 0x93)) }
        else if p.is_dark { (vgrad(&[(0.0, Color::from_rgba(0.0, 0.0, 0.0, 0.40)), (1.0, Color::from_rgba(1.0, 1.0, 1.0, 0.12))]), Color::from_rgba(1.0, 1.0, 1.0, 0.34)) }
        else { (vgrad(&[(0.0, Color::from_rgb8(0xC9, 0xD1, 0xD9)), (1.0, Color::from_rgb8(0xEE, 0xF2, 0xF6))]), Color::from_rgb8(0x7E, 0x8A, 0x96)) };
    ui::box_class(Some(bg), bc, 1.0, 10.0)
}
pub fn settings_switch_knob_style(_: AeroPalette) -> ContainerClass<'static> {
    ContainerClass::custom(|_| container::Style {
        shadow: Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.30), offset: Vector::new(0.0, 1.0), blur_radius: 2.0 },
        ..box_style(Some(vgrad(&[(0.0, Color::WHITE), (0.5, Color::from_rgb8(0xF2, 0xF6, 0xFA)), (1.0, Color::from_rgb8(0xD5, 0xDE, 0xE7))])), Color::from_rgba(0.20, 0.28, 0.36, 0.70), 1.0, 7.0)
    })
}

pub fn settings_shortcut_row_style(p: AeroPalette, enabled: bool) -> ContainerClass<'static> {
    let (bg, bc) = if p.is_dark {
        (Color::from_rgba(1.0, 1.0, 1.0, if enabled { 0.06 } else { 0.025 }), Color::from_rgba(1.0, 1.0, 1.0, if enabled { 0.14 } else { 0.08 }))
    } else {
        (Color::from_rgba(1.0, 1.0, 1.0, if enabled { 0.72 } else { 0.42 }), Color::from_rgba(0.42, 0.54, 0.68, if enabled { 0.36 } else { 0.22 }))
    };
    ui::box_class(Some(Background::Color(bg)), bc, 1.0, 4.0)
}
pub fn settings_badge_style(p: AeroPalette) -> ContainerClass<'static> {
    let (bg, bc) = if p.is_dark { (p.accent(0.22), p.accent(0.45)) } else { (Color::from_rgba(0.24, 0.52, 0.78, 0.13), Color::from_rgba(0.24, 0.52, 0.78, 0.35)) };
    ui::box_class(Some(Background::Color(bg)), bc, 1.0, 3.0)
}
pub fn settings_editor_box_style(p: AeroPalette) -> ContainerClass<'static> {
    let (bg, bc) = if p.is_dark { (Color::from_rgba(0.0, 0.0, 0.0, 0.24), p.accent(0.45)) } else { (Color::from_rgba(0.92, 0.96, 1.0, 0.78), Color::from_rgba(0.24, 0.50, 0.74, 0.48)) };
    ui::box_class(Some(Background::Color(bg)), bc, 1.0, 5.0)
}
pub fn settings_icon_btn_style(p: AeroPalette, enabled: bool) -> ButtonClass {
    btn_class(move |h, pr| {
        if !enabled { return btn_style(None, Color::TRANSPARENT, 0.0, 3.0, Some(p.text_disabled)); }
        if p.is_dark {
            let (bg, bc) = if pr { (p.accent(0.40), p.accent(0.80)) } else if h { (Color::from_rgba(1.0, 1.0, 1.0, 0.14), Color::from_rgba(1.0, 1.0, 1.0, 0.30)) } else { (Color::from_rgba(1.0, 1.0, 1.0, 0.05), Color::from_rgba(1.0, 1.0, 1.0, 0.16)) };
            return btn_style(Some(Background::Color(bg)), bc, 1.0, 3.0, Some(p.text_primary));
        }
        let (bg, bc) = if pr { let (p0, p1, p2, p3) = aero_palette::CONTROL_PRESSED_STOPS_RGB; (vgrad(&[(0.0, rgb8(p0)), (0.45, rgb8(p1)), (0.50, rgb8(p2)), (1.0, rgb8(p3))]), rgb8(aero_palette::CONTROL_PRESSED_BORDER_RGB)) }
            else if h { let (h0, h1, h2) = aero_palette::CONTROL_HOVER_STOPS_RGB; (vgrad(&[(0.0, rgb8(h0)), (0.45, rgb8(h1)), (1.0, rgb8(h2))]), rgb8(aero_palette::CONTROL_HOVER_BORDER_RGB)) }
            else { let (r0, r1, r2) = aero_palette::CONTROL_REST_STOPS_RGB; (vgrad(&[(0.0, rgb8(r0)), (0.45, rgb8(r1)), (1.0, rgb8(r2))]), Color::from_rgba(0.44, 0.50, 0.56, 0.55)) };
        btn_style(Some(bg), bc, 1.0, 3.0, Some(rgb8(aero_palette::TEXT_CONTROL_RGB)))
    })
}
pub fn settings_danger_btn_style(p: AeroPalette) -> ButtonClass {
    btn_class(move |h, pr| {
        let (bg, bc, tc) = if pr { (Background::Color(Color::from_rgba(0.82, 0.22, 0.20, 0.36)), Color::from_rgba(0.86, 0.26, 0.24, 0.80), if p.is_dark { Color::WHITE } else { Color::from_rgb8(0x7A, 0x12, 0x12) }) }
            else if h { (Background::Color(Color::from_rgba(0.88, 0.26, 0.24, 0.22)), Color::from_rgba(0.82, 0.24, 0.22, 0.65), if p.is_dark { Color::from_rgb8(0xFF, 0xB8, 0xB4) } else { Color::from_rgb8(0x8A, 0x16, 0x16) }) }
            else { (Background::Color(Color::TRANSPARENT), Color::TRANSPARENT, p.text_secondary) };
        btn_style(Some(bg), bc, if h || pr { 1.0 } else { 0.0 }, 3.0, Some(tc))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn procedural_corner_glow_is_horizontally_symmetric_and_respects_corner_mask() {
        let (w, h) = (64u32, 32u32);
        let (l, r) = build_procedural_corner_glow_rgba(w, h, 7.0);
        let (li, ri) = (((6 * w + 10) * 4) as usize, ((6 * w + (w - 11)) * 4) as usize);
        assert_eq!((l.len(), r.len(), l[3], r[((w - 1) * 4 + 3) as usize], l[((6 * w + w - 1) * 4 + 3) as usize], l[(((h - 1) * w + 10) * 4 + 3) as usize]), ((w * h * 4) as usize, (w * h * 4) as usize, 0, 0, 0, 0));
        assert!(l[li + 3] > 80 && l[li..li + 4] == r[ri..ri + 4]);
    }
    #[test] fn corner_glow_opacity_matches_62_percent_intensity_target() {
        let (l, d) = (corner_glow_opacity(false), corner_glow_opacity(true));
        assert!((l - 0.62 * 0.80).abs() < 1e-5 && d > 0.35 && d < l);
    }
}
