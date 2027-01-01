// SPDX-License-Identifier: GPL-3.0-only
//! Shared live COSMIC theme mode and unified popup/menu surface palette.
//!
//! Single source of truth across all Aero applets (`aero-clock`, `aero-clipboard`,
//! `aero-tasks`, `aero-workspaces`, `aero-alttab`, `aero-start`) so toggling
//! COSMIC Light/Dark flips every applet, menu, and Start menu together and matches
//! stock COSMIC applets (`cosmic::applet::popup_container`).

use cosmic::Element;
use cosmic::iced::{Background, Border, Color, Length, Shadow, Vector};
use cosmic::theme::{Button as ButtonClass, Container as ContainerClass};
use cosmic::widget::{self, container};
use crate::{dwm, ui};

/// Win7 Aero glass outer dark hairline alpha (matches `cosmic-comp` and `cosmic-panel`).
pub const AERO_BEVEL_DARK_ALPHA: f32 = 0.62;
/// Win7 Aero glass inner white bevel alpha (shared across glass frames, thumbnails, and show-desktop).
pub const AERO_BEVEL_WHITE_ALPHA: f32 = 0.36;
/// Win7 Superbar task-button outer border dark alpha.
pub const AERO_PANEL_OUTER_BORDER_ALPHA: f32 = 0.58;
/// Default outer corner radius (logical px) for Aero glass popups and cards.
/// Same value as cosmic-comp `AERO_POPUP_DEFAULT_RADIUS` (`[7; 4]`).
pub const AERO_POPUP_DEFAULT_RADIUS: f32 = 7.0;

/// Loads the live COSMIC system theme without pinning `prefer_dark`, so
/// `libcosmic` keeps delivering live `SystemThemeModeChange` updates.
pub fn live_system_theme() -> cosmic::Theme {
    cosmic::theme::system_preference()
}

/// Returns a startup command that syncs an applet's active theme to the live
/// COSMIC system preference (clearing any panel-inherited `prefer_dark` override).
pub fn sync_live_theme_task<M: Send + 'static>() -> cosmic::app::Task<M> {
    cosmic::command::set_theme(live_system_theme())
}

/// Returns the live COSMIC Light/Dark mode flag from the active theme.
pub fn is_active_dark() -> bool {
    cosmic::theme::active().cosmic().is_dark
}

/// Unified popup/applet surface colors and live radii derived directly from
/// `cosmic::cosmic_theme::Theme`. Neutral surfaces, dividers, and text stay on the
/// theme's own neutrals (`background(true)`, `primary(true)`, `secondary(true)`),
/// while accent-bearing states (hover, selection, press, focus) inherit from the
/// live COSMIC accent via `dwm::accent_shade`.
#[derive(Debug, Clone, Copy)]
pub struct PopupColors {
    pub is_dark: bool,
    pub accent_rgb: [f32; 3],
    pub accent: Color,
    pub destructive: Color,
    pub warning: Color,
    pub bg: Color,
    pub border: Color,
    pub divider: Color,
    pub text: Color,
    pub text_muted: Color,
    pub heading: Color,
    pub link: Color,
    pub link_hover: Color,
    pub card_bg: Color,
    pub card_border: Color,
    pub secondary_bg: Color,
    pub hover_bg: Color,
    pub selected_bg: Color,
    pub pressed_bg: Color,
    pub hover_border: Color,
    pub focus_border: Color,
    pub radius_xs: f32,
    pub radius_s: f32,
    pub radius_m: f32,
}

impl PopupColors {
    pub fn from_cosmic(c: &cosmic::cosmic_theme::Theme) -> Self {
        let bg_c = c.background(true);
        let prim_c = c.primary(true);
        let sec_c = c.secondary(true);
        let bg = Color::from(bg_c.base);
        let divider = Color::from(bg_c.divider);
        let text = Color::from(bg_c.on);
        let text_muted = Color::from(bg_c.component.on_disabled);
        let accent_rgb = dwm::system_accent_rgb(c);
        let accent = Color::from(c.accent_color());
        let link = Color::from(c.link_button.on);
        let link_hover = Color::from(c.accent.hover);
        let (h_str, s_str, p_str, hb_str, fb_str) = if c.is_dark {
            (0.16, 0.28, 0.38, 0.55, 0.85)
        } else {
            (0.14, 0.24, 0.36, 0.45, 0.80)
        };
        Self {
            is_dark: c.is_dark,
            accent_rgb,
            accent,
            destructive: Color::from(c.destructive_color()),
            warning: Color::from(c.warning_color()),
            bg,
            border: divider,
            divider,
            text,
            text_muted,
            heading: link,
            link,
            link_hover,
            card_bg: Color::from(prim_c.base),
            card_border: Color::from(prim_c.divider),
            secondary_bg: Color::from(sec_c.base),
            hover_bg: dwm::accent_shade(bg, accent_rgb, h_str, 1.0),
            selected_bg: dwm::accent_shade(bg, accent_rgb, s_str, 1.0),
            pressed_bg: dwm::accent_shade(bg, accent_rgb, p_str, 1.0),
            hover_border: dwm::accent_shade(bg, accent_rgb, hb_str, 1.0),
            focus_border: dwm::accent_shade(bg, accent_rgb, fb_str, 1.0),
            radius_xs: c.corner_radii.radius_xs[0],
            radius_s: c.corner_radii.radius_s[0],
            radius_m: c.corner_radii.radius_m[0],
        }
    }

