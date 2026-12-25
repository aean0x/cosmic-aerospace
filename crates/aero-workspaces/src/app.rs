// SPDX-License-Identifier: GPL-3.0-only
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use aero_common::glass_tile::{BLOOM_STEPS, GlassTileState, TileGlow, click_sparkle_at, click_sparkle_done, render_glass_tile_rgba, resting_glow, step_hover_glow};
use aero_common::prelude::*;
use aero_common::{define_config_watch, write_atomic};
use cosmic::cosmic_config::ConfigGet;
use cosmic::iced::widget::image::FilterMethod;
use cosmic::iced::{time, window};

use crate::wayland::{self, WaylandRequest, WaylandUpdate, WorkspaceEntry};

pub const CONFIG_ID: &str = "com.aerospace.AeroWorkspaces";
const COUNT_KEY: &str = "workspace_count";
/// Logical tile geometry on the 40 px Superbar (mockup Option A: 28 px tiles, 3 px gaps).
const GAP: f32 = 3.0;
const GLOW_PAD: u32 = 0;
const MAX_COUNT: u32 = 16;
const COUNT_CHOICES: [u32; 7] = [0, 2, 3, 4, 5, 6, 8];

static TILE_CACHE: LazyLock<Mutex<HashMap<(u32, u32, GlassTileState, u8, u8, u8, [u8; 3]), image::Handle>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

define_config_watch!(WorkspaceCountWatch, "workspace_count", u32, |c| c.get::<u32>(COUNT_KEY).unwrap_or(0));

fn config_dir() -> std::path::PathBuf { aero_common::pins::xdg_config_dir().join("cosmic").join(CONFIG_ID).join("v1") }

fn load_count() -> u32 {
    if let Some(v) = std::env::var("AERO_WORKSPACES_COUNT").ok().and_then(|s| s.trim().parse::<u32>().ok()) { return v.min(MAX_COUNT); }
    std::fs::read_to_string(config_dir().join(COUNT_KEY)).ok().and_then(|s| ron::from_str::<u32>(s.trim()).ok()).unwrap_or(0).min(MAX_COUNT)
}

fn save_count(n: u32) {
    if let Err(e) = write_atomic(&config_dir().join(COUNT_KEY), &format!("{n}\n")) { tracing::warn!("aero-workspaces: failed to save workspace_count: {e}"); }
}

/// Tile edge for a panel height: 28 px on the 40 px Superbar, proportional otherwise.
pub fn tile_size(bar_h: f32) -> f32 { (bar_h - 12.0).clamp(16.0, 34.0).round() }

/// Number of tiles shown: the live list, raised to the configured minimum when `count > 0`.
pub fn shown_count(live: usize, count: u32) -> usize { if count == 0 { live } else { live.max(count as usize) } }

/// Next workspace index when cycling by `step` (+1 / -1) with wraparound.
pub fn cycle_index(active: usize, len: usize, step: i32) -> Option<usize> {
    if len == 0 { return None; }
    Some((active as i32 + step).rem_euclid(len as i32) as usize)
}

fn q(v: f32) -> u8 { (v.clamp(0.0, 1.0) * BLOOM_STEPS as f32).round() as u8 }

fn tile_handle(tile_px: u32, scale_q: u32, state: GlassTileState, glow: TileGlow, tint: [f32; 3]) -> image::Handle {
    let tq = tint.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    let scale = scale_q as f32 / 4.0;
    let (rq, iq, oq) = (q(glow.radius), q(glow.inner), q(glow.outer));
    let glow = TileGlow { radius: rq as f32 / BLOOM_STEPS as f32, inner: iq as f32 / BLOOM_STEPS as f32, outer: oq as f32 / BLOOM_STEPS as f32 };
    ui::cached_rgba(&TILE_CACHE, (tile_px, scale_q, state, rq, iq, oq, tq), 256, {
        (((tile_px + 2 * GLOW_PAD) as f32) * scale).round() as u32
    }, (((tile_px + 2 * GLOW_PAD) as f32) * scale).round() as u32, || render_glass_tile_rgba(tile_px, GLOW_PAD, scale, state, glow, tint).2)
}

