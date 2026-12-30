// SPDX-License-Identifier: GPL-3.0-only
//! Windows 7 Aero Alt-Tab overlay: a centered `layer-shell` surface with exclusive keyboard grab,
//! the shared Aero preview glass frame with compositor background blur, live thumbnails, and a
//! per-window header row (small app icon + window title) matching the Superbar hover preview cards,
//! inside a glossy accent-tinted selection frame. Only real windows are listed.
//!
//! While the switcher is open, Aero Peek is live automatically: the keyboard-selected window stays
//! solid while every other window is glassed out. Hovering a tile overrides the preview with that
//! tile's window after a short dwell; leaving the tile, or stepping the keyboard selection, returns
//! the preview to the keyboard-selected window. Committing or canceling always clears Aero Peek.

use std::collections::HashMap;
use std::time::{Duration, Instant};
use aero_common::peek::{send_peek_clear, send_peek_window};

use aero_common::prelude::*;
use aero_common::preview_glass::{preview_glass_accent, preview_glass_frame};
use aero_common::preview_layout::{PREVIEW_HEADER_H, PREVIEW_HEADER_SPACING, PreviewCardVisual, preview_card_colors, preview_card_visual};
use cosmic::iced::platform_specific::shell::commands::blur as wayland_blur;
use cosmic::iced::{Point, Size};
use cosmic::iced::keyboard::{self, Key, key::Named};
use cosmic::iced::platform_specific::runtime::wayland::layer_surface::{IcedOutput, SctkLayerSurfaceSettings};
use cosmic::iced::platform_specific::shell::commands::layer_surface::{Anchor, KeyboardInteractivity, Layer, destroy_layer_surface};

use crate::mru::{self, Dir, Mru};
use crate::wayland::{self, WaylandRequest, WaylandUpdate, WinInfo};

const THUMB_W: f32 = 176.0;
const THUMB_H: f32 = 110.0;
const TILE_PAD: f32 = 7.0;
const TILE_W: f32 = THUMB_W + 2.0 * TILE_PAD + 2.0;
/// Tile content: preview-style header row above the thumbnail.
const TILE_H: f32 = PREVIEW_HEADER_H + PREVIEW_HEADER_SPACING + THUMB_H + 2.0 * TILE_PAD + 2.0;
const TILE_GAP: f32 = 6.0;
const PER_ROW: usize = 7;
const FRAME_PAD_H: f32 = 14.0;
const FRAME_PAD_V: f32 = 10.0;
/// Small app icon in each tile header, as on the Superbar hover preview cards.
const HEADER_ICON: u16 = 16;
/// Soft outer shadow margin around the glass frame.
const SHADOW_PAD: f32 = 14.0;
/// Dwell before hovering an Alt-Tab tile triggers Aero Peek on that window.
const HOVER_PEEK_DELAY_MS: u64 = 200;

#[derive(Debug, Clone)]
pub enum Message {
    Wayland(WaylandUpdate),
    Key(KeyEvent),
    /// The overlay layer surface exists; safe to commit the compositor blur rect.
    SurfaceReady(window::Id),
    Hover(Option<usize>),
    PeekDwellElapsed(u64),
    Click(usize),
}

#[derive(Debug, Clone)]
pub enum KeyEvent { Press(Key, keyboard::Modifiers), AltReleased }

struct Overlay { id: window::Id, windows: Vec<String>, selected: usize, opened: Instant, blurred: bool }


/// Live Aero Peek session for the open Alt-Tab overlay.
///
/// The preview target is the hovered tile once its dwell elapsed (hover override), otherwise the
/// keyboard-selected tile.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct AltTabPeekState {
    /// Hover dwell in progress: (entered at, tile index).
    pending: Option<(Instant, usize)>,
    /// Tile whose hover currently overrides the keyboard selection for the preview.
    hover_override: Option<usize>,
    /// Window id currently previewed through Aero Peek, if a peek was sent.
    shown: Option<String>,
    /// Keyboard-selected window id saved while a hover moved the tile selection, restored when the
    /// pointer leaves so the keyboard position survives a hover override.
    keyboard_before_hover: Option<String>,
}

