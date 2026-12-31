// SPDX-License-Identifier: GPL-3.0-only
use std::time::Duration;
use aero_common::color::{SKY_GLASS_PRESET, aero_palette};
use aero_common::dwm::glass_overlay_stops;
use aero_common::prelude::*;
use aero_common::ui::{box_style, btn_class, btn_style, rgb8, vgrad};
use cosmic::iced::Vector;
use cosmic::theme::TextInput as TextInputClass;
use cosmic::widget::button::Style as ButtonStyle;
use crate::app::Message;

pub const COGWHEEL_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M6.8 1.4h2.4l.4 1.8a5.1 5.1 0 0 1 1.2.5l1.6-1 1.7 1.7-1 1.6c.2.4.4.8.5 1.2l1.8.4v2.4l-1.8.4c-.1.4-.3.8-.5 1.2l1 1.6-1.7 1.7-1.6-1c-.4.2-.8.4-1.2.5l-.4 1.8H6.8l-.4-1.8a5.1 5.1 0 0 1-1.2-.5l-1.6 1-1.7-1.7 1-1.6a5.1 5.1 0 0 1-.5-1.2L.6 9.2V6.8l1.8-.4c.1-.4.3-.8.5-1.2l-1-1.6 1.7-1.7 1.6 1c.4-.2.8-.4 1.2-.5l.4-1.8ZM8 5.4a2.6 2.6 0 1 0 0 5.2 2.6 2.6 0 0 0 0-5.2Z" fill="#eef5fc" fill-rule="evenodd" stroke="#18222c" stroke-opacity="0.45" stroke-width="0.65" stroke-linejoin="round"/></svg>"##;
/// Symbolic search glyph colored from the live COSMIC accent via `Svg::custom`.
pub const SEARCH_GLASS_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><circle cx="10" cy="6.5" r="4" fill="#ffffff" fill-opacity="0.24" stroke="#ffffff" stroke-width="1.6"/><path d="M7 9.5L2.5 14" stroke="#ffffff" stroke-width="2" stroke-linecap="round"/></svg>"##;

#[derive(Debug, Clone, Copy)]
pub struct AeroPalette {
    pub is_dark: bool, pub glass_stops: [(f32, [f32; 4]); 3], pub accent_rgb: [f32; 3],
    pub col2_bg: Color, pub col3_bg: Color, pub search_well_bg: Color, pub input_bg: Color,
    pub input_border_rest: Color, pub input_border_focus: Color, pub divider: Color,
    pub text_primary: Color, pub text_secondary: Color, pub text_disabled: Color,
    pub heading: Color, pub destructive: Color,
    pub hover_bg: Color, pub selected_bg: Color, pub pressed_bg: Color, pub hover_border: Color,
    pub card_dark_border: Color, pub card_white_halo: Color,
    pub radius_xs: f32, pub radius_s: f32, pub radius_m: f32,
}
impl AeroPalette {
    pub fn resolve(is_dark: bool, glass_accent: Option<[f32; 3]>) -> Self {
        let pc = PopupColors::for_mode(is_dark);
        let ar = glass_accent.unwrap_or_else(|| SKY_GLASS_PRESET.rgb_f32());
        let gs = glass_overlay_stops(glass_accent);
        let (h_str, s_str, p_str, hb_str, fb_str) = if is_dark {
            (0.16, 0.28, 0.38, 0.55, 0.85)
        } else {
            (0.14, 0.24, 0.36, 0.45, 0.80)
        };
        Self {
            is_dark, glass_stops: gs, accent_rgb: ar,
            col2_bg: pc.card_bg,
            col3_bg: pc.bg,
            search_well_bg: pc.card_bg,
            input_bg: pc.bg,
            input_border_rest: pc.border,
            input_border_focus: accent_shade(pc.bg, ar, fb_str, 1.0),
            divider: pc.divider,
            text_primary: pc.text,
            text_secondary: pc.text_muted,
            text_disabled: pc.text_muted,
            heading: pc.heading,
            destructive: pc.destructive,
            hover_bg: accent_shade(pc.bg, ar, h_str, 1.0),
            selected_bg: accent_shade(pc.bg, ar, s_str, 1.0),
            pressed_bg: accent_shade(pc.bg, ar, p_str, 1.0),
            hover_border: accent_shade(pc.bg, ar, hb_str, 1.0),
            card_dark_border: Color::from_rgba(0.0, 0.0, 0.0, if is_dark { 0.56 } else { 0.27 }),
            card_white_halo: Color::from_rgba(1.0, 1.0, 1.0, if is_dark { 0.16 } else { AERO_BEVEL_WHITE_ALPHA }),
            radius_xs: pc.radius_xs,
            radius_s: pc.radius_s,
            radius_m: pc.radius_m,
        }
    }
    fn shade(self, surface: Color, strength: f32, alpha: f32) -> Color {
        accent_shade(surface, self.accent_rgb, strength, alpha)
    }
}

