// SPDX-License-Identifier: GPL-3.0-only

use std::f32::consts::PI;
use std::time::Duration;

use aero_common::panel::{PanelMetrics, panel_height_px, panel_size_subscription};
use aero_common::peek::{send_peek_clear, send_peek_desktop};
use cosmic::cctk::sctk::reexports::calloop;
use cosmic::iced::border::Radius;
use cosmic::iced::gradient::{ColorStop, Linear};
use cosmic::iced::{
    Background, Border, Color, Event, Gradient, Length, Radians, Subscription, Vector, mouse,
    window,
};
use cosmic::theme::{Button as ButtonClass, Container as ContainerClass};
use cosmic::widget::button::Style as ButtonStyle;
use cosmic::widget::{self, container, space};
use cosmic::{Element, Task, app};

use crate::wayland::{ShowDesktopRequest, ShowDesktopUpdate};

/// Authentic Windows 7 Aero Peek hover dwell on the Show Desktop sliver (350ms) so
/// brushing across the corner never flashes the desktop accidentally.
const PEEK_HOVER_DWELL_MS: u64 = 350;

#[derive(Debug, Clone)]
pub enum Message {
    Wayland(ShowDesktopUpdate),
    Toggle,
    HoverEnter,
    HoverMove,
    HoverExit,
    PeekDwellElapsed,
    PanelHeightChanged(u32),
}

/// Pure hover/dwell state machine for Show Desktop Aero Peek.
///
/// Driven directly by window-level pointer events (CursorEntered, CursorMoved,
/// CursorLeft, Unfocused) rather than iced_widget::mouse_area::on_enter, because
/// mouse_area returns early when cursor.position().is_none() on CursorLeft and
/// leaves its internal is_hovered flag stuck at true, breaking every hover after
/// the first.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct PeekHoverState {
    pub showing_desktop: bool,
    pub hovered: bool,
    pub hover_dwell_pending: bool,
    pub peeking: bool,
}

impl PeekHoverState {
    pub fn on_pointer_enter(&mut self) {
        self.hovered = true;
        if !self.showing_desktop && !self.peeking {
            self.hover_dwell_pending = true;
        }
    }

    pub fn on_pointer_move(&mut self) {
        if !self.hovered {
            self.on_pointer_enter();
        }
    }

    /// Returns true if an active Aero Peek session must be cleared via IPC.
    pub fn on_pointer_leave(&mut self) -> bool {
        self.hovered = false;
        self.hover_dwell_pending = false;
        if self.peeking {
            self.peeking = false;
            true
        } else {
            false
        }
    }

    /// Returns true if Aero Peek should now be activated via IPC.
    pub fn on_dwell_elapsed(&mut self) -> bool {
        self.hover_dwell_pending = false;
        if self.hovered && !self.showing_desktop && !self.peeking {
            self.peeking = true;
            true
        } else {
            false
        }
    }

    /// Returns true if an active Aero Peek session must be cleared via IPC before toggling.
    pub fn on_toggle(&mut self) -> bool {
        self.hover_dwell_pending = false;
        if self.peeking {
            self.peeking = false;
            true
        } else {
            false
        }
    }

    pub fn on_showing_desktop_changed(&mut self, active: bool) {
        self.showing_desktop = active;
        if active {
            self.hover_dwell_pending = false;
        }
    }
}

#[derive(Default)]
pub struct AeroShowDesktop {
    core: cosmic::app::Core,
    tx: Option<calloop::channel::Sender<ShowDesktopRequest>>,
    peek: PeekHoverState,
    panel_height: u32,
}

impl cosmic::Application for AeroShowDesktop {
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = "com.aerospace.AeroShowDesktop";

    fn core(&self) -> &cosmic::app::Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut cosmic::app::Core {
        &mut self.core
    }