    pub fn from_theme(t: &cosmic::Theme) -> Self {
        Self::from_cosmic(t.cosmic())
    }

    /// Resolves popup colors from the live active COSMIC theme.
    pub fn active() -> Self {
        Self::from_theme(&cosmic::theme::active())
    }

    /// Resolves popup colors matching `is_dark`, preferring the live active theme
    /// when its polarity matches and falling back to the corresponding system theme.
    pub fn for_mode(is_dark: bool) -> Self {
        let active = cosmic::theme::active();
        if active.cosmic().is_dark == is_dark {
            Self::from_theme(&active)
        } else if is_dark {
            Self::from_theme(&cosmic::theme::system_dark())
        } else {
            Self::from_theme(&cosmic::theme::system_light())
        }
    }
}

pub fn popup_card_class() -> ContainerClass<'static> {
    popup_card_class_with_shadow(None)
}

pub fn popup_card_class_with_shadow(shadow_blur: Option<f32>) -> ContainerClass<'static> {
    ContainerClass::custom(move |t| {
        let p = PopupColors::from_theme(t);
        container::Style {
            background: Some(Background::Color(p.bg)),
            text_color: Some(p.text),
            icon_color: Some(p.text),
            border: Border { color: p.border, width: 1.0, radius: p.radius_m.into() },
            shadow: shadow_blur.map_or_else(Shadow::default, |blur_radius| Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, if p.is_dark { 0.56 } else { 0.42 }),
                offset: Vector::new(0.0, 4.0),
                blur_radius,
            }),
            snap: true,
        }
    })
}

pub fn inner_card_class() -> ContainerClass<'static> {
    ContainerClass::custom(|t| {
        let p = PopupColors::from_theme(t);
        container::Style {
            background: Some(Background::Color(p.card_bg)),
            text_color: Some(p.text),
            icon_color: Some(p.text),
            border: Border { color: p.card_border, width: 1.0, radius: p.radius_s.into() },
            ..Default::default()
        }
    })
}

pub fn theme_hline<'a, M: 'a>() -> Element<'a, M> {
    container(widget::space::horizontal().width(Length::Fill))
        .width(Length::Fill)
        .height(Length::Fixed(1.0))
        .class(ContainerClass::custom(|t| container::Style {
            background: Some(Background::Color(PopupColors::from_theme(t).divider)),
            ..Default::default()
        }))
        .into()
}

pub fn popup_row_btn_class() -> ButtonClass {
    ButtonClass::Custom {
        active: Box::new(|_, t| {
            let p = PopupColors::from_theme(t);
            ui::btn_style(None, Color::TRANSPARENT, 0.0, p.radius_s, Some(p.text))
        }),
        disabled: Box::new(|t| {
            let p = PopupColors::from_theme(t);
            ui::btn_style(None, Color::TRANSPARENT, 0.0, p.radius_s, Some(p.text_muted))
        }),
        hovered: Box::new(|_, t| {
            let p = PopupColors::from_theme(t);
            ui::btn_style(Some(Background::Color(p.hover_bg)), p.hover_border, 1.0, p.radius_s, Some(p.text))
        }),
        pressed: Box::new(|_, t| {
            let p = PopupColors::from_theme(t);
            ui::btn_style(Some(Background::Color(p.pressed_bg)), p.hover_border, 1.0, p.radius_s, Some(p.text))
        }),
    }
}

pub fn popup_action_btn_class(active_state: bool) -> ButtonClass {
    ButtonClass::Custom {
        active: Box::new(move |_, t| {
            let p = PopupColors::from_theme(t);
            let fg = if active_state { p.link } else { p.text_muted };
            ui::btn_style(None, Color::TRANSPARENT, 0.0, p.radius_s, Some(fg))
        }),
        disabled: Box::new(|t| {
            let p = PopupColors::from_theme(t);
            ui::btn_style(None, Color::TRANSPARENT, 0.0, p.radius_s, Some(p.text_muted))
        }),
        hovered: Box::new(move |_, t| {
            let p = PopupColors::from_theme(t);
            let fg = if active_state { p.link_hover } else { p.text };
            ui::btn_style(Some(Background::Color(p.hover_bg)), p.hover_border, 1.0, p.radius_s, Some(fg))
        }),
        pressed: Box::new(|_, t| {
            let p = PopupColors::from_theme(t);
            ui::btn_style(Some(Background::Color(p.pressed_bg)), p.hover_border, 1.0, p.radius_s, Some(p.text))
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn popup_colors_follow_light_and_dark_theme_polarity() {
        let light = PopupColors::from_theme(&cosmic::Theme::light());
        let dark = PopupColors::from_theme(&cosmic::Theme::dark());
        assert!(!light.is_dark);
        assert!(dark.is_dark);
        let luma = |c: Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
        assert!(luma(light.bg) > luma(dark.bg), "light popup bg must be brighter than dark");
        assert!(luma(dark.text) > luma(light.text), "dark popup text must be brighter than light");
        assert_ne!(light.hover_bg, light.bg, "hover state carries accent tint");
        assert_ne!(dark.hover_bg, dark.bg, "dark hover state carries accent tint");
    }
}