impl AltTabPeekState {
    fn on_enter(&mut self, idx: usize, now: Instant) {
        self.pending = Some((now, idx));
    }

    /// Pointer left the tile or the overlay: drop any hover override.
    fn on_leave(&mut self) {
        self.pending = None;
        self.hover_override = None;
    }

    /// Keyboard selection changed: drop the hover override until the pointer moves to a tile again.
    fn on_keyboard_step(&mut self) {
        self.on_leave();
    }

    /// Promote a finished hover dwell to the active override. Returns true when the override changed.
    #[cfg(test)]
    fn poll(&mut self, now: Instant, hovered: Option<usize>) -> bool {
        let Some((since, idx)) = self.pending else { return false };
        if now.saturating_duration_since(since) < Duration::from_millis(HOVER_PEEK_DELAY_MS) {
            return false;
        }
        self.finish_dwell(hovered.filter(|&h| h == idx))
    }

    /// Promote a finished hover dwell to the active override. Returns true when the override changed.
    fn finish_dwell(&mut self, hovered: Option<usize>) -> bool {
        let Some((_, idx)) = self.pending.take() else { return false };
        if hovered != Some(idx) {
            return false;
        }
        let changed = self.hover_override != Some(idx);
        self.hover_override = Some(idx);
        changed
    }

    /// Tile index the live preview should show.
    fn target(&self, selected: usize, hovered: Option<usize>, len: usize) -> Option<usize> {
        if len == 0 {
            return None;
        }
        match self.hover_override {
            Some(h) if hovered == Some(h) && h < len => Some(h),
            _ => Some(selected.min(len - 1)),
        }
    }

    /// Remember the keyboard selection when a hover starts moving the tile selection.
    fn note_hover_selection(&mut self, keyboard_id: Option<&str>) {
        if self.keyboard_before_hover.is_none() {
            self.keyboard_before_hover = keyboard_id.map(str::to_string);
        }
    }

    /// Take back the saved keyboard selection (pointer left, or keyboard stepped).
    fn take_keyboard_selection(&mut self) -> Option<String> {
        self.keyboard_before_hover.take()
    }

    /// Record that a window is now previewed. Returns false when it already was.
    fn note_shown(&mut self, id: &str) -> bool {
        if self.shown.as_deref() == Some(id) {
            return false;
        }
        self.shown = Some(id.to_string());
        true
    }
}

pub struct AeroAltTab {
    core: app::Core,
    tx: Option<Sender>,
    windows: HashMap<String, WinInfo>,
    locales: Vec<String>,
    icon_names: HashMap<String, String>,
    icon_handles: HashMap<String, (widget::icon::Handle, widget::icon::Handle)>,
    mru: Mru,
    /// Currently focused window id, maintained from activation events and commits.
    focused: Option<String>,
    overlay: Option<Overlay>,
    hovered: Option<usize>,
    peek: AltTabPeekState,
    peek_dwell_seq: u64,
    thumbnails: HashMap<String, image::Handle>,
    accent: [f32; 3],
    follow_cosmic_accent: bool,
    /// Blur rect (surface coordinates) of the open overlay's glass frame.
    blur_rect: Option<(u32, u32)>,
}

type Sender = cosmic::cctk::sctk::reexports::calloop::channel::Sender<WaylandRequest>;

impl AeroAltTab {
    /// Put the tile selection back on the keyboard-selected window after a hover moved it.
    fn restore_keyboard_selection(&mut self) {
        let Some(id) = self.peek.take_keyboard_selection() else { return };
        if let Some(o) = self.overlay.as_mut() && let Some(i) = o.windows.iter().position(|w| *w == id) {
            o.selected = i;
        }
    }

    fn send(&self, req: WaylandRequest) { if let Some(tx) = &self.tx { let _ = tx.send(req); } }
    /// Index of the tile the live preview currently targets (hover override or keyboard selection).
    fn preview_target(&self) -> Option<usize> {
        let o = self.overlay.as_ref()?;
        self.peek.target(o.selected, self.hovered, o.windows.len())
    }

