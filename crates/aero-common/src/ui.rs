// SPDX-License-Identifier: GPL-3.0-only
use std::borrow::Cow;
use std::collections::HashMap;
use std::f32::consts::PI;
use std::hash::Hash;
use std::sync::{LazyLock, Mutex};

use cosmic::Element;
use cosmic::cctk::sctk::reexports::protocols::xdg::shell::client::xdg_positioner::{Anchor, ConstraintAdjustment, Gravity};
use cosmic::iced::alignment::{Horizontal, Vertical};
use cosmic::iced::border::Radius;
use cosmic::iced::core::text::{Ellipsize, EllipsizeHeightLimit, Wrapping};
use cosmic::iced::gradient::{ColorStop, Linear};
use cosmic::iced::platform_specific::runtime::wayland::popup::{SctkPopupSettings, SctkPositioner};
use cosmic::iced::widget::scrollable::{Direction, Scrollbar, Scrollable};
use cosmic::iced::widget::{image, stack};
use cosmic::iced::{Background, Border, Color, Gradient, Length, Limits, Padding, Radians, Rectangle, Vector, window};
use cosmic::theme::{Button as ButtonClass, Container as ContainerClass};
use cosmic::widget::button::Style as ButtonStyle;
use cosmic::widget::{self, container};
use cosmic::{Renderer, Theme};

use crate::context_menu::{segoe_ui, segoe_ui_semibold};

pub trait StrArg<'a> { fn into_cow(self) -> Cow<'a, str>; }
impl<'a, 'b: 'a> StrArg<'a> for &'b str { fn into_cow(self) -> Cow<'a, str> { Cow::Borrowed(self) } }
impl<'a, 'b: 'a> StrArg<'a> for &'b String { fn into_cow(self) -> Cow<'a, str> { Cow::Borrowed(self.as_str()) } }
impl<'a> StrArg<'a> for String { fn into_cow(self) -> Cow<'a, str> { Cow::Owned(self) } }

pub fn rgb8(c: [u8; 3]) -> Color { Color::from_rgb8(c[0], c[1], c[2]) }
pub fn rgba8(c: [u8; 3], a: f32) -> Color { Color::from_rgba(c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, a) }
pub fn mix8(a: [u8; 3], b: [u8; 3], t: f32, alpha: f32) -> Color {
    let (t, inv) = (t.clamp(0.0, 1.0), 1.0 - t.clamp(0.0, 1.0));
    Color::from_rgba((a[0] as f32 * inv + b[0] as f32 * t) / 255.0, (a[1] as f32 * inv + b[1] as f32 * t) / 255.0, (a[2] as f32 * inv + b[2] as f32 * t) / 255.0, alpha)
}
pub fn lgrad(angle: f32, stops: &[(f32, Color)]) -> Background {
    Background::Gradient(Gradient::Linear(Linear::new(Radians(angle)).add_stops(stops.iter().map(|&(offset, color)| ColorStop { offset, color }))))
}
pub fn vgrad(stops: &[(f32, Color)]) -> Background { lgrad(PI, stops) }

pub fn box_style(background: Option<Background>, color: Color, width: f32, radius: impl Into<Radius>) -> container::Style {
    container::Style { background, border: Border { color, width, radius: radius.into() }, ..Default::default() }
}
pub fn box_class(background: Option<Background>, color: Color, width: f32, radius: impl Into<Radius>) -> ContainerClass<'static> {
    let r = radius.into();
    ContainerClass::custom(move |_| box_style(background, color, width, r))
}
pub fn bg_class(color: Color) -> ContainerClass<'static> { box_class(Some(Background::Color(color)), Color::TRANSPARENT, 0.0, 0.0) }

pub fn btn_style(background: Option<Background>, border_color: Color, border_width: f32, radius: impl Into<Radius>, fg: Option<Color>) -> ButtonStyle {
    ButtonStyle {
        shadow_offset: Vector::new(0.0, 0.0), background, overlay: None, border_radius: radius.into(),
        border_width, border_color, outline_width: 0.0, outline_color: Color::TRANSPARENT, icon_color: fg, text_color: fg,
    }
}
pub fn btn_class<F: Fn(bool, bool) -> ButtonStyle + Clone + 'static>(make: F) -> ButtonClass {
    let (f1, f2, f3) = (make.clone(), make.clone(), make.clone());
    ButtonClass::Custom {
        active: Box::new(move |_, _| make(false, false)),
        disabled: Box::new(move |_| f1(false, false)),
        hovered: Box::new(move |_, _| f2(true, false)),
        pressed: Box::new(move |_, _| f3(false, true)),
    }
}