pub fn aero_tooltip<'a>(content: impl Into<Element<'a, Message>>, tip: impl Into<String>, pos: widget::tooltip::Position, p: AeroPalette) -> Element<'a, Message> {
    let tip = tip.into();
    if tip.trim().is_empty() { return content.into(); }
    widget::tooltip(content, container(ui::txt(tip, 11.0, p.text_primary, false)).max_width(300.0).padding([2, 4]), pos)
        .delay(Duration::from_millis(320)).gap(6).padding(5).snap_within_viewport(true)
        .class(ContainerClass::custom(move |_| {
            let bg = vgrad(&[(0.0, p.col3_bg), (1.0, p.col2_bg)]);
            let sh = if p.is_dark {
                Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.48), offset: Vector::new(0.0, 3.0), blur_radius: 8.0 }
            } else {
                Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.30), offset: Vector::new(2.0, 3.0), blur_radius: 6.0 }
            };
            container::Style { shadow: sh, ..box_style(Some(bg), p.divider, 1.0, p.radius_s) }
        })).into()
}

pub fn glass_shadow_label(label: impl Into<String>, size: f32, semibold: bool) -> Element<'static, Message> { ui::shadow_txt1(label.into(), size, semibold, (1.0, 1.0), 0.72, false) }
pub fn glass_etched_separator() -> Element<'static, Message> { column::with_children(vec![ui::hline(Color::from_rgba(0.0, 0.0, 0.0, 0.30)), ui::hline(Color::from_rgba(1.0, 1.0, 1.0, 0.14))]).spacing(0).into() }

pub fn search_input_style(p: AeroPalette) -> TextInputClass {
    let mk = move || cosmic::widget::text_input::Appearance {
        background: p.input_bg.into(), border_radius: Radius::from(0.0), border_offset: None, border_width: 0.0, border_color: Color::TRANSPARENT,
        label_color: p.text_primary, placeholder_color: p.text_secondary, selected_text_color: p.text_primary,
        icon_color: None, text_color: Some(p.text_primary), selected_fill: p.selected_bg,
    };
    TextInputClass::Custom { active: Box::new(move |_| mk()), error: Box::new(move |_| mk()), hovered: Box::new(move |_| mk()), focused: Box::new(move |_| mk()), disabled: Box::new(move |_| mk()) }
}

pub fn settings_input_style(p: AeroPalette) -> TextInputClass {
    let mk = move |bc: Color| cosmic::widget::text_input::Appearance {
        background: p.input_bg.into(), border_radius: Radius::from(p.radius_xs), border_offset: None, border_width: 1.0, border_color: bc,
        label_color: p.text_primary, placeholder_color: p.text_secondary, selected_text_color: p.text_primary,
        icon_color: None, text_color: Some(p.text_primary), selected_fill: p.selected_bg,
    };
    let rest = p.input_border_rest;
    let hover = p.hover_border;
    let focus = p.input_border_focus;
    let err = p.destructive;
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
        btn_style(Some(bg), bc, bw, p.radius_s, Some(Color::WHITE))
    })
}

pub fn category_item_style(p: AeroPalette, act: bool, kb: bool, grey: bool) -> ButtonClass {
    btn_class(move |h, pr| {
        if grey { return btn_style(Some(Background::Color(Color::TRANSPARENT)), Color::TRANSPARENT, 0.0, p.radius_s, Some(p.text_disabled)); }
        let emp = act || kb || pr;
        let (bg, bw, bc) = if emp {
            let top = if p.is_dark { p.shade(p.col2_bg, 0.36, 1.0) } else { p.shade(p.col3_bg, 0.14, 1.0) };
            let mid = if p.is_dark { p.shade(p.col2_bg, 0.28, 1.0) } else { p.shade(p.col3_bg, 0.28, 1.0) };
            let bot = if p.is_dark { p.shade(p.col2_bg, 0.20, 1.0) } else { p.shade(p.col3_bg, 0.38, 1.0) };
            (vgrad(&[(0.0, top), (0.45, mid), (1.0, bot)]), 1.0, p.input_border_focus)
        } else if h {
            let top = mix_color(p.hover_bg, p.col3_bg, if p.is_dark { 0.15 } else { 0.45 }, 1.0);
            (vgrad(&[(0.0, top), (0.90, p.hover_bg), (1.0, top)]), 1.0, p.hover_border)
        } else { (Background::Color(Color::TRANSPARENT), 0.0, Color::TRANSPARENT) };
        btn_style(Some(bg), bc, bw, p.radius_s, Some(p.text_primary))
    })
}