    /// Bring the compositor's Aero Peek in line with the current preview target while the overlay is open.
    fn sync_peek(&mut self) {
        if self.overlay.is_none() { return; }
        let target = self.preview_target()
            .and_then(|idx| self.overlay.as_ref().and_then(|o| o.windows.get(idx)).cloned())
            .and_then(|id| self.windows.get(&id).map(|w| (w.id.clone(), w.app_id.clone(), w.title.clone())));
        match target {
            Some((id, app_id, title)) => {
                if self.peek.note_shown(&id) {
                    send_peek_window(&id, &app_id, &title);
                    tracing::debug!("aero-alttab: live preview -> {id}");
                }
            }
            None => {
                if self.peek.shown.take().is_some() { send_peek_clear(); }
            }
        }
    }

    /// Always end Aero Peek when the switcher closes, so no window is left glassed out.
    fn end_peek(&mut self) {
        self.hovered = None;
        self.peek = AltTabPeekState::default();
        self.peek_dwell_seq = self.peek_dwell_seq.wrapping_add(1);
        send_peek_clear();
    }

    fn trigger(&mut self, dir: Dir) -> app::Task<Message> {
        if self.overlay.is_some() {
            self.restore_keyboard_selection();
            if let Some(o) = self.overlay.as_mut() { o.selected = mru::cycle(o.selected, o.windows.len(), dir); }
            self.hovered = None;
            self.peek.on_keyboard_step();
            self.peek_dwell_seq = self.peek_dwell_seq.wrapping_add(1);
            self.sync_peek();
            return Task::none();
        }
        // The first list entry is always the focused window, even if its activation event lags.
        if let Some(focused) = self.focused.clone() && self.windows.contains_key(&focused) {
            self.mru.promote(&focused);
        }
        let windows: Vec<String> = self.mru.order().to_vec();
        if windows.is_empty() { return Task::none(); }
        let selected = mru::initial_selection(windows.len(), dir);
        let id = window::Id::unique();
        let ids = windows.clone();
        let (w, h) = overlay_size(windows.len());
        self.blur_rect = Some((w, h));
        self.overlay = Some(Overlay { id, windows, selected, opened: Instant::now(), blurred: false });
        self.hovered = None;
        self.peek = AltTabPeekState::default();
        self.peek_dwell_seq = self.peek_dwell_seq.wrapping_add(1);
        self.sync_peek();
        self.send(WaylandRequest::Capture(ids));
        surface::surface_task(surface::action::app_layer_shell::<Self>(
            // Blur is requested explicitly once the layer surface exists (see `commit_blur`);
            // libcosmic applies live-settings blur before creating the surface, which can log
            // "Failed to find surface for blur action".
            |_| surface::action::LiveSettings { blur: Some(false), ..Default::default() },
            move |_| SctkLayerSurfaceSettings {
                id,
                layer: Layer::Overlay,
                keyboard_interactivity: KeyboardInteractivity::Exclusive,
                anchor: Anchor::empty(),
                output: IcedOutput::Active,
                namespace: "aero-alttab".into(),
                // `None` is sent as 1x1 by iced's layer-shell runtime, so size the surface explicitly.
                size: Some((Some(w), Some(h))),
                exclusive_zone: -1,
                ..Default::default()
            },
            Some(Box::new(|app: &Self| Element::from(app.view_overlay()).map(cosmic::Action::App))),
        ))
    }

    fn step(&mut self, dir: Dir) {
        self.restore_keyboard_selection();
        if let Some(o) = self.overlay.as_mut() { o.selected = mru::cycle(o.selected, o.windows.len(), dir); }
        self.hovered = None;
        self.peek.on_keyboard_step();
        self.peek_dwell_seq = self.peek_dwell_seq.wrapping_add(1);
        self.sync_peek();
    }