#[derive(Debug, Clone)]
pub enum Message {
    Wayland(WaylandUpdate),
    PanelHeight(u32),
    CountChanged(u32),
    SetCount(u32),
    Hover(Option<usize>),
    Move(f32),
    Activate(usize),
    Scroll(mouse::ScrollDelta),
    Frame(Instant),
    Surface(surface::Action<Message>),
}

/// Click sparkle in flight: tile, start time, and the glow level it started from (no dip).
#[derive(Debug, Clone, Copy)]
struct Pulse { idx: usize, t0: Instant, start: f32 }

pub struct AeroWorkspaces {
    core: app::Core,
    tx: Option<cctk::sctk::reexports::calloop::channel::Sender<WaylandRequest>>,
    workspaces: Vec<WorkspaceEntry>,
    count: u32,
    panel_height: u32,
    hovered: Option<usize>,
    hover_t: Vec<f32>,
    last_frame: Option<Instant>,
    last_scroll: Option<Instant>,
    pending_activate: Option<usize>,
    /// Tile playing the click illumination, with the time it was activated.
    pulse: Option<Pulse>,
    last_active: Option<usize>,
    scale: f32,
    /// Live COSMIC theme accent, used as the glass tint of every tile.
    tint: [f32; 3],
}

impl AeroWorkspaces {
    fn send(&self, req: WaylandRequest) { if let Some(tx) = &self.tx { let _ = tx.send(req); } }

    fn shown(&self) -> usize { shown_count(self.workspaces.len(), self.count) }

    fn activate_index(&mut self, idx: usize) {
        if let Some(ws) = self.workspaces.get(idx) {
            if !ws.active { self.send(WaylandRequest::Activate(ws.handle.clone())); }
        } else if idx < self.shown() {
            // Placeholder tile beyond the live list: grow the dynamic list, then activate.
            self.pending_activate = Some(idx);
            self.grow_toward(idx + 1);
        }
    }

    /// Ask the compositor for more workspaces by pinning the trailing empty workspace, which
    /// makes COSMIC append a new empty workspace after it.
    fn grow_toward(&self, target: usize) {
        if self.workspaces.len() >= target { return; }
        if let Some(last) = self.workspaces.last() && !last.pinned { self.send(WaylandRequest::Pin(last.handle.clone())); }
    }

    fn settle_pending(&mut self) {
        let shown = self.shown();
        if self.count > 0 && self.workspaces.len() < self.count as usize && self.workspaces.len() < shown {
            self.grow_toward(self.count as usize);
        }
        if let Some(idx) = self.pending_activate {
            if let Some(ws) = self.workspaces.get(idx) {
                self.pending_activate = None;
                if !ws.active { self.send(WaylandRequest::Activate(ws.handle.clone())); }
            } else {
                self.grow_toward(idx + 1);
            }
        }
    }

    fn state_of(&self, idx: usize) -> GlassTileState {
        match self.workspaces.get(idx) {
            Some(w) if w.active => GlassTileState::Active,
            Some(w) if w.urgent => GlassTileState::Urgent,
            _ => GlassTileState::Inactive,
        }
    }

    /// Glow the tile currently shows at rest (state + hover progress).
    fn resting(&self, idx: usize) -> f32 { resting_glow(self.state_of(idx), self.hover_t.get(idx).copied().unwrap_or(0.0)) }

    fn tile_glow(&self, idx: usize, now: Instant) -> TileGlow {
        match self.pulse {
            Some(p) if p.idx == idx => click_sparkle_at(now.duration_since(p.t0).as_secs_f32() * 1000.0, p.start),
            _ => TileGlow::uniform(self.resting(idx)),
        }
    }

    /// Begin the click sparkle from whatever glow the tile shows right now (minor hover glow included).
    fn start_pulse(&mut self, idx: usize) {
        let now = Instant::now();
        let start = match self.tile_glow(idx, now) {
            g if self.pulse.is_some_and(|p| p.idx == idx) => g.inner.max(g.outer),
            _ => self.resting(idx),
        };
        self.pulse = Some(Pulse { idx, t0: now, start });
        self.last_frame = None;
    }

    fn animating(&self) -> bool {
        self.pulse.is_some() || (0..self.shown()).any(|i| {
            let target = if self.hovered == Some(i) { 1.0 } else { 0.0 };
            (self.hover_t.get(i).copied().unwrap_or(0.0) - target).abs() > 0.001
        })
    }

