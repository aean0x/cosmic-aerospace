// SPDX-License-Identifier: GPL-3.0-only
use std::sync::LazyLock;
use std::time::Duration;

use aero_common::prelude::*;
use aero_common::preview_glass::{preview_glass_accent, preview_glass_frame};
use cosmic::iced::core::text::{Ellipsize, EllipsizeHeightLimit, Wrapping};

use crate::history::{self, History, preview, relative_time};
use crate::watch;

const POPUP_W: u32 = 340;
const POPUP_MAX_H: f32 = 520.0;
const LIST_MAX_H: f32 = 380.0;
const PREVIEW_CHARS: usize = 110;
static POPUP_AUTOSIZE_ID: LazyLock<widget::Id> = LazyLock::new(|| widget::Id::new("aero-clipboard-popup-autosize"));

/// Monochrome clipboard glyph in the Win7 tray style: crisp white with a dark halo.
const CLIPBOARD_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24">
<g fill="none" stroke="#2a3138" stroke-width="3.2" stroke-linejoin="round"><path d="M6 4.5h12a1.5 1.5 0 0 1 1.5 1.5v14.5a1.5 1.5 0 0 1-1.5 1.5H6a1.5 1.5 0 0 1-1.5-1.5V6A1.5 1.5 0 0 1 6 4.5z"/><rect x="8.5" y="2" width="7" height="4" rx="1.2"/></g>
<path d="M6 4.5h12a1.5 1.5 0 0 1 1.5 1.5v14.5a1.5 1.5 0 0 1-1.5 1.5H6a1.5 1.5 0 0 1-1.5-1.5V6A1.5 1.5 0 0 1 6 4.5z" fill="none" stroke="#ffffff" stroke-width="1.5" stroke-linejoin="round"/>
<rect x="8.5" y="2" width="7" height="4" rx="1.2" fill="#ffffff" stroke="#2a3138" stroke-width="0.9"/>
<path d="M8 11h8M8 14.5h8M8 18h5" stroke="#ffffff" stroke-width="1.4" stroke-linecap="round"/>
</svg>"##;

#[derive(Debug, Clone)]
pub enum Message {
    Clip(String),
    TogglePopup,
    PopupClosed(window::Id),
    Copy(u64),
    TogglePin(u64),
    Delete(u64),
    Clear,
    Tick,
    PanelHeightChanged(u32),
    Pointer(window::Id, bool, Option<bool>),
    MainLeftPress(window::Id, bool),
}

pub struct AeroClipboard {
    core: app::Core,
    history: History,
    path: std::path::PathBuf,
    popup: Option<window::Id>,
    panel_height: u32,
    system_accent_rgb: [f32; 3],
    follow_cosmic_accent: bool,
    hovered: bool,
    pressed: bool,
    now: u64,
}

impl AeroClipboard {
    fn persist(&self) {
        if let Err(e) = history::save(&self.path, &self.history) {
            tracing::warn!("aero-clipboard: failed to save history: {e}");
        }
    }