    /// Compositor background blur behind the glass frame (inset by the transparent shadow margin),
    /// committed once the overlay's `wl_surface` exists, like the Start menu popup.
    fn commit_blur(&mut self) -> app::Task<Message> {
        let Some(o) = self.overlay.as_mut() else { return Task::none() };
        if o.blurred { return Task::none(); }
        o.blurred = true;
        let (w, h) = self.blur_rect.unwrap_or((0, 0));
        let rect = Rectangle::new(
            Point::new(SHADOW_PAD, SHADOW_PAD),
            Size::new((w as f32 - 2.0 * SHADOW_PAD).max(1.0), (h as f32 - 2.0 * SHADOW_PAD).max(1.0)),
        );
        wayland_blur::blur(o.id, Some(vec![rect])).discard()
    }

    fn close(&mut self) -> app::Task<Message> {
        match self.overlay.take() {
            Some(o) => { self.end_peek(); self.blur_rect = None; destroy_layer_surface(o.id) }
            None => Task::none(),
        }
    }

    fn commit(&mut self) -> app::Task<Message> {
        let picked = self.overlay.as_ref().and_then(|o| o.windows.get(o.selected)).cloned();
        if let Some(id) = picked {
            // Promote synchronously so the next Alt-Tab opens with this window first and the
            // previously focused window second, independent of compositor activation event timing.
            self.mru.promote(&id);
            self.focused = Some(id.clone());
            self.send(WaylandRequest::Activate(id));
            if let Some(o) = &self.overlay { tracing::info!("aero-alttab: commit after {:.1} ms open", o.opened.elapsed().as_secs_f32() * 1000.0); }
        }
        self.close()
    }

    fn refresh_slots(&mut self) {
        let Some(o) = self.overlay.as_mut() else { return };
        let prev = o.windows.get(o.selected).cloned();
        o.windows = self.mru.order().to_vec();
        o.selected = mru::reselect_after_change(prev.as_ref(), &o.windows, o.selected);
        if let Some(h) = self.hovered && h >= o.windows.len() { self.hovered = None; self.peek.on_leave(); }
        if o.windows.is_empty() {
            self.hovered = None;
            self.peek = AltTabPeekState::default();
            send_peek_clear();
            return;
        }
        self.sync_peek();
    }

    fn title_of(&self, id: &str) -> String {
        self.windows.get(id).map(|w| if w.title.is_empty() { w.app_id.clone() } else { w.title.clone() }).unwrap_or_default()
    }