    fn tile<'a>(&'a self, idx: usize, tile: f32) -> Element<'a, Message> {
        let ws = self.workspaces.get(idx);
        let _ = ws;
        let mut state = self.state_of(idx);
        // While the sparkle plays, draw the lit sheet even before the compositor reports the switch.
        if state == GlassTileState::Inactive && self.pulse.is_some_and(|p| p.idx == idx) { state = GlassTileState::Active; }
        let scale_q = (self.scale * 4.0).round().clamp(4.0, 16.0) as u32;
        let img_side = tile + 2.0 * GLOW_PAD as f32;
        let glow = self.tile_glow(idx, Instant::now());
        let img = image(tile_handle(tile.round() as u32, scale_q, state, glow, self.tint))
            .width(Length::Fixed(img_side)).height(Length::Fixed(img_side)).filter_method(FilterMethod::Linear);
        let face = container(img).width(Length::Fixed(img_side)).height(Length::Fixed(img_side));
        // Keep layout footprint at the tile size while the glow spills into the gaps.
        let slot = container(face).width(Length::Fixed(tile)).height(Length::Fixed(tile)).align_x(Horizontal::Center).align_y(Vertical::Center).clip(false);
        mouse_area(slot)
            .on_enter(Message::Hover(Some(idx)))
            .on_move(move |_| Message::Hover(Some(idx)))
            .on_exit(Message::Hover(if self.hovered == Some(idx) { None } else { self.hovered }))
            .on_press(Message::Activate(idx))
            .into()
    }
}

impl cosmic::Application for AeroWorkspaces {
    type Executor = cosmic::executor::Default;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = CONFIG_ID;

    fn core(&self) -> &app::Core { &self.core }
    fn core_mut(&mut self) -> &mut app::Core { &mut self.core }

    fn init(core: app::Core, _: ()) -> (Self, app::Task<Message>) {
        let scale = 4.0; // tiles are rasterised at 4x and downsampled linearly, crisp at any output scale
        (Self {
            core, tx: None, workspaces: Vec::new(), count: load_count(), panel_height: panel_height_px(),
            hovered: None, hover_t: Vec::new(), last_frame: None, last_scroll: None, pending_activate: None, pulse: None, last_active: None, scale,
            tint: aero_common::dwm::system_accent_rgb(cosmic::theme::system_preference().cosmic()),
        }, app::Task::none())
    }

    fn system_theme_update(&mut self, _: &[&'static str], t: &cosmic::cosmic_theme::Theme) -> app::Task<Message> {
        self.tint = aero_common::dwm::system_accent_rgb(t);
        app::Task::none()
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> { Some(cosmic::applet::style()) }

    fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            wayland::subscription().map(Message::Wayland),
            panel_size_subscription().map(Message::PanelHeight),
            WorkspaceCountWatch::subscription(CONFIG_ID).map(Message::CountChanged),
        ];
        if self.animating() { subs.push(time::every(Duration::from_millis(16)).map(Message::Frame)); }
        Subscription::batch(subs)
    }