    fn init(core: cosmic::app::Core, _flags: ()) -> (Self, app::Task<Message>) {
        (
            Self {
                core,
                panel_height: panel_height_px(),
                ..Default::default()
            },
            Task::none(),
        )
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> {
        Some(cosmic::applet::style())
    }

    fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            crate::wayland::subscription().map(Message::Wayland),
            panel_size_subscription().map(Message::PanelHeightChanged),
            cosmic::iced::event::listen_with(|event, _status, _id| match event {
                Event::Mouse(mouse::Event::CursorEntered) => Some(Message::HoverEnter),
                Event::Mouse(mouse::Event::CursorMoved { .. }) => Some(Message::HoverMove),
                Event::Mouse(mouse::Event::CursorLeft)
                | Event::Window(window::Event::Unfocused) => Some(Message::HoverExit),
                _ => None,
            }),
        ];
        // One-shot bounded 350ms dwell timer: strictly active ONLY while pointer hovers
        // before peek activates, then immediately unsubscribes (0.00% idle CPU).
        if self.peek.hover_dwell_pending {
            subs.push(
                cosmic::iced::time::every(Duration::from_millis(PEEK_HOVER_DWELL_MS))
                    .map(|_| Message::PeekDwellElapsed),
            );
        }
        Subscription::batch(subs)
    }

    fn update(&mut self, message: Message) -> app::Task<Message> {
        match message {
            Message::Wayland(ShowDesktopUpdate::Ready(tx)) => {
                self.tx = Some(tx);
            }
            Message::Wayland(ShowDesktopUpdate::ShowingDesktop(active)) => {
                self.peek.on_showing_desktop_changed(active);
            }
            Message::Toggle => {
                if self.peek.on_toggle() {
                    send_peek_clear();
                }
                if let Some(tx) = &self.tx {
                    let _ = tx.send(ShowDesktopRequest::Toggle);
                }
            }
            Message::HoverEnter => {
                self.peek.on_pointer_enter();
            }
            Message::HoverMove => {
                self.peek.on_pointer_move();
            }
            Message::HoverExit => {
                if self.peek.on_pointer_leave() {
                    send_peek_clear();
                }
            }
            Message::PeekDwellElapsed => {
                if self.peek.on_dwell_elapsed() {
                    send_peek_desktop();
                }
            }
            Message::PanelHeightChanged(h) => {
                self.panel_height = h;
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let pm = PanelMetrics::for_height(self.panel_height);
        let active = self.peek.showing_desktop || self.peek.peeking;
        let outer_w = pm.show_desktop_w;
        let outer_h = pm.bar_h;
        let inner_w = (outer_w - 2.0).max(8.0);
        let inner_h = (outer_h - 2.0).max(16.0);

        let make_strip_style = move |hovered: bool, pressed: bool| -> ButtonStyle {
            let bg = if pressed {
                Background::Gradient(Gradient::Linear(Linear::new(Radians(PI * 0.75)).add_stops(
                    [
                        ColorStop {
                            offset: 0.0,
                            color: Color::from_rgba(0.55, 0.62, 0.68, 0.58),
                        },
                        ColorStop {
                            offset: 1.0,
                            color: Color::from_rgba(0.88, 0.92, 0.95, 0.42),
                        },
                    ],
                )))
            } else if hovered || active {
                Background::Gradient(Gradient::Linear(Linear::new(Radians(PI * 0.80)).add_stops(
                    [
                        ColorStop {
                            offset: 0.0,
                            color: Color::from_rgba(1.0, 1.0, 1.0, 0.48),
                        },
                        ColorStop {
                            offset: 0.45,
                            color: Color::from_rgba(0.75, 0.90, 1.0, 0.26),
                        },
                        ColorStop {
                            offset: 1.0,
                            color: Color::from_rgba(1.0, 1.0, 1.0, 0.38),
                        },
                    ],
                )))
            } else {
                Background::Gradient(Gradient::Linear(Linear::new(Radians(PI * 0.80)).add_stops(
                    [
                        ColorStop {
                            offset: 0.0,
                            color: Color::from_rgba(1.00, 1.00, 1.00, 0.22),
                        },
                        ColorStop {
                            offset: 0.40,
                            color: Color::from_rgba(0.05, 0.15, 0.28, 0.18),
                        },
                        ColorStop {
                            offset: 0.75,
                            color: Color::from_rgba(0.04, 0.12, 0.24, 0.22),
                        },
                        ColorStop {
                            offset: 1.00,
                            color: Color::from_rgba(0.90, 0.96, 1.00, 0.14),
                        },
                    ],
                )))
            };
            ButtonStyle {
                shadow_offset: Vector::new(0.0, 0.0),
                background: Some(bg),
                overlay: None,
                border_radius: Radius::from(0.0),
                border_width: 1.0,
                border_color: Color::from_rgba(0.0, 0.0, 0.0, 0.50),
                outline_width: 0.0,
                outline_color: Color::TRANSPARENT,
                icon_color: None,
                text_color: None,
            }
        };

        // Full-bleed clickable button covering the entire outer_w x outer_h sliver (zero dead
        // outer padding on the right or bottom screen edges for Fitts's Law corner clicking).
        let inner_bevel = container(space::horizontal().width(Length::Fill))
            .width(Length::Fixed(inner_w))
            .height(Length::Fixed(inner_h))
            .class(ContainerClass::custom(|_| container::Style {
                border: Border {
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.36),
                    width: 1.0,
                    radius: 0.0.into(),
                },
                ..Default::default()
            }));

        let glass_btn = widget::button::custom(inner_bevel)
            .width(Length::Fixed(outer_w))
            .height(Length::Fixed(outer_h))
            .padding(1)
            .class(ButtonClass::Custom {
                active: Box::new(move |_, _| make_strip_style(false, false)),
                disabled: Box::new(move |_| make_strip_style(false, false)),
                hovered: Box::new(move |_, _| make_strip_style(true, false)),
                pressed: Box::new(move |_, _| make_strip_style(true, true)),
            })
            .on_press(Message::Toggle);

        self.core.applet.autosize_window(glass_btn).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rehover_triggers_aero_peek_every_time() {
        let mut st = PeekHoverState::default();

        // First hover -> dwell -> peek -> leave -> clear
        st.on_pointer_enter();
        assert!(st.hovered);
        assert!(st.hover_dwell_pending);
        assert!(!st.peeking);

        assert!(st.on_dwell_elapsed());
        assert!(st.peeking);
        assert!(!st.hover_dwell_pending);

        assert!(st.on_pointer_leave());
        assert!(!st.hovered);
        assert!(!st.peeking);
        assert!(!st.hover_dwell_pending);

        // Second hover (and subsequent cycles via CursorMoved fallback) must re-arm and activate Peek
        for cycle in 0..3 {
            if cycle == 0 {
                st.on_pointer_enter();
            } else {
                st.on_pointer_move();
            }
            assert!(st.hovered, "cycle {cycle}");
            assert!(st.hover_dwell_pending, "cycle {cycle}");
            assert!(st.on_dwell_elapsed(), "cycle {cycle}");
            assert!(st.peeking, "cycle {cycle}");
            assert!(st.on_pointer_leave(), "cycle {cycle}");
            assert!(!st.peeking, "cycle {cycle}");
        }
    }

    #[test]
    fn brief_brush_without_dwell_never_peeks() {
        let mut st = PeekHoverState::default();
        st.on_pointer_enter();
        assert!(st.hover_dwell_pending);
        assert!(!st.on_pointer_leave());
        assert!(!st.on_dwell_elapsed());
        assert!(!st.peeking);
    }

    #[test]
    fn click_during_peek_clears_peek_and_showing_desktop_suppresses_peek() {
        let mut st = PeekHoverState::default();
        st.on_pointer_enter();
        assert!(st.on_dwell_elapsed());
        assert!(st.on_toggle());
        assert!(!st.peeking);

        st.on_showing_desktop_changed(true);
        st.on_pointer_leave();
        st.on_pointer_enter();
        assert!(!st.hover_dwell_pending);
        assert!(!st.on_dwell_elapsed());

        // Once user restores windows, re-hovering arms Peek again.
        st.on_showing_desktop_changed(false);
        st.on_pointer_leave();
        st.on_pointer_enter();
        assert!(st.hover_dwell_pending);
        assert!(st.on_dwell_elapsed());
    }
}