    fn icon_for(&self, id: &str, size: u16) -> Element<'static, Message> {
        let app_id = self.windows.get(id).map(|w| w.app_id.as_str()).unwrap_or("");
        let handle = if let Some((h16, h48)) = self.icon_handles.get(app_id) {
            match size {
                HEADER_ICON => h16.clone(),
                48 => h48.clone(),
                _ => {
                    let name = self.icon_names.get(app_id).map_or(app_id, String::as_str);
                    aero_common::icons::icon_handle(name, size, &[app_id, "application-x-executable"])
                }
            }
        } else {
            let fallback = aero_common::icons::app_icon_name(app_id, None);
            let name = self.icon_names.get(app_id).map_or(fallback.as_str(), String::as_str);
            aero_common::icons::icon_handle(name, size, &[app_id, "application-x-executable"])
        };
        widget::icon::icon(handle).size(size).into()
    }

    /// Glossy Aero glass selection frame matching the Superbar preview cards, tinted with the live accent.
    fn tile_frame<'a>(&self, content: Element<'a, Message>, selected: bool, hovered: bool) -> Element<'a, Message> {
        let visual = if selected { preview_card_visual(true, hovered) } else if hovered { PreviewCardVisual::Hovered } else { PreviewCardVisual::Normal };
        let (bg, border, _) = preview_card_colors(visual);
        let accent = self.accent;
        let tinted = matches!(visual, PreviewCardVisual::Active | PreviewCardVisual::ActiveHovered);
        let bg = if tinted { accent_glass(accent, if hovered { 0.40 } else { 0.32 }) } else { bg };
        let border = if tinted { lighten(accent, 0.55, 0.92) } else { border };
        let inner = container(content).width(Length::Fixed(TILE_W - 2.0)).height(Length::Fixed(TILE_H - 2.0)).padding(TILE_PAD)
            .align_x(Horizontal::Center).align_y(Vertical::Center)
            .class(ContainerClass::custom(move |_| container::Style {
                background: Some(bg),
                border: Border { color: border, width: 1.0, radius: Radius::from(4.0) },
                shadow: if tinted { Shadow { color: lighten(accent, 0.35, 0.55), offset: cosmic::iced::Vector::new(0.0, 0.0), blur_radius: 9.0 } } else { Shadow::default() },
                ..Default::default()
            }));
        // 1 px outer bevel line, as on the preview cards' crisp glass edge.
        container(inner).padding(1).class(ContainerClass::custom(move |_| container::Style {
            border: Border { color: Color::from_rgba(1.0, 1.0, 1.0, if tinted { 0.70 } else { 0.0 }), width: 1.0, radius: Radius::from(5.0) },
            ..Default::default()
        })).into()
    }

    /// One window tile: Superbar hover-preview header (16 px app icon + title) above the live thumbnail.
    fn tile(&self, idx: usize, id: &str, selected: bool) -> Element<'_, Message> {
        let hovered = self.hovered == Some(idx);
        let hdr = container(row::with_children(vec![
            self.icon_for(id, HEADER_ICON),
            ui::shadow_txt1(self.title_of(id), 11.5, false, (1.0, 1.0), 0.65, true),
        ]).spacing(5).align_y(Vertical::Center))
            .width(Length::Fixed(THUMB_W + 2.0)).height(Length::Fixed(PREVIEW_HEADER_H)).align_y(Vertical::Center);
        let media: Element<'_, Message> = if let Some(h) = self.thumbnails.get(id) {
            image(h.clone()).content_fit(cosmic::iced::ContentFit::Contain).width(Length::Fixed(THUMB_W)).height(Length::Fixed(THUMB_H)).into()
        } else {
            container(self.icon_for(id, 48)).width(Length::Fixed(THUMB_W)).height(Length::Fixed(THUMB_H)).align_x(Horizontal::Center).align_y(Vertical::Center).into()
        };
        let framed = container(media).padding(1).class(ui::box_class(Some(Background::Color(Color::from_rgba(0.03, 0.08, 0.14, 0.45))), Color::from_rgba(1.0, 1.0, 1.0, 0.36), 1.0, 2.0));
        let body = column::with_children(vec![hdr.into(), framed.into()]).spacing(PREVIEW_HEADER_SPACING).align_x(Horizontal::Center);
        mouse_area(container(self.tile_frame(body.into(), selected, hovered)).height(Length::Fixed(TILE_H + 2.0)).width(Length::Fixed(TILE_W + 2.0)))
            .on_enter(Message::Hover(Some(idx)))
            .on_exit(Message::Hover(None))
            .on_press(Message::Click(idx))
            .into()
    }

    fn view_overlay(&self) -> Element<'_, Message> {
        let Some(o) = &self.overlay else { return widget::space::horizontal().into() };
        let rows = mru::row_lengths(o.windows.len(), PER_ROW);
        let cols = rows.first().copied().unwrap_or(1).max(1);
        let mut grid = column::with_capacity(rows.len()).spacing(TILE_GAP).align_x(Horizontal::Center).height(Length::Fixed(rows.len() as f32 * (TILE_H + 2.0) + rows.len().saturating_sub(1) as f32 * TILE_GAP));
        let mut start = 0;
        let nrows = rows.len();
        for len in rows {
            let mut r = row::with_capacity(len).spacing(TILE_GAP);
            for idx in start..start + len { r = r.push(self.tile(idx, &o.windows[idx], idx == o.selected)); }
            grid = grid.push(r);
            start += len;
        }
        let content = container(grid).height(Length::Fixed(nrows as f32 * (TILE_H + 2.0) + nrows.saturating_sub(1) as f32 * TILE_GAP + 20.0)).align_x(Horizontal::Center);
        let frame_w = 2.0 * FRAME_PAD_H + cols as f32 * (TILE_W + 2.0) + (cols.saturating_sub(1)) as f32 * TILE_GAP + 2.0;
        let frame = preview_glass_frame(content, preview_glass_accent(self.follow_cosmic_accent, self.accent), Padding { top: FRAME_PAD_V, right: FRAME_PAD_H, bottom: FRAME_PAD_V + 4.0, left: FRAME_PAD_H }, frame_w, Some(overlay_size(o.windows.len()).1 as f32 - 2.0 * SHADOW_PAD));
        container(frame).padding(SHADOW_PAD).class(ContainerClass::custom(|_| container::Style {
            shadow: Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.38), offset: cosmic::iced::Vector::new(0.0, 4.0), blur_radius: 18.0 },
            ..Default::default()
        })).into()
    }
}