    fn update(&mut self, msg: Message) -> app::Task<Message> {
        match msg {
            Message::Wayland(WaylandUpdate::Ready(tx)) => { self.tx = Some(tx); self.settle_pending(); }
            Message::Wayland(WaylandUpdate::Workspaces(list)) => {
                self.workspaces = list;
                let active = self.workspaces.iter().position(|w| w.active);
                if active.is_some() && self.last_active.is_some() && active != self.last_active {
                    // Activated from elsewhere (scroll, keyboard, another tile): play the same glow-in.
                    if let Some(a) = active && self.pulse.is_none_or(|p| p.idx != a) { self.start_pulse(a); }
                }
                if active.is_some() { self.last_active = active; }
                self.hover_t.resize(self.shown(), 0.0);
                self.settle_pending();
            }
            Message::PanelHeight(h) => self.panel_height = h,
            Message::CountChanged(n) => {
                if std::env::var_os("AERO_WORKSPACES_COUNT").is_none() { self.count = n.min(MAX_COUNT); }
                self.hover_t.resize(self.shown(), 0.0);
                self.settle_pending();
            }
            Message::SetCount(n) => {
                self.count = n.min(MAX_COUNT);
                save_count(self.count);
                self.hover_t.resize(self.shown(), 0.0);
                self.settle_pending();
            }
            Message::Hover(h) => {
                self.hovered = h;
                self.last_frame = None;
            }
            Message::Move(pos) => {
                let idx = pos.floor().max(0.0) as usize;
                let frac = pos - pos.floor();
                let tile = tile_size(PanelMetrics::for_height(self.panel_height).bar_h);
                let on_tile = frac <= tile / (tile + GAP);
                let next = if on_tile && idx < self.shown() { Some(idx) } else { None };
                if next != self.hovered { return self.update(Message::Hover(next)); }
            }
            Message::Activate(i) => {
                self.start_pulse(i);
                self.activate_index(i);
            }
            Message::Scroll(delta) => {
                let y = match delta { mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. } => y };
                let now = Instant::now();
                if y.abs() > 0.01 && self.last_scroll.is_none_or(|p| now.duration_since(p) >= Duration::from_millis(90)) {
                    self.last_scroll = Some(now);
                    let active = self.workspaces.iter().position(|w| w.active).unwrap_or(0);
                    if let Some(next) = cycle_index(active, self.workspaces.len(), if y < 0.0 { 1 } else { -1 }) { self.activate_index(next); }
                }
            }
            Message::Frame(now) => {
                let dt = self.last_frame.map_or(0.016, |p| now.duration_since(p).as_secs_f32()).min(0.1);
                self.last_frame = Some(now);
                if let Some(p) = self.pulse && click_sparkle_done(now.duration_since(p.t0).as_secs_f32() * 1000.0) { self.pulse = None; }
                let shown = self.shown();
                self.hover_t.resize(shown, 0.0);
                for i in 0..shown {
                    let target = if self.hovered == Some(i) { 1.0 } else { 0.0 };
                    let t = &mut self.hover_t[i];
                    *t = step_hover_glow(*t, target > 0.5, dt * 1000.0);
                }
            }
            Message::Surface(a) => return surface::surface_task(a),
        }
        app::Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let pm = PanelMetrics::for_height(self.panel_height);
        let tile = tile_size(pm.bar_h);
        let shown = self.shown().max(1);
        let tiles: Vec<Element<'_, Message>> = (0..shown).map(|i| self.tile(i, tile)).collect();
        let row = row::with_children(tiles).spacing(GAP).align_y(Vertical::Center);
        let width = shown as f32 * tile + (shown as f32 - 1.0) * GAP;
        let body = container(row).width(Length::Fixed(width)).height(Length::Fixed(pm.bar_h)).align_y(Vertical::Center);
        let stride = tile + GAP;
        let area = mouse_area(body).on_scroll(Message::Scroll).on_move(move |pt| Message::Move(pt.x / stride)).on_exit(Message::Hover(None));
        let mut items = Vec::with_capacity(COUNT_CHOICES.len());
        for n in COUNT_CHOICES {
            let mark = if self.count == n { "● " } else { "   " };
            let label = if n == 0 { format!("{mark}Workspaces: follow compositor") } else { format!("{mark}Workspaces: at least {n}") };
            items.push(context_menu_item(label, Message::SetCount(n)));
        }
        let menu = win7_context_menu(area, items, self.core.main_window_id(), 230, |a| Message::Surface(a));
        self.core.applet.autosize_window(menu).into()
    }

    fn view_window(&self, _: window::Id) -> Element<'_, Message> { widget::space::horizontal().into() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shown_count_follows_live_list_or_configured_minimum() {
        assert_eq!((shown_count(2, 0), shown_count(2, 4), shown_count(6, 4)), (2, 4, 6));
    }
    #[test]
    fn cycle_wraps_both_directions() {
        assert_eq!((cycle_index(3, 4, 1), cycle_index(0, 4, -1), cycle_index(1, 4, 1), cycle_index(0, 0, 1)), (Some(0), Some(3), Some(2), None));
    }
    #[test]
    fn tile_is_28px_on_standard_superbar() {
        assert_eq!((tile_size(40.0), tile_size(30.0)), (28.0, 18.0));
    }
}
