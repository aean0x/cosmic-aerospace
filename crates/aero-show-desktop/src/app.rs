// SPDX-License-Identifier: GPL-3.0-only
use std::f32::consts::PI;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use aero_common::peek::{send_peek_clear, send_peek_desktop};
use aero_common::prelude::*;
use cosmic::applet::cosmic_panel_config::PanelAnchor;
use cosmic::cctk::sctk::reexports::calloop;
use cosmic::widget::space;
use crate::corner_hitbox::{CornerAnchor, CornerCommand, CornerEvent, CornerGeometry};
use crate::wayland::{ShowDesktopRequest, ShowDesktopUpdate};

const PEEK_HOVER_DWELL_MS: u64 = 350;
static POINTER_HOVERED: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone)]
pub enum Message {
    Wayland(ShowDesktopUpdate),
    Corner(CornerEvent),
    Toggle,
    HoverEnter,
    HoverMove,
    HoverExit,
    PeekDwellElapsed(u64),
    PanelHeightChanged(u32),
}
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct PeekHoverState { pub showing_desktop: bool, pub hovered: bool, pub hover_dwell_pending: bool, pub peeking: bool }
impl PeekHoverState {
    pub fn on_pointer_enter(&mut self) { self.hovered = true; if !self.showing_desktop && !self.peeking { self.hover_dwell_pending = true; } }
    pub fn on_pointer_move(&mut self) { if !self.hovered { self.on_pointer_enter(); } }
    pub fn on_pointer_leave(&mut self) -> bool { self.hovered = false; self.hover_dwell_pending = false; std::mem::take(&mut self.peeking) }
    pub fn on_dwell_elapsed(&mut self) -> bool {
        self.hover_dwell_pending = false;
        if self.hovered && !self.showing_desktop && !self.peeking { self.peeking = true; true } else { false }
    }
    pub fn on_toggle(&mut self) -> bool { self.hover_dwell_pending = false; std::mem::take(&mut self.peeking) }
    pub fn on_showing_desktop_changed(&mut self, active: bool) { self.showing_desktop = active; if active { self.hover_dwell_pending = false; } }
}

pub struct AeroShowDesktop {
    core: app::Core,
    tx: Option<calloop::channel::Sender<ShowDesktopRequest>>,
    corner_tx: Option<calloop::channel::Sender<CornerCommand>>,
    peek: PeekHoverState,
    peek_dwell_seq: u64,
    panel_height: u32,
    corner_hovered: bool,
    corner_pressed: bool,
    accent: [f32; 3],
}

impl AeroShowDesktop {
    fn corner_anchor(&self) -> CornerAnchor {
        match self.core.applet.anchor {
            PanelAnchor::Bottom => CornerAnchor::BottomRight,
            PanelAnchor::Top => CornerAnchor::TopRight,
            _ => CornerAnchor::None,
        }
    }

    fn sync_corner_cfg(&self) {
        let Some(tx) = &self.corner_tx else { return };
        let pm = PanelMetrics::for_height(self.panel_height);
        let geometry = CornerGeometry {
            width: pm.show_desktop_w.round().max(1.0) as u32,
            height: pm.bar_h.round().max(1.0) as u32,
            anchor: self.corner_anchor(),
        };
        let _ = tx.send(CornerCommand::Configure {
            geometry,
            output_name: self.core.applet.output_name.clone(),
        });
    }

    fn sync_dwell_seq(&mut self, was_pending: bool) {
        if !was_pending && self.peek.hover_dwell_pending {
            self.peek_dwell_seq = self.peek_dwell_seq.wrapping_add(1);
        }
    }

    fn trigger_toggle(&mut self) {
        self.peek_dwell_seq = self.peek_dwell_seq.wrapping_add(1);
        if self.peek.on_toggle() { send_peek_clear(); }
        if let Some(tx) = &self.tx { let _ = tx.send(ShowDesktopRequest::Toggle); }
    }
}