/// Layer-surface size for `n` tiles: glass frame plus the soft outer shadow margin.
fn overlay_size(n: usize) -> (u32, u32) {
    let rows = mru::row_lengths(n, PER_ROW);
    let cols = rows.first().copied().unwrap_or(1).max(1) as f32;
    let nrows = rows.len().max(1) as f32;
    let w = 2.0 * FRAME_PAD_H + cols * (TILE_W + 2.0) + (cols - 1.0) * TILE_GAP + 2.0 + 2.0 * SHADOW_PAD;
    let h = 2.0 * FRAME_PAD_V + 4.0 + nrows * (TILE_H + 2.0) + (nrows - 1.0) * TILE_GAP + 2.0 + 2.0 * SHADOW_PAD;
    (w.ceil() as u32, h.ceil() as u32)
}

fn lighten(c: [f32; 3], t: f32, a: f32) -> Color { Color::from_rgba(c[0] + (1.0 - c[0]) * t, c[1] + (1.0 - c[1]) * t, c[2] + (1.0 - c[2]) * t, a) }

/// Vertical glossy Aero glass gradient derived from the live accent (specular top, saturated base).
fn accent_glass(c: [f32; 3], alpha: f32) -> Background {
    ui::vgrad(&[
        (0.0, Color::from_rgba(c[0] + (1.0 - c[0]) * 0.85, c[1] + (1.0 - c[1]) * 0.85, c[2] + (1.0 - c[2]) * 0.85, alpha + 0.08)),
        (0.48, Color::from_rgba(c[0] + (1.0 - c[0]) * 0.35, c[1] + (1.0 - c[1]) * 0.35, c[2] + (1.0 - c[2]) * 0.35, alpha * 0.6)),
        (1.0, Color::from_rgba(c[0], c[1], c[2], alpha)),
    ])
}

impl cosmic::Application for AeroAltTab {
    type Executor = cosmic::executor::Default;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = "com.aerospace.AeroAltTab";

    fn core(&self) -> &app::Core { &self.core }
    fn core_mut(&mut self) -> &mut app::Core { &mut self.core }

    fn init(core: app::Core, _: ()) -> (Self, app::Task<Message>) {
        let accent = system_accent_rgb(cosmic::theme::active().cosmic());
        let locales = cosmic::desktop::fde::get_languages_from_env();
        (Self { core, tx: None, windows: HashMap::new(), locales, icon_names: HashMap::new(), icon_handles: HashMap::new(), mru: Mru::default(), focused: None, overlay: None, hovered: None, peek: AltTabPeekState::default(), peek_dwell_seq: 0, thumbnails: HashMap::new(), accent, follow_cosmic_accent: load_follow_cosmic_accent(), blur_rect: None }, Task::none())
    }