    fn small_button<'a>(&self, label: &'a str, msg: Message, active: bool) -> Element<'a, Message> {
        let color = if active { Color::from_rgb8(0, 84, 153) } else { Color::from_rgb8(40, 60, 80) };
        widget::button::custom(ui::txt(label, 11.5, color, active))
            .padding([1, 6])
            .class(ui::btn_class(move |hovered, pressed| {
                let bg = if pressed { Some(Background::Color(Color::from_rgba(0.55, 0.75, 0.95, 0.55))) }
                    else if hovered { Some(Background::Color(Color::from_rgba(0.70, 0.85, 1.0, 0.45))) } else { None };
                ui::btn_style(bg, Color::from_rgba(0.35, 0.55, 0.75, if hovered || pressed { 0.7 } else { 0.0 }), 1.0, 3.0, Some(color))
            }))
            .on_press(msg)
            .into()
    }

    fn entry_row<'a>(&'a self, e: &'a history::ClipEntry) -> Element<'a, Message> {
        let body = widget::text::text(preview(&e.text, PREVIEW_CHARS)).size(12.5).font(segoe_ui())
            .wrapping(Wrapping::WordOrGlyph).ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(2)))
            .class(cosmic::theme::Text::Color(Color::from_rgb8(19, 40, 61)));
        let meta = row::with_children(vec![
            ui::txt(if e.pinned { "Pinned" } else { "Text" }, 10.5, Color::from_rgb8(90, 110, 130), e.pinned),
            ui::txt(relative_time(e.copied_at, self.now), 10.5, Color::from_rgb8(90, 110, 130), false),
        ]).spacing(8);
        let text_col = column::with_children(vec![body.into(), meta.into()]).spacing(1).width(Length::Fill);
        let click = widget::button::custom(text_col)
            .width(Length::Fill).padding([3, 4])
            .class(ui::btn_class(|hovered, pressed| {
                let bg = if pressed { Some(Background::Color(Color::from_rgba(0.55, 0.75, 0.95, 0.55))) }
                    else if hovered { Some(Background::Color(Color::from_rgba(0.72, 0.86, 1.0, 0.50))) } else { None };
                ui::btn_style(bg, Color::from_rgba(0.30, 0.55, 0.80, if hovered || pressed { 0.8 } else { 0.0 }), 1.0, 3.0, None)
            }))
            .on_press(Message::Copy(e.id));
        row::with_children(vec![
            click.into(),
            self.small_button(if e.pinned { "Unpin" } else { "Pin" }, Message::TogglePin(e.id), e.pinned),
            self.small_button("✕", Message::Delete(e.id), false),
        ]).spacing(2).align_y(Vertical::Center).into()
    }

    fn view_flyout(&self) -> Element<'_, Message> {
        let title = container(ui::txt("Clipboard", 15.0, Color::from_rgb8(19, 40, 61), true)).width(Length::Fill).align_y(Vertical::Center);
        let header = row::with_children(vec![title.into(), self.small_button("Clear", Message::Clear, false)])
            .align_y(Vertical::Center).padding([0, 4]);
        let ordered = self.history.ordered();
        // scrollable ignores Shrink, so size the list from the row count (two-line rows are taller).
        let list_h = ordered.iter().map(|e| if preview(&e.text, PREVIEW_CHARS).chars().count() > 40 || e.text.contains('\n') { 58.0 } else { 42.0 }).sum::<f32>().clamp(48.0, LIST_MAX_H);
        let list: Element<'_, Message> = if ordered.is_empty() {
            container(ui::txt("No clipboard history yet", 12.5, Color::from_rgb8(90, 110, 130), false))
                .width(Length::Fill).padding([18, 6]).align_x(Horizontal::Center).into()
        } else {
            let rows: Vec<Element<'_, Message>> = ordered.iter().map(|e| self.entry_row(e)).collect();
            // A plain column: long histories scroll inside the fixed-height scrollable below.
            column::with_children(rows).spacing(2).width(Length::Fill).into()
        };
        let list: Element<'_, Message> = if ordered.len() > 8 {
            widget::scrollable(list).width(Length::Fill).height(Length::Fixed(LIST_MAX_H)).into()
        } else { list };
        let card = container(column::with_children(vec![header.into(), ui::hline(Color::from_rgb8(214, 229, 245)), list.into()]).spacing(4).width(Length::Fill))
            .width(Length::Fill).height(Length::Shrink).padding([6, 4, 6, 4])
            .class(ui::box_class(Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.92))), Color::from_rgb8(75, 100, 120), 1.0, 4.0));
        // Fixed height: a shrink-to-fit frame collapses the popup to a single row. 54 px covers the
        // header, card padding and glass rim so the bottom rim matches the top and side rims.
        let frame_h = if ordered.len() > 8 { LIST_MAX_H } else if ordered.is_empty() { 48.0 } else { list_h } + 54.0;
        let frame = preview_glass_frame(card, preview_glass_accent(self.follow_cosmic_accent, self.system_accent_rgb), Padding::from(7), POPUP_W as f32, Some(frame_h));
        widget::autosize::autosize(frame, POPUP_AUTOSIZE_ID.clone())
            .limits(Limits::NONE.min_width(POPUP_W as f32).max_width(POPUP_W as f32).min_height(1.0).max_height(POPUP_MAX_H)).into()
    }
}

impl cosmic::Application for AeroClipboard {
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = "com.aerospace.AeroClipboard";

    fn core(&self) -> &app::Core { &self.core }
    fn core_mut(&mut self) -> &mut app::Core { &mut self.core }

    fn init(core: app::Core, _: ()) -> (Self, app::Task<Message>) {
        let path = history::history_path();
        let sys = cosmic::theme::system_preference();
        (Self {
            core, history: history::load(&path), path, popup: None, panel_height: panel_height_px(),
            system_accent_rgb: system_accent_rgb(sys.cosmic()), follow_cosmic_accent: load_follow_cosmic_accent(),
            hovered: false, pressed: false, now: history::now_secs(),
        }, cosmic::command::set_theme(win7_light_menu_theme()))
    }

    fn system_theme_update(&mut self, _: &[&'static str], t: &cosmic::cosmic_theme::Theme) -> app::Task<Message> {
        self.system_accent_rgb = system_accent_rgb(t);
        self.follow_cosmic_accent = load_follow_cosmic_accent();
        cosmic::command::set_theme(win7_light_menu_theme())
    }
    fn system_theme_mode_update(&mut self, _: &[&'static str], _: &cosmic::cosmic_theme::ThemeMode) -> app::Task<Message> {
        self.system_accent_rgb = system_accent_rgb(cosmic::theme::system_preference().cosmic());
        self.follow_cosmic_accent = load_follow_cosmic_accent();
        cosmic::command::set_theme(win7_light_menu_theme())
    }
    fn on_close_requested(&self, id: window::Id) -> Option<Message> { Some(Message::PopupClosed(id)) }
    fn on_escape(&mut self) -> app::Task<Message> { ui::destroy_popup(self.popup.take()) }
    fn style(&self) -> Option<cosmic::iced::theme::Style> { Some(cosmic::applet::style()) }

    fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            watch::subscription().map(Message::Clip),
            panel_size_subscription().map(Message::PanelHeightChanged),
            cosmic::iced::event::listen_with(|ev, status, id| match ev {
                Event::Mouse(mouse::Event::CursorEntered | mouse::Event::CursorMoved { .. }) => Some(Message::Pointer(id, true, None)),
                Event::Mouse(mouse::Event::CursorLeft) | Event::Window(window::Event::Unfocused) => Some(Message::Pointer(id, false, Some(false))),
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => Some(Message::MainLeftPress(id, status == cosmic::iced::event::Status::Ignored)),
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => Some(Message::Pointer(id, true, Some(false))),
                _ => None,
            }),
        ];
        if self.popup.is_some() {
            subs.push(cosmic::iced::time::every(Duration::from_secs(30)).map(|_| Message::Tick));
        }
        Subscription::batch(subs)
    }