pub fn font(semibold: bool) -> cosmic::iced::Font { if semibold { segoe_ui_semibold() } else { segoe_ui() } }
pub fn txt<'a, M: 'a>(s: impl StrArg<'a>, size: f32, color: Color, semibold: bool) -> Element<'a, M> {
    widget::text::text(s.into_cow()).size(size).font(font(semibold)).class(cosmic::theme::Text::Color(color)).into()
}
pub fn txt1<'a, M: 'a>(s: impl StrArg<'a>, size: f32, color: Color, semibold: bool, fill: bool) -> Element<'a, M> {
    let t = widget::text::text(s.into_cow()).size(size).font(font(semibold))
        .wrapping(Wrapping::None).ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)))
        .class(cosmic::theme::Text::Color(color));
    if fill { t.width(Length::Fill).into() } else { t.into() }
}
pub fn shadow_txt1<'a, M: 'a>(s: String, size: f32, semibold: bool, off: (f32, f32), sa: f32, fill: bool) -> Element<'a, M> {
    let mut sh = container(txt1(s.clone(), size, Color::from_rgba(0.0, 0.0, 0.0, sa), semibold, fill))
        .padding(Padding::new(0.0).top(off.1).left(off.0));
    if fill { sh = sh.width(Length::Fill); }
    let st = stack(vec![sh.into(), txt1(s, size, Color::WHITE, semibold, fill)]);
    if fill { st.width(Length::Fill).into() } else { st.into() }
}

pub fn list_scrollbar() -> Scrollbar {
    Scrollbar::new().width(8).scroller_width(8).padding(8)
}

/// Standard vertical list scrollbar that reserves its width when visible.
pub fn scrollable_list<'a, M>(content: impl Into<Element<'a, M>>) -> Scrollable<'a, M, Theme, Renderer> {
    scrollable_list_with(content, list_scrollbar())
}

/// Scrollable list with a custom scrollbar; explicit spacing makes iced reserve the bar width
/// as right-side padding only while the scrollbar is visible.
pub fn scrollable_list_with<'a, M>(content: impl Into<Element<'a, M>>, bar: Scrollbar) -> Scrollable<'a, M, Theme, Renderer> {
    widget::scrollable(content).direction(Direction::Vertical(bar.spacing(0.0)))
}