    fn system_theme_update(&mut self, _: &[&'static str], t: &cosmic::cosmic_theme::Theme) -> app::Task<Message> {
        self.accent = system_accent_rgb(t);
        Task::none()
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> {
        Some(cosmic::iced::theme::Style { background_color: Color::TRANSPARENT, text_color: Color::WHITE, icon_color: Color::WHITE })
    }

    fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            wayland::subscription().map(Message::Wayland),
            cosmic::iced::event::listen_with(|ev, _, id| match ev {
                Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => Some(Message::Key(KeyEvent::Press(key, modifiers))),
                Event::Keyboard(keyboard::Event::KeyReleased { key: Key::Named(Named::Alt), .. }) => Some(Message::Key(KeyEvent::AltReleased)),
                Event::Window(window::Event::Opened { .. }) => Some(Message::SurfaceReady(id)),
                Event::Mouse(mouse::Event::CursorLeft) => Some(Message::Hover(None)),
                _ => None,
            }),
        ];
        if self.peek.pending.is_some() {
            subs.push(
                cosmic::iced::time::every(Duration::from_millis(HOVER_PEEK_DELAY_MS))
                    .with(self.peek_dwell_seq)
                    .map(|(seq, _)| Message::PeekDwellElapsed(seq)),
            );
        }
        Subscription::batch(subs)
    }

