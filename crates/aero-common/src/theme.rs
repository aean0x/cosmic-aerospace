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

use crate::ui;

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

/// Unified popup/applet surface colors derived directly from a live
/// `cosmic::cosmic_theme::Theme`. Reads `c.background(true)` (`transparent_background`
/// in `CosmicTheme/v2`), the same container slot stock COSMIC applets paint via
/// `cosmic::applet::popup_container`.
#[derive(Debug, Clone, Copy)]
pub struct PopupColors {
    pub is_dark: bool,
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
    pub hover_bg: Color,
    pub pressed_bg: Color,
    pub hover_border: Color,
}

impl PopupColors {
    pub fn from_cosmic(c: &cosmic::cosmic_theme::Theme) -> Self {
        let bg_c = c.background(true);
        let prim_c = c.primary(true);
        let bg = Color::from(bg_c.base);
        let divider = Color::from(bg_c.divider);
        let text = Color::from(bg_c.on);
        let text_muted = Color::from_rgba(
            text.r,
            text.g,
            text.b,
            if c.is_dark { 0.65 } else { 0.58 },
        );
        let accent = Color::from(c.accent_color());
        let heading = if c.is_dark {
            Color::from_rgba(
                (accent.r + 0.24).min(1.0),
                (accent.g + 0.24).min(1.0),
                (accent.b + 0.24).min(1.0),
                1.0,
            )
        } else {
            ui::rgb8(crate::color::aero_palette::AERO_NAVY_HEADING_RGB)
        };
        let link = if c.is_dark { heading } else { accent };
        let link_hover = Color::from_rgba(
            (link.r + 0.16).min(1.0),
            (link.g + 0.16).min(1.0),
            (link.b + 0.16).min(1.0),
            1.0,
        );
        Self {
            is_dark: c.is_dark,
            bg,
            border: divider,
            divider,
            text,
            text_muted,
            heading,
            link,
            link_hover,
            card_bg: Color::from(prim_c.base),
            card_border: Color::from(prim_c.divider),
            hover_bg: Color::from(bg_c.component.hover),
            pressed_bg: Color::from(bg_c.component.pressed),
            hover_border: Color::from(bg_c.component.border),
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

pub fn popup_card_class(radius: f32) -> ContainerClass<'static> {
    popup_card_class_with_shadow(radius, None)
}

pub fn popup_card_class_with_shadow(radius: f32, shadow_blur: Option<f32>) -> ContainerClass<'static> {
    ContainerClass::custom(move |t| {
        let p = PopupColors::from_theme(t);
        container::Style {
            background: Some(Background::Color(p.bg)),
            text_color: Some(p.text),
            icon_color: Some(p.text),
            border: Border { color: p.border, width: 1.0, radius: radius.into() },
            shadow: shadow_blur.map_or_else(Shadow::default, |blur_radius| Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, if p.is_dark { 0.56 } else { 0.42 }),
                offset: Vector::new(0.0, 4.0),
                blur_radius,
            }),
            snap: true,
        }
    })
}

pub fn inner_card_class(radius: f32) -> ContainerClass<'static> {
    ContainerClass::custom(move |t| {
        let p = PopupColors::from_theme(t);
        container::Style {
            background: Some(Background::Color(p.card_bg)),
            text_color: Some(p.text),
            icon_color: Some(p.text),
            border: Border { color: p.card_border, width: 1.0, radius: radius.into() },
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

pub fn popup_row_btn_class(radius: f32) -> ButtonClass {
    ButtonClass::Custom {
        active: Box::new(move |_, t| {
            let p = PopupColors::from_theme(t);
            ui::btn_style(None, Color::TRANSPARENT, 0.0, radius, Some(p.text))
        }),
        disabled: Box::new(move |t| {
            let p = PopupColors::from_theme(t);
            ui::btn_style(None, Color::TRANSPARENT, 0.0, radius, Some(p.text_muted))
        }),
        hovered: Box::new(move |_, t| {
            let p = PopupColors::from_theme(t);
            ui::btn_style(Some(Background::Color(p.hover_bg)), p.hover_border, 1.0, radius, Some(p.text))
        }),
        pressed: Box::new(move |_, t| {
            let p = PopupColors::from_theme(t);
            ui::btn_style(Some(Background::Color(p.pressed_bg)), p.hover_border, 1.0, radius, Some(p.text))
        }),
    }
}

pub fn popup_action_btn_class(active_state: bool, radius: f32) -> ButtonClass {
    ButtonClass::Custom {
        active: Box::new(move |_, t| {
            let p = PopupColors::from_theme(t);
            let fg = if active_state { p.link } else { p.text_muted };
            ui::btn_style(None, Color::TRANSPARENT, 0.0, radius, Some(fg))
        }),
        disabled: Box::new(move |t| {
            let p = PopupColors::from_theme(t);
            ui::btn_style(None, Color::TRANSPARENT, 0.0, radius, Some(p.text_muted))
        }),
        hovered: Box::new(move |_, t| {
            let p = PopupColors::from_theme(t);
            let fg = if active_state { p.link_hover } else { p.text };
            ui::btn_style(Some(Background::Color(p.hover_bg)), p.hover_border, 1.0, radius, Some(fg))
        }),
        pressed: Box::new(move |_, t| {
            let p = PopupColors::from_theme(t);
            ui::btn_style(Some(Background::Color(p.pressed_bg)), p.hover_border, 1.0, radius, Some(p.text))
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
    }
}