impl cosmic::Application for AeroShowDesktop {
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = "com.aerospace.AeroShowDesktop";
    fn core(&self) -> &app::Core { &self.core }
    fn core_mut(&mut self) -> &mut app::Core { &mut self.core }
    fn init(core: app::Core, _: ()) -> (Self, app::Task<Message>) {
        (Self {
            core,
            tx: None,
            corner_tx: None,
            peek: PeekHoverState::default(),
            peek_dwell_seq: 0,
            panel_height: panel_height_px(),
            corner_hovered: false,
            corner_pressed: false,
            accent: system_accent_rgb(live_system_theme().cosmic()),
        }, sync_live_theme_task())
    }
    fn system_theme_update(&mut self, _: &[&'static str], t: &cosmic::cosmic_theme::Theme) -> app::Task<Message> {
        self.accent = system_accent_rgb(t);
        Task::none()
    }
    fn system_theme_mode_update(&mut self, _: &[&'static str], _: &cosmic::cosmic_theme::ThemeMode) -> app::Task<Message> {
        self.accent = system_accent_rgb(live_system_theme().cosmic());
        Task::none()
    }
    fn style(&self) -> Option<cosmic::iced::theme::Style> { Some(cosmic::applet::style()) }
    fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            crate::wayland::subscription().map(Message::Wayland),
            crate::corner_hitbox::subscription().map(Message::Corner),
            panel_size_subscription().map(Message::PanelHeightChanged),
            cosmic::iced::event::listen_with(|ev, _, _| match ev {
                Event::Mouse(mouse::Event::CursorEntered) => {
                    POINTER_HOVERED.store(true, Ordering::Relaxed);
                    Some(Message::HoverEnter)
                }
                Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                    if !POINTER_HOVERED.swap(true, Ordering::Relaxed) { Some(Message::HoverMove) } else { None }
                }
                Event::Mouse(mouse::Event::CursorLeft) | Event::Window(window::Event::Unfocused) => {
                    POINTER_HOVERED.store(false, Ordering::Relaxed);
                    Some(Message::HoverExit)
                }
                _ => None,
            }),
        ];
        if self.peek.hover_dwell_pending {
            subs.push(
                cosmic::iced::time::every(Duration::from_millis(PEEK_HOVER_DWELL_MS))
                    .with(self.peek_dwell_seq)
                    .map(|(seq, _)| Message::PeekDwellElapsed(seq)),
            );
        }
        Subscription::batch(subs)
    }

    fn update(&mut self, msg: Message) -> app::Task<Message> {
        match msg {
            Message::Wayland(ShowDesktopUpdate::Ready(tx)) => self.tx = Some(tx),
            Message::Wayland(ShowDesktopUpdate::ShowingDesktop(a)) => self.peek.on_showing_desktop_changed(a),
            Message::Corner(CornerEvent::Ready(tx)) => { self.corner_tx = Some(tx); self.sync_corner_cfg(); }
            Message::Corner(CornerEvent::Hover(true)) => {
                let was = self.peek.hover_dwell_pending;
                self.corner_hovered = true;
                self.peek.on_pointer_enter();
                self.sync_dwell_seq(was);
            }
            Message::Corner(CornerEvent::Hover(false)) => {
                self.corner_hovered = false;
                self.corner_pressed = false;
                self.peek_dwell_seq = self.peek_dwell_seq.wrapping_add(1);
                if self.peek.on_pointer_leave() { send_peek_clear(); }
            }
            Message::Corner(CornerEvent::Press(p)) => self.corner_pressed = p,
            Message::Corner(CornerEvent::Click) | Message::Toggle => self.trigger_toggle(),
            Message::HoverEnter => {
                let was = self.peek.hover_dwell_pending;
                self.peek.on_pointer_enter();
                self.sync_dwell_seq(was);
            }
            Message::HoverMove => {
                let was = self.peek.hover_dwell_pending;
                self.peek.on_pointer_move();
                self.sync_dwell_seq(was);
            }
            Message::HoverExit => {
                self.peek_dwell_seq = self.peek_dwell_seq.wrapping_add(1);
                if self.peek.on_pointer_leave() { send_peek_clear(); }
            }
            Message::PeekDwellElapsed(seq) if self.peek_dwell_seq == seq => {
                if self.peek.on_dwell_elapsed() { send_peek_desktop(); }
            }
            Message::PeekDwellElapsed(_) => {}
            Message::PanelHeightChanged(h) => { self.panel_height = h; self.sync_corner_cfg(); }
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let (pm, active, accent) = (PanelMetrics::for_height(self.panel_height), self.peek.showing_desktop || self.peek.peeking, self.accent);
        let (corner_hovered, corner_pressed) = (self.corner_hovered, self.corner_pressed);
        let inner = container(space::horizontal().width(Length::Fill))
            .width(Length::Fixed((pm.show_desktop_w - 2.0).max(8.0))).height(Length::Fixed((pm.bar_h - 2.0).max(16.0)))
            .class(ui::box_class(None, Color::from_rgba(1.0, 1.0, 1.0, AERO_BEVEL_WHITE_ALPHA), 1.0, 0.0));
        let btn = widget::button::custom(inner).width(Length::Fixed(pm.show_desktop_w)).height(Length::Fixed(pm.bar_h)).padding(1)
            .class(ui::btn_class(move |hovered, pressed| {
                let (hovered, pressed) = (hovered || corner_hovered, pressed || corner_pressed);
                let bg = if pressed { ui::lgrad(PI * 0.75, &[(0.0, Color::from_rgba(0.55, 0.62, 0.68, 0.58)), (1.0, Color::from_rgba(0.88, 0.92, 0.95, 0.42))]) }
                    else if hovered || active { ui::lgrad(PI * 0.80, &[(0.0, Color::from_rgba(1.0, 1.0, 1.0, 0.48)), (0.45, accent_shade(Color::WHITE, accent, 0.40, 0.26)), (1.0, Color::from_rgba(1.0, 1.0, 1.0, 0.38))]) }
                    else { ui::lgrad(PI * 0.80, &[(0.0, Color::from_rgba(1.0, 1.0, 1.0, 0.22)), (0.40, Color::from_rgba(0.05, 0.15, 0.28, 0.18)), (0.75, Color::from_rgba(0.04, 0.12, 0.24, 0.22)), (1.0, Color::from_rgba(0.90, 0.96, 1.0, 0.14))]) };
                ui::btn_style(Some(bg), Color::from_rgba(0.0, 0.0, 0.0, 0.50), 1.0, 0.0, None)
            }))
            .on_press(Message::Toggle);
        self.core.applet.autosize_window(btn).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rehover_triggers_aero_peek_every_time() {
        let mut st = PeekHoverState::default();
        for c in 0..4 {
            if c <= 1 { st.on_pointer_enter(); } else { st.on_pointer_move(); }
            assert!(st.hovered && st.hover_dwell_pending && !st.peeking);
            assert!(st.on_dwell_elapsed() && st.peeking && !st.hover_dwell_pending);
            assert!(st.on_pointer_leave() && !st.hovered && !st.peeking && !st.hover_dwell_pending);
        }
    }
    #[test]
    fn brief_brush_without_dwell_never_peeks() {
        let mut st = PeekHoverState::default();
        st.on_pointer_enter();
        assert!(st.hover_dwell_pending && !st.on_pointer_leave() && !st.on_dwell_elapsed() && !st.peeking);
    }
    #[test]
    fn click_during_peek_clears_peek_and_showing_desktop_suppresses_peek() {
        let mut st = PeekHoverState::default();
        st.on_pointer_enter();
        assert!(st.on_dwell_elapsed() && st.on_toggle() && !st.peeking);
        st.on_showing_desktop_changed(true); st.on_pointer_leave(); st.on_pointer_enter();
        assert!(!st.hover_dwell_pending && !st.on_dwell_elapsed());
        st.on_showing_desktop_changed(false); st.on_pointer_leave(); st.on_pointer_enter();
        assert!(st.hover_dwell_pending && st.on_dwell_elapsed());
    }
}