pub fn hline<'a, M: 'a>(c: Color) -> Element<'a, M> {
    container(widget::space::horizontal().width(Length::Fill)).width(Length::Fill).height(Length::Fixed(1.0)).class(bg_class(c)).into()
}
pub fn vline<'a, M: 'a>(c: Color) -> Element<'a, M> {
    container(widget::space::vertical().height(Length::Fill)).width(Length::Fixed(1.0)).height(Length::Fill).class(bg_class(c)).into()
}
pub fn centered<'a, M: 'a>(el: impl Into<Element<'a, M>>) -> Element<'a, M> {
    container(el).width(Length::Fill).height(Length::Fill).align_x(Horizontal::Center).align_y(Vertical::Center).into()
}
pub fn vcentered<'a, M: 'a>(el: impl Into<Element<'a, M>>) -> Element<'a, M> {
    container(el).width(Length::Fill).height(Length::Fill).align_y(Vertical::Center).into()
}
pub fn svg_icon<'a, M: 'a>(bytes: &'static [u8], size: u16) -> Element<'a, M> {
    widget::icon::icon(widget::icon::from_svg_bytes(bytes).symbolic(false)).size(size).into()
}

pub fn configure_taskbar_popup(mut s: SctkPopupSettings, limits: Limits, grab: bool, anchor_rect: Rectangle<i32>, offset_y: i32, placement: (Anchor, Gravity)) -> SctkPopupSettings {
    s.grab = grab;
    s.positioner.size_limits = limits;
    s.positioner.anchor = placement.0;
    s.positioner.gravity = placement.1;
    s.positioner.offset = (0, offset_y);
    s.positioner.anchor_rect = anchor_rect;
    s
}

pub fn anchored_popup_settings(parent: window::Id, id: window::Id, w: u32, h: u32, ax: i32, ay: i32) -> SctkPopupSettings {
    let ca = (ConstraintAdjustment::FlipX | ConstraintAdjustment::FlipY | ConstraintAdjustment::SlideX | ConstraintAdjustment::SlideY).bits();
    SctkPopupSettings {
        parent, id, parent_size: None, grab: true, close_with_children: false, input_zone: None,
        positioner: SctkPositioner {
            size: Some((w, h)),
            size_limits: Limits::NONE.min_width(w as f32).max_width(w as f32).min_height(h as f32).max_height(h as f32),
            anchor_rect: Rectangle { x: ax, y: ay, width: 1, height: 1 },
            anchor: Anchor::None, gravity: Gravity::BottomRight, constraint_adjustment: ca, offset: (0, 0), reactive: true,
        },
    }
}

pub fn destroy_popup<M: Send + 'static>(id: Option<window::Id>) -> cosmic::app::Task<M> {
    id.map_or_else(cosmic::Task::none, |id| cosmic::surface::surface_task(cosmic::surface::action::destroy_popup(id)))
}

pub fn spawn_settings(page: Option<&str>) {
    spawn_settings_with_env(page, false);
}

/// Spawn Cosmic Settings without inheriting a parent applet's renderer override.
pub fn spawn_settings_clean_env(page: Option<&str>) {
    spawn_settings_with_env(page, true);
}

fn spawn_settings_with_env(page: Option<&str>, clean_iced_backend: bool) {
    let mut cmd = std::process::Command::new("cosmic-settings");
    if let Some(p) = page { cmd.arg(p); }
    if clean_iced_backend { cmd.env_remove("ICED_BACKEND"); }
    cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    let _ = crate::process::spawn_and_reap(&mut cmd);
}

pub fn cached_rgba<K: Eq + Hash>(cache: &Mutex<HashMap<K, image::Handle>>, key: K, cap: usize, w: u32, h: u32, render: impl FnOnce() -> Vec<u8>) -> image::Handle {
    if let Ok(mut map) = cache.lock() {
        if let Some(handle) = map.get(&key) { return handle.clone(); }
        if map.len() >= cap { map.clear(); }
        let handle = image::Handle::from_rgba(w, h, render());
        map.insert(key, handle.clone());
        return handle;
    }
    image::Handle::from_rgba(w, h, render())
}

pub fn tray_hover_handle(w: u32, h: u32, pressed: bool) -> image::Handle {
    type TrayHoverCache = Mutex<HashMap<(u32, u32, bool), image::Handle>>;
    static CACHE: LazyLock<TrayHoverCache> = LazyLock::new(|| Mutex::new(HashMap::new()));
    cached_rgba(&CACHE, (w, h, pressed), 32, w, h, || crate::radial_glow::render_tray_widget_hover_rgba(w, h, pressed, 1.0))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayPointerEvent { Move, Leave, LeftPress { ignored: bool }, LeftRelease }

/// Shared tray applet pointer and unhandled-left-press subscription for `listen_with`.
/// Only events on the applet's main window (`window::Id::RESERVED` for libcosmic applets) are
/// emitted; pointer motion over popup windows never produces a message and never triggers a view
/// rebuild or redraw of the tray applet.
pub fn tray_pointer_subscription() -> cosmic::iced::Subscription<(window::Id, TrayPointerEvent)> {
    cosmic::iced::event::listen_with(|ev, status, id| tray_pointer_message(ev, status, id))
}

fn tray_pointer_message(ev: cosmic::iced::Event, status: cosmic::iced::event::Status, id: window::Id) -> Option<(window::Id, TrayPointerEvent)> {
    if id != window::Id::RESERVED { return None; }
    tray_pointer_event(ev, status, id)
}

fn tray_pointer_event(ev: cosmic::iced::Event, status: cosmic::iced::event::Status, id: window::Id) -> Option<(window::Id, TrayPointerEvent)> {
    match ev {
        cosmic::iced::Event::Mouse(cosmic::iced::mouse::Event::CursorEntered | cosmic::iced::mouse::Event::CursorMoved { .. }) => {
            Some((id, TrayPointerEvent::Move))
        }
        cosmic::iced::Event::Mouse(cosmic::iced::mouse::Event::CursorLeft)
        | cosmic::iced::Event::Window(window::Event::Unfocused) => Some((id, TrayPointerEvent::Leave)),
        cosmic::iced::Event::Mouse(cosmic::iced::mouse::Event::ButtonPressed(cosmic::iced::mouse::Button::Left)) => {
            Some((id, TrayPointerEvent::LeftPress { ignored: status == cosmic::iced::event::Status::Ignored }))
        }
        cosmic::iced::Event::Mouse(cosmic::iced::mouse::Event::ButtonReleased(cosmic::iced::mouse::Button::Left)) => {
            Some((id, TrayPointerEvent::LeftRelease))
        }
        _ => None,
    }
}

/// Invariant tray slot stack so iced's Tree::diff never resets button press state
/// across hover/press/open transitions when the glow replaces the spacer.
pub fn tray_hover_slot<'a, M: 'a>(slot_w: f32, bar_h: f32, active: bool, pressed: bool, content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    let bg: Element<'a, M> = if active || pressed {
        image(tray_hover_handle(slot_w.round().max(1.0) as u32, bar_h.round().max(1.0) as u32, pressed))
            .width(Length::Fixed(slot_w)).height(Length::Fixed(bar_h)).filter_method(image::FilterMethod::Nearest).into()
    } else {
        widget::space::horizontal().width(Length::Fixed(slot_w)).height(Length::Fixed(bar_h)).into()
    };
    stack(vec![bg, content.into()]).width(Length::Fixed(slot_w)).height(Length::Fixed(bar_h)).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tray_pointer_messages_only_come_from_the_main_window() {
        let main = window::Id::unique();
        let popup = window::Id::unique();
        let moved = || cosmic::iced::Event::Mouse(cosmic::iced::mouse::Event::CursorMoved { position: cosmic::iced::Point::ORIGIN });
        let status = cosmic::iced::event::Status::Ignored;
        assert_eq!(tray_pointer_message(moved(), status, window::Id::RESERVED), Some((window::Id::RESERVED, TrayPointerEvent::Move)));
        assert_eq!(tray_pointer_message(moved(), status, popup), None);
        assert_eq!(tray_pointer_message(moved(), status, main), None);
    }
}