    fn update(&mut self, msg: Message) -> app::Task<Message> {
        match msg {
            Message::Clip(text) => {
                if self.history.push(&text, history::now_secs()) { self.persist(); }
            }
            Message::Pointer(id, hov, prs) if self.core.main_window_id() == Some(id) => {
                if !hov || prs.is_none() { self.hovered = hov; }
                if let Some(p) = prs { self.pressed = p; }
            }
            Message::Pointer(..) => {}
            Message::MainLeftPress(id, ignored) if self.core.main_window_id() == Some(id) => {
                self.hovered = true;
                self.pressed = true;
                if ignored {
                    return self.update(Message::TogglePopup);
                }
            }
            Message::MainLeftPress(..) => {}
            Message::Tick => self.now = history::now_secs(),
            Message::PopupClosed(id) if self.popup == Some(id) => self.popup = None,
            Message::PopupClosed(_) => {}
            Message::TogglePopup => {
                if self.popup.is_some() { return ui::destroy_popup(self.popup.take()); }
                self.now = history::now_secs();
                return surface::surface_task(surface::action::app_popup(
                    |_| surface::action::LiveSettings { blur: Some(false), ..Default::default() },
                    |app: &mut Self| {
                        let (new_id, pm) = (window::Id::unique(), PanelMetrics::for_height(app.panel_height));
                        app.popup = Some(new_id);
                        let s = app.core.applet.get_popup_settings(app.core.main_window_id().unwrap(), new_id, None, None, None);
                        ui::configure_taskbar_popup(s, Limits::NONE.min_width(POPUP_W as f32).max_width(POPUP_W as f32).min_height(1.0).max_height(POPUP_MAX_H),
                            true, Rectangle { x: 0, y: 0, width: pm.tray_slot_w.round() as i32, height: pm.bar_h.round() as i32 },
                            TASKBAR_POPUP_GAP_PX, (Anchor::Top, Gravity::Top))
                    },
                    Some(Box::new(|app: &Self| Element::from(app.view_flyout()).map(cosmic::Action::App))),
                ));
            }
            Message::Copy(id) => {
                if let Some(e) = self.history.get(id) { watch::copy_to_clipboard(&e.text); }
                return ui::destroy_popup(self.popup.take());
            }
            Message::TogglePin(id) => { self.history.toggle_pin(id); self.persist(); }
            Message::Delete(id) => { self.history.remove(id); self.persist(); }
            Message::Clear => { self.history.clear_unpinned(); self.persist(); }
            Message::PanelHeightChanged(h) => self.panel_height = h,
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let pm = PanelMetrics::for_height(self.panel_height);
        let (slot_w, bar_h, open) = (pm.tray_slot_w, pm.bar_h, self.popup.is_some());
        let px = if pm.small_icons { 14.0 } else { 18.0 };
        let icon = widget::icon::icon(widget::icon::from_svg_bytes(CLIPBOARD_SVG).symbolic(false)).size(px as u16);
        let btn = widget::button::custom(ui::centered(icon))
            .width(Length::Fixed(slot_w)).height(Length::Fixed(bar_h)).padding(0)
            .class(ui::btn_class(|_, _| ui::btn_style(None, Color::TRANSPARENT, 0.0, 0.0, None)))
            .on_press(Message::TogglePopup);
        // Keep the stack structure invariant across hover/open transitions so iced's Tree::diff
        // never resets button state when a grab popup closes under a stationary pointer.
        let bg: Element<'_, Message> = if self.hovered || self.pressed || open {
            image(ui::tray_hover_handle(slot_w.round().max(1.0) as u32, bar_h.round().max(1.0) as u32, self.pressed || open))
                .width(Length::Fixed(slot_w)).height(Length::Fixed(bar_h)).filter_method(image::FilterMethod::Nearest).into()
        } else {
            widget::space::horizontal().width(Length::Fixed(slot_w)).height(Length::Fixed(bar_h)).into()
        };
        let slot: Element<'_, Message> = stack(vec![bg, btn.into()]).width(Length::Fixed(slot_w)).height(Length::Fixed(bar_h)).into();
        self.core.applet.autosize_window(slot).into()
    }

    fn view_window(&self, _: window::Id) -> Element<'_, Message> { self.view_flyout() }
}