pub fn result_row_style(p: AeroPalette, sel: bool) -> ButtonClass {
    btn_class(move |h, pr| {
        let (bg, bw, bc) = if !(h || sel || pr) { (Background::Color(Color::TRANSPARENT), 0.0, Color::TRANSPARENT) }
            else if pr { (Background::Color(p.pressed_bg), 1.0, p.input_border_focus) }
            else {
                let fill = if sel { p.selected_bg } else { p.hover_bg };
                let top = mix_color(fill, p.col3_bg, if p.is_dark { 0.15 } else { 0.35 }, 1.0);
                (vgrad(&[(0.0, top), (0.55, fill), (1.0, top)]), 1.0, p.hover_border)
            };
        btn_style(Some(bg), bc, bw, p.radius_s, Some(p.text_primary))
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

fn control_btn(p: AeroPalette, h: bool, pr: bool) -> ButtonStyle {
    let (bg, bc) = if pr {
        let bg = if p.is_dark { Background::Color(p.pressed_bg) } else {
            vgrad(&[(0.0, p.shade(p.col3_bg, 0.18, 1.0)), (0.45, p.shade(p.col3_bg, 0.32, 1.0)), (0.50, p.shade(p.col3_bg, 0.44, 1.0)), (1.0, p.shade(p.col3_bg, 0.58, 1.0))])
        };
        (bg, p.input_border_focus)
    } else if h {
        let bg = if p.is_dark { Background::Color(p.hover_bg) } else {
            vgrad(&[(0.0, p.shade(p.col3_bg, 0.10, 1.0)), (0.45, p.shade(p.col3_bg, 0.24, 1.0)), (1.0, p.shade(p.col3_bg, 0.34, 1.0))])
        };
        (bg, p.hover_border)
    } else if p.is_dark {
        (Background::Color(p.col2_bg), p.divider)
    } else {
        let (r0, r1, r2) = aero_palette::CONTROL_REST_STOPS_RGB;
        (vgrad(&[(0.0, rgb8(r0)), (0.45, rgb8(r1)), (1.0, rgb8(r2))]), rgb8(aero_palette::CONTROL_REST_BORDER_RGB))
    };
    btn_style(Some(bg), bc, 1.0, p.radius_s, Some(p.text_primary))
}

pub fn settings_pill_btn_style(p: AeroPalette, sel: bool) -> ButtonClass {
    btn_class(move |h, pr| control_btn(p, sel || h, pr))
}

pub fn settings_glass_pane_style(p: AeroPalette) -> ContainerClass<'static> {
    let top = Color::from_rgba(p.col3_bg.r, p.col3_bg.g, p.col3_bg.b, if p.is_dark { 0.86 } else { 0.62 });
    let bot = Color::from_rgba(p.col2_bg.r, p.col2_bg.g, p.col2_bg.b, if p.is_dark { 0.92 } else { 0.72 });
    ui::box_class(Some(vgrad(&[(0.0, top), (1.0, bot)])), p.card_dark_border, 1.0, p.radius_s + 1.0)
}
pub fn settings_header_bar_style(p: AeroPalette) -> ContainerClass<'static> {
    ContainerClass::custom(move |_| {
        let bg = vgrad(&[
            (0.0, Color::from_rgba(p.col3_bg.r, p.col3_bg.g, p.col3_bg.b, if p.is_dark { 0.92 } else { 0.94 })),
            (0.48, Color::from_rgba(p.col2_bg.r, p.col2_bg.g, p.col2_bg.b, if p.is_dark { 0.88 } else { 0.86 })),
            (1.0, p.shade(p.col2_bg, if p.is_dark { 0.14 } else { 0.10 }, if p.is_dark { 0.88 } else { 0.80 })),
        ]);
        let sa = if p.is_dark { 0.10 } else { 0.55 };
        container::Style { shadow: Shadow { color: Color::from_rgba(1.0, 1.0, 1.0, sa), offset: Vector::new(0.0, 1.0), blur_radius: 0.0 }, ..box_style(Some(bg), p.divider, 1.0, p.radius_s + 1.0) }
    })
}
pub fn settings_card_style(p: AeroPalette) -> ContainerClass<'static> {
    ContainerClass::custom(move |_| {
        let bg = vgrad(&[
            (0.0, Color::from_rgba(p.col3_bg.r, p.col3_bg.g, p.col3_bg.b, if p.is_dark { 0.84 } else { 0.86 })),
            (1.0, Color::from_rgba(p.col2_bg.r, p.col2_bg.g, p.col2_bg.b, if p.is_dark { 0.78 } else { 0.74 })),
        ]);
        let sa = if p.is_dark { 0.08 } else { 0.70 };
        container::Style { shadow: Shadow { color: Color::from_rgba(1.0, 1.0, 1.0, sa), offset: Vector::new(0.0, 1.0), blur_radius: 0.0 }, ..box_style(Some(bg), p.divider, 1.0, p.radius_m - 1.0) }
    })
}
pub fn settings_segment_track_style(p: AeroPalette) -> ContainerClass<'static> {
    let bg = Color::from_rgba(p.col2_bg.r, p.col2_bg.g, p.col2_bg.b, if p.is_dark { 0.90 } else { 0.80 });
    ui::box_class(Some(Background::Color(bg)), p.divider, 1.0, p.radius_m - 1.0)
}
pub fn settings_segment_style(p: AeroPalette, sel: bool) -> ButtonClass {
    btn_class(move |h, pr| {
        let bg = if sel {
            Some(if p.is_dark {
                Background::Color(if pr { p.pressed_bg } else { p.selected_bg })
            } else {
                vgrad(&[(0.0, p.shade(p.col3_bg, 0.10, 1.0)), (0.46, p.shade(p.col3_bg, 0.24, 1.0)), (0.50, p.shade(p.col3_bg, 0.36, 1.0)), (1.0, p.shade(p.col3_bg, 0.26, 1.0))])
            })
        } else if pr { Some(Background::Color(p.pressed_bg)) }
        else if h { Some(Background::Color(p.hover_bg)) } else { None };
        let bc = if sel { p.input_border_focus } else if h { p.hover_border } else { Color::TRANSPARENT };
        btn_style(bg, bc, 1.0, p.radius_s, Some(p.text_primary))
    })
}
pub fn settings_bare_btn_style() -> ButtonClass { btn_class(|_, _| btn_style(None, Color::TRANSPARENT, 0.0, 10.0, None)) }
pub fn settings_switch_track_style(p: AeroPalette, on: bool) -> ContainerClass<'static> {
    let (bg, bc) = if on {
        (vgrad(&[(0.0, p.shade(p.col3_bg, 0.85, 1.0)), (0.5, p.shade(p.col3_bg, 0.72, 1.0)), (1.0, p.shade(p.col3_bg, 0.55, 1.0))]), p.input_border_focus)
    } else {
        (vgrad(&[(0.0, p.col2_bg), (1.0, p.col3_bg)]), p.divider)
    };
    ui::box_class(Some(bg), bc, 1.0, 10.0)
}
pub fn settings_switch_knob_style(p: AeroPalette) -> ContainerClass<'static> {
    ContainerClass::custom(move |_| container::Style {
        shadow: Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.30), offset: Vector::new(0.0, 1.0), blur_radius: 2.0 },
        ..box_style(Some(vgrad(&[(0.0, Color::WHITE), (1.0, mix_color(Color::WHITE, p.divider, 0.45, 1.0))])), p.divider, 1.0, 7.0)
    })
}