    fn update(&mut self, msg: Message) -> app::Task<Message> {
        match msg {
            
            Message::Wayland(u) => match u {
                WaylandUpdate::Ready(tx) => self.tx = Some(tx),
                WaylandUpdate::Window(w) => {
                    self.mru.observe(&w.id, w.activated);
                    if w.activated { self.focused = Some(w.id.clone()); }
                    else if self.focused.as_deref() == Some(w.id.as_str()) { self.focused = None; }
                    if !self.icon_names.contains_key(&w.app_id) {
                        let name = aero_common::icons::desktop_icon_name_for_app(&self.locales, &w.app_id);
                        let h16 = aero_common::icons::icon_handle(&name, HEADER_ICON, &[w.app_id.as_str(), "application-x-executable"]);
                        let h48 = aero_common::icons::icon_handle(&name, 48, &[w.app_id.as_str(), "application-x-executable"]);
                        self.icon_handles.insert(w.app_id.clone(), (h16, h48));
                        self.icon_names.insert(w.app_id.clone(), name);
                    }
                    let is_new = self.windows.insert(w.id.clone(), w).is_none();
                    if is_new { self.refresh_slots(); }
                }
                WaylandUpdate::Closed(id) => {
                    self.mru.remove(&id);
                    if self.focused.as_deref() == Some(id.as_str()) { self.focused = None; }
                    self.windows.remove(&id);
                    self.thumbnails.remove(&id);
                    self.refresh_slots();
                }
                WaylandUpdate::Trigger(dir) => return self.trigger(dir),
                WaylandUpdate::Thumbnail { id, width, height, rgba } => {
                    self.thumbnails.insert(id, image::Handle::from_rgba(width, height, rgba.to_vec())); }
            },
            Message::Key(k) => {
                if self.overlay.is_none() { return Task::none(); }
                match k {
                    KeyEvent::AltReleased => return self.commit(),
                    KeyEvent::Press(key, m) => match key {
                        Key::Named(Named::Escape) => return self.close(),
                        Key::Named(Named::Enter) => return self.commit(),
                        Key::Named(Named::Tab) => self.step(if m.shift() { Dir::Prev } else { Dir::Next }),
                        Key::Named(Named::ArrowRight) | Key::Named(Named::ArrowDown) => self.step(Dir::Next),
                        Key::Named(Named::ArrowLeft) | Key::Named(Named::ArrowUp) => self.step(Dir::Prev),
                        _ => {}
                    },
                }
            }
            Message::SurfaceReady(id) => {
                if self.overlay.as_ref().is_some_and(|o| o.id == id) { return self.commit_blur(); }
            }
            Message::Hover(Some(idx)) if self.overlay.is_some() => {
                if self.hovered != Some(idx) {
                    let kbd = self.overlay.as_ref().and_then(|o| o.windows.get(o.selected)).cloned();
                    self.peek.note_hover_selection(kbd.as_deref());
                }
                if let Some(o) = self.overlay.as_mut() && idx < o.windows.len() { o.selected = idx; }
                if self.hovered == Some(idx) { return Task::none(); }
                self.hovered = Some(idx);
                self.peek.on_enter(idx, Instant::now());
                self.peek_dwell_seq = self.peek_dwell_seq.wrapping_add(1);
            }
            Message::Hover(_) => {
                self.hovered = None;
                self.restore_keyboard_selection();
                self.peek.on_leave();
                self.peek_dwell_seq = self.peek_dwell_seq.wrapping_add(1);
                self.sync_peek();
            }
            Message::PeekDwellElapsed(seq) if self.peek_dwell_seq == seq => {
                if self.peek.finish_dwell(self.hovered) { self.sync_peek(); }
            }
            Message::PeekDwellElapsed(_) => {}
            Message::Click(i) => {
                if let Some(o) = self.overlay.as_mut() && i < o.windows.len() { o.selected = i; }
                return self.commit();
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> { widget::space::horizontal().into() }
    fn view_window(&self, _: window::Id) -> Element<'_, Message> { self.view_overlay() }
}

#[cfg(test)]
mod alt_tab_peek_tests {
    use super::*;

    #[test]
    fn keyboard_selection_is_previewed_without_hover() {
        let p = AltTabPeekState::default();
        assert_eq!(p.target(1, None, 3), Some(1), "opening previews the keyboard-selected window");
        assert_eq!(p.target(2, None, 3), Some(2), "stepping Tab moves the preview with the keyboard selection");
        assert_eq!(p.target(0, None, 0), None);
    }

    #[test]
    fn hover_overrides_after_dwell_and_leaving_returns_to_keyboard_selection() {
        let mut p = AltTabPeekState::default();
        let t0 = Instant::now();
        p.on_enter(2, t0);
        assert!(!p.poll(t0 + Duration::from_millis(199), Some(2)), "must not peek before 200ms");
        assert_eq!(p.target(1, Some(2), 3), Some(1), "keyboard selection stays live during the dwell");
        // Moving to another tile resets the 200ms dwell timer.
        p.on_enter(0, t0 + Duration::from_millis(150));
        assert!(!p.poll(t0 + Duration::from_millis(349), Some(0)));
        assert!(p.poll(t0 + Duration::from_millis(350), Some(0)));
        assert_eq!(p.target(1, Some(0), 3), Some(0), "hover overrides the keyboard position");
        p.on_leave();
        assert_eq!(p.target(1, None, 3), Some(1), "leaving the tile returns to the keyboard selection");
    }

    #[test]
    fn keyboard_step_cancels_hover_override_until_pointer_moves_again() {
        let mut p = AltTabPeekState::default();
        let t0 = Instant::now();
        p.on_enter(2, t0);
        assert!(p.poll(t0 + Duration::from_millis(200), Some(2)));
        assert_eq!(p.target(0, Some(2), 3), Some(2));
        p.on_keyboard_step();
        assert_eq!(p.target(1, Some(2), 3), Some(1), "Tab returns the preview to the keyboard selection");
        p.on_enter(2, t0 + Duration::from_millis(500));
        assert!(p.poll(t0 + Duration::from_millis(700), Some(2)));
        assert_eq!(p.target(1, Some(2), 3), Some(2));
    }

    #[test]
    fn stale_dwell_for_a_tile_no_longer_hovered_is_ignored() {
        let mut p = AltTabPeekState::default();
        let t0 = Instant::now();
        p.on_enter(1, t0);
        assert!(!p.poll(t0 + Duration::from_millis(250), None));
        assert_eq!(p.target(0, None, 2), Some(0));
    }

    #[test]
    fn shown_window_is_deduplicated() {
        let mut p = AltTabPeekState::default();
        assert!(p.note_shown("a"));
        assert!(!p.note_shown("a"), "same target is not re-sent");
        assert!(p.note_shown("b"));
    }

    #[test]
    fn keyboard_selection_is_saved_once_across_hover_moves_and_restored() {
        let mut p = AltTabPeekState::default();
        p.note_hover_selection(Some("kbd"));
        p.note_hover_selection(Some("hovered-a"), );
        assert_eq!(p.take_keyboard_selection().as_deref(), Some("kbd"), "moving between tiles keeps the original keyboard selection");
        assert_eq!(p.take_keyboard_selection(), None);
    }
}