pub fn settings_shortcut_row_style(p: AeroPalette, enabled: bool) -> ContainerClass<'static> {
    let bg = Color::from_rgba(p.col3_bg.r, p.col3_bg.g, p.col3_bg.b, if enabled { 0.82 } else { 0.45 });
    let bc = Color::from_rgba(p.divider.r, p.divider.g, p.divider.b, if enabled { 0.90 } else { 0.45 });
    ui::box_class(Some(Background::Color(bg)), bc, 1.0, p.radius_s + 1.0)
}
pub fn settings_badge_style(p: AeroPalette) -> ContainerClass<'static> {
    ui::box_class(Some(Background::Color(p.hover_bg)), p.hover_border, 1.0, p.radius_s)
}
pub fn settings_editor_box_style(p: AeroPalette) -> ContainerClass<'static> {
    let bg = Color::from_rgba(p.col2_bg.r, p.col2_bg.g, p.col2_bg.b, 0.92);
    ui::box_class(Some(Background::Color(bg)), p.hover_border, 1.0, p.radius_m - 1.0)
}
pub fn settings_icon_btn_style(p: AeroPalette, enabled: bool) -> ButtonClass {
    btn_class(move |h, pr| {
        if !enabled { return btn_style(None, Color::TRANSPARENT, 0.0, p.radius_s, Some(p.text_disabled)); }
        control_btn(p, h, pr)
    })
}
pub fn settings_danger_btn_style(p: AeroPalette) -> ButtonClass {
    btn_class(move |h, pr| {
        let (bg, bc, tc) = if pr {
            (Background::Color(mix_color(p.col3_bg, p.destructive, 0.36, 1.0)), p.destructive, p.text_primary)
        } else if h {
            (Background::Color(mix_color(p.col3_bg, p.destructive, 0.20, 1.0)), mix_color(p.col3_bg, p.destructive, 0.70, 1.0), p.destructive)
        } else {
            (Background::Color(Color::TRANSPARENT), Color::TRANSPARENT, p.text_secondary)
        };
        btn_style(Some(bg), bc, if h || pr { 1.0 } else { 0.0 }, p.radius_s, Some(tc))
    })
}
