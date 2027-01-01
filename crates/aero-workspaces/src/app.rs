// SPDX-License-Identifier: GPL-3.0-only
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use aero_common::glass_tile::{BLOOM_STEPS, CLICK_PEAK_GLOW, GlassTileState, TileGlow, click_sparkle_at, click_sparkle_done, render_glass_tile_rgba_ex, render_workspaces_icon_active_rgba, resting_glow, step_hover_glow};
use aero_common::prelude::*;
use aero_common::preview_layout::{preview_card_colors, preview_card_visual, preview_close_button, preview_corner_overlay, preview_thumb_frame_class};
use aero_common::puck::{self, PuckMetrics};
use aero_common::workspace_preview::{POPOVER_CLOSE_GRACE_MS, WorkspacePopoverLayout, hover_open_delay_ms, workspace_popover_layout};
use aero_common::{define_config_watch, write_atomic};
use cctk::wayland_protocols::ext::workspace::v1::client::ext_workspace_handle_v1::ExtWorkspaceHandleV1;
use cosmic::cosmic_config::ConfigGet;
use cosmic::iced::widget::image::FilterMethod;
use cosmic::iced::{time, window};

use crate::wayland::{self, WaylandRequest, WaylandUpdate, WorkspaceEntry};

const WORKSPACE_OVERLAY_BUS_NAME: &str = "com.system76.CosmicWorkspaces";
const WORKSPACE_OVERLAY_OBJECT_PATH: &str = "/com/system76/CosmicWorkspaces";

async fn request_workspace_overlay_show() -> Result<(), zbus::Error> {
    let conn = zbus::Connection::session().await?;
    let proxy = zbus::Proxy::new(
        &conn,
        WORKSPACE_OVERLAY_BUS_NAME,
        WORKSPACE_OVERLAY_OBJECT_PATH,
        WORKSPACE_OVERLAY_BUS_NAME,
    )
    .await?;
    proxy.call::<_, _, ()>("Show", &()).await
}

/// Show the running COSMIC workspace overlay through its D-Bus interface, launching the
/// session service first when it is not yet on the bus.
async fn show_workspace_overlay() {
    if request_workspace_overlay_show().await.is_ok() {
        return;
    }
    if let Err(e) = aero_common::process::spawn_and_reap(&mut std::process::Command::new("cosmic-workspaces")) {
        tracing::warn!("aero-workspaces: failed to start cosmic-workspaces: {e}");
        return;
    }
    for _ in 0..20 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        if request_workspace_overlay_show().await.is_ok() {
            return;
        }
    }
    tracing::warn!("aero-workspaces: cosmic-workspaces did not expose Show on the session bus");
}

pub const CONFIG_ID: &str = "com.aerospace.AeroWorkspaces";
const HIDE_KEY: &str = "hide_inactive";
/// Logical tile geometry on the 40 px Superbar (mockup Option A: 28 px tiles, 3 px gaps).
const GAP: f32 = 3.0;
const GLOW_PAD: u32 = 0;
/// Collapsed workspaces icon edge on the 40 px Superbar.
const ICON_PX: f32 = 24.0;
/// Right-click menu width: wide enough for the "Hide Inactive" row.
const MENU_WIDTH: u32 = 180;
/// Left/right inset of the expanded tile strip inside the applet surface.
const EXPANDED_PAD_X: f32 = 5.0;
/// Expanded strip and collapsed icon show individual workspaces up to this many; above it the
/// applet shows the overflow icon (three panes + `+`) that opens the COSMIC workspace switcher.
const MAX_INLINE: usize = 4;
/// Right-click menu row height (libcosmic menu::menu_button) and the menu card padding.
const MENU_ROW_H: u32 = 36;
const MENU_PAD: u32 = 4;

type TileKey = (u32, u32, GlassTileState, u8, u8, u8, [u8; 3], bool);
static TILE_CACHE: LazyLock<Mutex<HashMap<TileKey, image::Handle>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static ICON_CACHE: LazyLock<Mutex<HashMap<(u32, [u8; 3], usize, usize), image::Handle>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Latest pointer position over the applet body, recorded without publishing a message so pointer motion never redraws.
static POINTER: Mutex<(f32, f32)> = Mutex::new((0.0, 0.0));
static MAIN_WINDOW: Mutex<Option<window::Id>> = Mutex::new(None);

define_config_watch!(HideInactiveWatch, "hide_inactive", bool, |c| c.get::<bool>(HIDE_KEY).unwrap_or(false));

fn config_dir() -> std::path::PathBuf { aero_common::pins::xdg_config_dir().join("cosmic").join(CONFIG_ID).join("v1") }

fn env_flag(name: &str) -> Option<bool> {
    std::env::var(name).ok().map(|s| matches!(s.trim(), "1" | "true" | "yes" | "on"))
}

fn save_key(key: &str, v: impl std::fmt::Display) {
    if let Err(e) = write_atomic(&config_dir().join(key), &format!("{v}\n")) { tracing::warn!("aero-workspaces: failed to save {key}: {e}"); }
}
fn load_hide_inactive() -> bool {
    env_flag("AERO_WORKSPACES_HIDE_INACTIVE")
        .unwrap_or_else(|| aero_common::load_ron_or_default(&config_dir().join(HIDE_KEY)))
}

/// Tile edge for a panel height: 28 px on the 40 px Superbar, proportional otherwise.
pub fn tile_size(bar_h: f32) -> f32 { (bar_h - 12.0).clamp(16.0, 34.0).round() }

/// Number of workspaces the applet represents: always the live compositor list (at least one).
pub fn shown_count(live: usize) -> usize { live.max(1) }

/// Expanded mode shows one tile per workspace up to [`MAX_INLINE`]; above that it shows the
/// overflow icon.
pub fn expanded_overflow(live: usize) -> bool { live > MAX_INLINE }

/// Click intent for the applet body: the overlay opens only from the collapsed icon in
/// Hide Inactive mode. Tiles switch directly; strip gaps and the overflow icon do nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BodyPress { None, Overlay, Activate(usize) }

fn body_press(hide_inactive: bool, tile: Option<usize>) -> BodyPress {
    if hide_inactive { BodyPress::Overlay }
    else if let Some(idx) = tile { BodyPress::Activate(idx) }
    else { BodyPress::None }
}

/// Panes drawn in the collapsed / overflow icon for `live` workspaces (capped at four; the
/// renderer turns the fourth into a `+` above four).
#[cfg(test)]
pub fn icon_panes(live: usize) -> usize { live.clamp(1, 4) }

/// Next workspace index when cycling by step (+1 / -1) with wraparound.
pub fn cycle_index(active: usize, len: usize, step: i32) -> Option<usize> {
    if len == 0 { return None; }
    Some((active as i32 + step).rem_euclid(len as i32) as usize)
}

/// Collapsed icon is badged when any workspace has urgency or background attention.
pub fn any_activity(entries: &[WorkspaceEntry]) -> bool { entries.iter().any(|w| w.attention || w.urgent) }

fn q(v: f32) -> u8 { (v.clamp(0.0, 1.0) * BLOOM_STEPS as f32).round() as u8 }
fn q_glow(v: f32) -> u8 { (v.clamp(0.0, CLICK_PEAK_GLOW) * BLOOM_STEPS as f32).round() as u8 }
fn tq(tint: [f32; 3]) -> [u8; 3] { tint.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8) }

fn tile_handle(tile_px: u32, scale_q: u32, state: GlassTileState, glow: TileGlow, tint: [f32; 3], occupied: bool) -> image::Handle {
    let scale = scale_q as f32 / 4.0;
    let (rq, iq, oq) = (q(glow.radius), q_glow(glow.inner), q_glow(glow.outer));
    let glow = TileGlow { radius: rq as f32 / BLOOM_STEPS as f32, inner: iq as f32 / BLOOM_STEPS as f32, outer: oq as f32 / BLOOM_STEPS as f32 };
    let side = (((tile_px + 2 * GLOW_PAD) as f32) * scale).round() as u32;
    ui::cached_rgba(&TILE_CACHE, (tile_px, scale_q, state, rq, iq, oq, tq(tint), occupied), 384, side, side, || render_glass_tile_rgba_ex(tile_px, GLOW_PAD, scale, state, glow, tint, occupied).2)
}

fn icon_handle(px: u32, tint: [f32; 3], count: usize, active: usize) -> image::Handle {
    ui::cached_rgba(&ICON_CACHE, (px, tq(tint), count.min(5), active.min(4)), 64, px * 4, px * 4, || render_workspaces_icon_active_rgba(px, 4.0, tint, count, active).2)
}

#[derive(Debug, Clone)]
pub enum Message {
    Wayland(WaylandUpdate),
    PanelHeight(u32),
    HideChanged(bool),
    ToggleHideInactive,
    NewWorkspace,
    Hover(Option<usize>),
    Move(f32),
    Activate(usize),
    Scroll(mouse::ScrollDelta),
    Frame(Instant),
    /// Pointer entered/left the applet body (collapsed icon or tile strip).
    BodyHover(bool),
    /// Pointer moved over the collapsed icon: engage hover if the enter was missed.
    BodyMotion,
    HoverOpenElapsed(Instant),
    CloseGraceElapsed(u64),
    PopupPointer(window::Id, bool),
    PopupClosed(window::Id),
    CardHover(Option<usize>),
    /// Preview card `[x]`: close/remove that workspace.
    CloseWorkspace(usize),
    /// Right-click on the applet body: open the custom right-click menu popup.
    OpenMenu,
    /// Pointer left the applet surface (Wayland leave): clear every hover state.
    SurfaceLeft(window::Id),
    /// Left click on the hide-inactive collapsed icon: open the full-screen workspace overlay.
    OpenOverlay,
    CaptureTick,
    Ignore,
}

/// Right-click menu popup owned by the applet.
#[derive(Debug, Clone, Copy)]
struct ContextMenuPopup { id: window::Id }

/// Click sparkle in flight: tile, start time, and the glow level it started from (no dip).
#[derive(Debug, Clone, Copy)]
struct Pulse { idx: usize, t0: Instant, start: f32 }

#[derive(Debug, Clone, Copy)]
struct Popover { id: window::Id, collapsed: bool, count: usize }

pub struct AeroWorkspaces {
    core: app::Core,
    tx: Option<cctk::sctk::reexports::calloop::channel::Sender<WaylandRequest>>,
    workspaces: Vec<WorkspaceEntry>,
    hide_inactive: bool,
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
    body_hovered: bool,
    collapsed_hovered: bool,
    popover: Option<Popover>,
    popup_hovered: bool,
    card_hovered: Option<usize>,
    hover_token: u64,
    pending_open: Option<Instant>,
    previews: HashMap<ExtWorkspaceHandleV1, image::Handle>,
    context_menu: Option<ContextMenuPopup>,
}

impl AeroWorkspaces {
    fn send(&self, req: WaylandRequest) { if let Some(tx) = &self.tx { let _ = tx.send(req); } }

    fn shown(&self) -> usize { shown_count(self.workspaces.len()) }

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
            Some(p) if p.idx == idx => click_sparkle_at(aero_common::animation::elapsed_ms_f32(p.t0, now), p.start),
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
        self.pulse.is_some() || (!self.hide_inactive && (0..self.shown()).any(|i| {
            let target = if self.hovered == Some(i) { 1.0 } else { 0.0 };
            (self.hover_t.get(i).copied().unwrap_or(0.0) - target).abs() > 0.001
        }))
    }

    fn request_captures(&self) {
        let hs: Vec<_> = self.workspaces.iter().map(|w| w.handle.clone()).collect();
        if !hs.is_empty() { self.send(WaylandRequest::Capture(hs)); }
    }

    fn menu_height(&self) -> u32 { 2 * MENU_PAD + 2 * MENU_ROW_H }

    fn close_menu(&mut self) -> app::Task<Message> {
        ui::destroy_popup(self.context_menu.take().map(|m| m.id))
    }

    /// Expanded mode with more than four workspaces: the strip is replaced by the overflow icon.
    fn overflow(&self) -> bool { !self.hide_inactive && expanded_overflow(self.workspaces.len()) }

    /// The applet body is a single icon (collapsed mode, or expanded overflow).
    fn icon_mode(&self) -> bool { self.hide_inactive || self.overflow() }

    /// Open (or re-open at a new height) the right-click menu popup at anchor, a point in the applet surface.
    fn open_menu(&mut self, anchor: (i32, i32)) -> app::Task<Message> {
        let Some(parent) = self.core.main_window_id() else { return Task::none() };
        let close = ui::destroy_popup(self.context_menu.take().map(|m| m.id));
        let (w, h, id) = (MENU_WIDTH, self.menu_height(), window::Id::unique());
        self.context_menu = Some(ContextMenuPopup { id });
        let (ax, ay) = anchor;
        let open = surface::surface_task(surface::action::app_popup(
            |_| surface::action::LiveSettings { blur: Some(false), ..Default::default() },
            move |_: &mut Self| ui::anchored_popup_settings(parent, id, w, h, ax, ay),
            None,
        ));
        Task::batch([close, open])
    }

    fn menu_row<'a>(&self, label: String, msg: Message, indent: bool) -> Element<'a, Message> {
        let mut cells: Vec<Element<'a, Message>> = Vec::new();
        if indent { cells.push(widget::space::horizontal().width(Length::Fixed(14.0)).into()); }
        cells.push(widget::text::body(label).into());
        widget::container(widget::menu::menu_button(cells).on_press(msg)).height(Length::Fixed(MENU_ROW_H as f32)).into()
    }

    fn view_context_menu(&self) -> Element<'_, Message> {
        let mut rows: Vec<Element<'_, Message>> = Vec::new();
        let check = if self.hide_inactive { "☑ " } else { "☐ " };
        rows.push(self.menu_row(format!("{check}Hide Inactive"), Message::ToggleHideInactive, false));
        rows.push(self.menu_row("New Workspace".into(), Message::NewWorkspace, false));
        container(column::with_children(rows)).width(Length::Fill).height(Length::Fill).padding(MENU_PAD as u16)
            .class(popup_card_class()).into()
    }

    fn close_popover(&mut self) -> app::Task<Message> {
        self.popup_hovered = false;
        self.card_hovered = None;
        ui::destroy_popup(self.popover.take().map(|p| p.id))
    }

    fn strip_width(&self) -> f32 {
        let tile = tile_size(PanelMetrics::for_height(self.panel_height).bar_h);
        if self.icon_mode() { return ICON_PX + 12.0; }
        let shown = self.shown().min(MAX_INLINE) as f32;
        shown * tile + (shown - 1.0) * GAP + 2.0 * EXPANDED_PAD_X
    }

    fn open_popover(&mut self) -> app::Task<Message> {
        let Some(main) = self.core.main_window_id() else { return Task::none() };
        let collapsed = self.icon_mode();
        let count = self.shown().max(1);
        if let Some(p) = self.popover && p.collapsed == collapsed && p.count == count { self.request_captures(); return Task::none(); }
        let close = self.close_popover();
        self.request_captures();
        let l = workspace_popover_layout(count, collapsed);
        let (pw, ph) = (l.popup_w.round() as u32, l.popup_h.round() as u32);
        let bh = PanelMetrics::for_height(self.panel_height).bar_h.round() as i32;
        let bw = self.strip_width().round() as i32;
        let id = window::Id::unique();
        let open = surface::surface_task(surface::action::app_popup(
            |_| surface::action::LiveSettings { blur: Some(false), ..Default::default() },
            move |app: &mut Self| {
                app.popover = Some(Popover { id, collapsed, count });
                let s = app.core.applet.get_popup_settings(main, id, Some((pw, ph)), None, None);
                ui::configure_taskbar_popup(s, Limits::NONE.min_width(pw as f32).max_width(pw as f32).min_height(ph as f32).max_height(ph as f32), false, Rectangle { x: 0, y: 0, width: bw.max(24), height: bh }, TASKBAR_POPUP_GAP_PX, (Anchor::Top, Gravity::Top))
            }, None,
        ));
        Task::batch([close, open])
    }

    /// Schedule opening the preview popover after the 250 ms hover dwell.
    fn schedule_open(&mut self) -> app::Task<Message> {
        if self.popover.is_some() || self.pending_open.is_some() { return Task::none(); }
        self.pending_open = Some(Instant::now());
        Task::none()
    }

    fn schedule_close(&mut self) -> app::Task<Message> {
        self.pending_open = None;
        self.hover_token = self.hover_token.wrapping_add(1);
        if self.popover.is_none() { return Task::none(); }
        let tok = self.hover_token;
        Task::perform(async { tokio::time::sleep(Duration::from_millis(POPOVER_CLOSE_GRACE_MS)).await }, move |_| cosmic::Action::App(Message::CloseGraceElapsed(tok)))
    }

    fn tile<'a>(&'a self, idx: usize, tile: f32) -> Element<'a, Message> {
        let mut state = self.state_of(idx);
        // While the sparkle plays, draw the lit sheet even before the compositor reports the switch.
        if state == GlassTileState::Inactive && self.pulse.is_some_and(|p| p.idx == idx) { state = GlassTileState::Active; }
        let scale_q = (self.scale * 4.0).round().clamp(4.0, 16.0) as u32;
        let img_side = tile + 2.0 * GLOW_PAD as f32;
        let glow = self.tile_glow(idx, Instant::now());
        let occupied = self.workspaces.get(idx).is_some_and(|w| w.occupied);
        let img = image(tile_handle(tile.round() as u32, scale_q, state, glow, self.tint, occupied))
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

    fn collapsed_icon<'a>(&'a self, bar_h: f32) -> Element<'a, Message> {
        let px = ICON_PX.min(bar_h - 12.0).max(16.0);
        let px_u = px.round().max(1.0) as u32;
        let active = self.workspaces.iter().position(|w| w.active).unwrap_or(0);
        let icon = image(icon_handle(px_u, self.tint, self.workspaces.len(), active))
            .width(Length::Fixed(px)).height(Length::Fixed(px)).filter_method(FilterMethod::Linear);
        // Shared notification puck layer, always present with the same widget shape:
        // activity toggles only its bitmap, so attention updates never rebuild the icon tree.
        let puck = puck::badge_in_box::<Message>(px, PuckMetrics::scaled_to_icon(px_u as f32), any_activity(&self.workspaces));
        let icon_box = stack(vec![icon.into(), puck]).width(Length::Fixed(px)).height(Length::Fixed(px));
        let slot_w = px + 12.0;
        let body = container(icon_box).width(Length::Fixed(slot_w)).height(Length::Fixed(bar_h)).align_x(Horizontal::Center).align_y(Vertical::Center);
        let content = ui::tray_hover_slot(slot_w, bar_h, self.collapsed_hovered || self.popover.is_some(), false, body);
        let area = mouse_area(content)
            .on_enter(Message::BodyHover(true))
            // Pointer motion over the collapsed icon also counts as hover: the panel can deliver
            // motion without a fresh enter (e.g. after the icon replaces the expanded strip), and
            // the expanded strip already opens its preview from motion via Message::Move.
            .on_move(|_| Message::BodyMotion)
            .on_exit(Message::BodyHover(false));
        match body_press(self.hide_inactive, None) {
            BodyPress::Overlay => area.on_press(Message::OpenOverlay).into(),
            _ => area.into(),
        }
    }

    fn view_popover(&self, p: &Popover) -> Element<'_, Message> {
        let l: WorkspacePopoverLayout = workspace_popover_layout(p.count, p.collapsed);
        let cards: Vec<Element<'_, Message>> = (0..p.count).map(|i| self.preview_card(i, &l)).collect();
        let mut rows: Vec<Element<'_, Message>> = Vec::new();
        let mut rest = cards;
        while !rest.is_empty() {
            let tail = rest.split_off(rest.len().min(l.cols.max(1)));
            rows.push(row::with_children(rest).spacing(l.gap).into());
            rest = tail;
        }
        let grid = column::with_children(rows).spacing(l.gap);
        mouse_area(grid).on_enter(Message::PopupPointer(p.id, true)).on_exit(Message::PopupPointer(p.id, false)).into()
    }

    fn preview_card<'a>(&'a self, idx: usize, l: &WorkspacePopoverLayout) -> Element<'a, Message> {
        let ws = self.workspaces.get(idx);
        let active = ws.is_some_and(|w| w.active);
        let attention = ws.is_some_and(|w| w.attention || w.urgent);
        let hovered = self.card_hovered == Some(idx);
        let media: Element<'a, Message> = match ws.and_then(|w| self.previews.get(&w.handle)) {
            Some(h) => image(h.clone()).width(Length::Fixed(l.thumb_w)).height(Length::Fixed(l.thumb_h)).content_fit(cosmic::iced::ContentFit::Cover).into(),
            // Fallback when no live capture is available: clean miniature glass desktop with a window silhouette.
            None => {
                let occupied = ws.is_some_and(|w| w.occupied);
                let mut layers: Vec<Element<'a, Message>> = Vec::new();
                if occupied {
                    let mini = container(widget::space::horizontal()).width(Length::Fixed(l.thumb_w * 0.46)).height(Length::Fixed(l.thumb_h * 0.52))
                        .class(ui::box_class(Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.22))), Color::from_rgba(1.0, 1.0, 1.0, 0.7), 1.0, 1.5));
                    layers.push(container(mini).width(Length::Fill).height(Length::Fill).align_x(Horizontal::Center).align_y(Vertical::Center).into());
                }
                container(stack(layers).width(Length::Fixed(l.thumb_w)).height(Length::Fixed(l.thumb_h)))
                    .width(Length::Fixed(l.thumb_w)).height(Length::Fixed(l.thumb_h))
                    .class(ui::box_class(Some(ui::vgrad(&[(0.0, accent_shade(Color::WHITE, self.tint, 0.55, 0.55)), (1.0, accent_shade(Color::BLACK, self.tint, 0.65, 0.55))])), Color::TRANSPARENT, 0.0, 1.0)).into()
            }
        };
        // No header bar: the workspace number (top-left) and the shared small red [x] (top-right) overlay the frame.
        let num = preview_corner_overlay(ui::shadow_txt1((idx + 1).to_string(), 11.0, true, (1.0, 1.0), 0.9, false), l.thumb_w, l.thumb_h, false);
        let mut layers: Vec<Element<'a, Message>> = vec![media, num];
        if ws.is_some() { layers.push(preview_corner_overlay(preview_close_button(Message::CloseWorkspace(idx)), l.thumb_w, l.thumb_h, true)); }
        // Activity / urgency shades the preview card border orange; other states share preview_card_colors.
        let (bg, border, tc) = if attention {
            let warn = PopupColors::active().warning;
            (
                ui::vgrad(&[(0.0, mix_color(Color::WHITE, warn, 0.62, 0.30)), (1.0, mix_color(Color::BLACK, warn, 0.85, 0.26))]),
                Color::from_rgba(warn.r, warn.g, warn.b, 0.95),
                Color::from_rgba(1.0, 1.0, 1.0, AERO_BEVEL_WHITE_ALPHA),
            )
        } else {
            preview_card_colors(preview_card_visual(active, hovered), self.tint)
        };
        let tf = container(stack(layers).width(Length::Fixed(l.thumb_w)).height(Length::Fixed(l.thumb_h)))
            .padding(1).class(preview_thumb_frame_class(tc));
        let card = container(tf)
            .width(Length::Fixed(l.card_w)).height(Length::Fixed(l.card_h)).padding(4)
            .class(ContainerClass::custom(move |_| container::Style { background: Some(bg), border: Border { color: border, width: if attention { 1.5 } else { 1.0 }, radius: Radius::from(4.0) }, shadow: Shadow::default(), ..Default::default() }));
        mouse_area(card)
            .on_enter(Message::CardHover(Some(idx)))
            .on_exit(Message::CardHover(if hovered { None } else { self.card_hovered }))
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
            core, tx: None, workspaces: Vec::new(), hide_inactive: load_hide_inactive(), panel_height: panel_height_px(),
            hovered: None, hover_t: Vec::new(), last_frame: None, last_scroll: None, pending_activate: None, pulse: None, last_active: None, scale,
            tint: aero_common::dwm::system_accent_rgb(live_system_theme().cosmic()),
            body_hovered: false, collapsed_hovered: false, popover: None, popup_hovered: false, card_hovered: None, hover_token: 0, pending_open: None, previews: HashMap::new(),
            context_menu: None,
        }, sync_live_theme_task())
    }

    fn system_theme_update(&mut self, _: &[&'static str], t: &cosmic::cosmic_theme::Theme) -> app::Task<Message> {
        self.tint = aero_common::dwm::system_accent_rgb(t);
        app::Task::none()
    }

    fn system_theme_mode_update(&mut self, _: &[&'static str], _: &cosmic::cosmic_theme::ThemeMode) -> app::Task<Message> {
        self.tint = aero_common::dwm::system_accent_rgb(live_system_theme().cosmic());
        app::Task::none()
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> { Some(cosmic::applet::style()) }

    fn on_close_requested(&self, id: window::Id) -> Option<Message> { Some(Message::PopupClosed(id)) }

    fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            wayland::subscription().map(Message::Wayland),
            panel_size_subscription().map(Message::PanelHeight),
            HideInactiveWatch::subscription(CONFIG_ID).map(Message::HideChanged),
        ];
        if self.animating() { subs.push(time::every(Duration::from_millis(16)).map(Message::Frame)); }
        if self.popover.is_some() { subs.push(time::every(Duration::from_millis(700)).map(|_| Message::CaptureTick)); }
        if self.pending_open.is_some() { subs.push(time::every(Duration::from_millis(25)).map(Message::HoverOpenElapsed)); }
        subs.push(cosmic::iced::event::listen_with(|ev, _, id| {
            if let Event::Mouse(mouse::Event::CursorMoved { position }) = ev && Some(id) == MAIN_WINDOW.lock().unwrap_or_else(|e| e.into_inner()).as_ref().copied() {
                *POINTER.lock().unwrap_or_else(|e| e.into_inner()) = (position.x, position.y);
            }
            // Wayland pointer leave on the applet surface: widget `on_exit` does not always fire when
            // the pointer jumps straight from the applet onto the desktop, so reset hover here.
            if matches!(ev, Event::Mouse(mouse::Event::CursorLeft)) { return Some(Message::SurfaceLeft(id)); }
            None
        }));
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
                if let Some(p) = self.popover && p.count != self.shown().max(1) { return self.open_popover(); }
            }
            Message::Wayland(WaylandUpdate::Preview { workspace, width, height, rgba }) => {
                self.previews.insert(workspace, image::Handle::from_rgba(width, height, rgba.to_vec()));
            }
            Message::PanelHeight(h) => self.panel_height = h,
            Message::HideChanged(v) => {
                if env_flag("AERO_WORKSPACES_HIDE_INACTIVE").is_none() && v != self.hide_inactive {
                    self.hide_inactive = v;
                    return self.close_popover();
                }
            }
            Message::ToggleHideInactive => {
                self.hide_inactive = !self.hide_inactive;
                save_key(HIDE_KEY, self.hide_inactive);
                self.hovered = None;
                let close_menu = if self.context_menu.is_some() { self.close_menu() } else { Task::none() };
                return Task::batch([close_menu, self.close_popover()]);
            }
            Message::NewWorkspace => {
                let close_menu = if self.context_menu.is_some() { self.close_menu() } else { Task::none() };
                let close_preview = self.close_popover();
                self.send(WaylandRequest::CreateWorkspace);
                return Task::batch([close_menu, close_preview]);
            }
            Message::OpenMenu => {
                let p = *POINTER.lock().unwrap_or_else(|e| e.into_inner());
                let anchor = (p.0.round().max(0.0) as i32, p.1.round().max(0.0) as i32);
                let close_preview = self.close_popover();
                return Task::batch([close_preview, self.open_menu(anchor)]);
            }
            Message::Hover(h) => {
                self.hovered = h;
                self.last_frame = None;
                // A tile hover implies the pointer is over the strip (covers a missed body enter).
                if h.is_some() && !self.body_hovered { return self.update(Message::BodyHover(true)); }
            }
            Message::SurfaceLeft(id) => {
                if Some(id) == self.core.main_window_id() {
                    self.hovered = None;
                    self.last_frame = None;
                    self.collapsed_hovered = false;
                    if self.body_hovered { return self.update(Message::BodyHover(false)); }
                } else if self.popover.is_some_and(|p| p.id == id) {
                    self.popup_hovered = false;
                    self.card_hovered = None;
                    if !self.body_hovered { return self.schedule_close(); }
                }
            }
            Message::OpenOverlay => {
                if body_press(self.hide_inactive, None) != BodyPress::Overlay { return Task::none(); }
                self.pending_open = None;
                self.hovered = None;
                self.collapsed_hovered = false;
                let close = self.close_popover();
                let open = Task::perform(show_workspace_overlay(), |()| cosmic::Action::App(Message::Ignore));
                return Task::batch([close, open]);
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
                let from_popover = self.popover.is_some();
                self.start_pulse(i);
                self.activate_index(i);
                if from_popover { return self.close_popover(); }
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
            Message::BodyMotion => {
                if !self.body_hovered { return self.update(Message::BodyHover(true)); }
            }
            Message::BodyHover(h) => {
                self.body_hovered = h;
                if self.icon_mode() { self.collapsed_hovered = h; }
                if !h && self.hovered.is_some() { self.hovered = None; self.last_frame = None; }
                if h {
                    self.hover_token = self.hover_token.wrapping_add(1);
                    // Expanded strip: previews open on hover like the collapsed icon.
                    return self.schedule_open();
                }
                if !self.popup_hovered { return self.schedule_close(); }
            }
            Message::HoverOpenElapsed(now) => {
                if let Some(t0) = self.pending_open && self.body_hovered && now.duration_since(t0).as_millis() as u64 >= hover_open_delay_ms(self.icon_mode()) {
                    self.pending_open = None;
                    return self.open_popover();
                }
            }
            Message::CloseGraceElapsed(tok) => {
                if tok == self.hover_token && !self.body_hovered && !self.popup_hovered { return self.close_popover(); }
            }
            Message::PopupPointer(id, entered) => {
                if self.popover.is_some_and(|p| p.id == id) {
                    self.popup_hovered = entered;
                    if entered {
                        // Pointer is now over the popover surface, not the taskbar strip.
                        self.body_hovered = false;
                        self.hovered = None;
                        self.collapsed_hovered = false;
                        self.hover_token = self.hover_token.wrapping_add(1);
                    } else if !self.body_hovered {
                        return self.schedule_close();
                    }
                }
            }
            Message::PopupClosed(id) => {
                if self.popover.is_some_and(|p| p.id == id) { self.popover = None; self.popup_hovered = false; }
                if self.context_menu.is_some_and(|m| m.id == id) { self.context_menu = None; }
            }
            Message::CardHover(c) => self.card_hovered = c,
            Message::CloseWorkspace(i) => {
                if let Some(ws) = self.workspaces.get(i) { self.send(WaylandRequest::Remove(ws.handle.clone())); }
                self.card_hovered = None;
                if self.popover.is_some() { self.request_captures(); }
            }
            Message::CaptureTick => if self.popover.is_some() { self.request_captures(); },
            Message::Ignore => {}
        }
        app::Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let pm = PanelMetrics::for_height(self.panel_height);
        let body: Element<'_, Message> = if self.icon_mode() {
            self.collapsed_icon(pm.bar_h)
        } else {
            let tile = tile_size(pm.bar_h);
            let shown = self.shown().min(MAX_INLINE);
            let tiles: Vec<Element<'_, Message>> = (0..shown).map(|i| self.tile(i, tile)).collect();
            let tiles_row = row::with_children(tiles).spacing(GAP).align_y(Vertical::Center);
            let width = shown as f32 * tile + (shown as f32 - 1.0) * GAP;
            let strip = container(tiles_row).width(Length::Fixed(width)).height(Length::Fixed(pm.bar_h)).align_y(Vertical::Center);
            let padded = container(strip).width(Length::Fixed(width + 2.0 * EXPANDED_PAD_X)).height(Length::Fixed(pm.bar_h))
                .align_x(Horizontal::Center).align_y(Vertical::Center);
            let stride = tile + GAP;
            mouse_area(padded).on_move(move |pt| Message::Move((pt.x - EXPANDED_PAD_X) / stride))
                .on_enter(Message::BodyHover(true))
                .on_exit(Message::BodyHover(false))
                .into()
        };
        *MAIN_WINDOW.lock().unwrap_or_else(|e| e.into_inner()) = self.core.main_window_id();
        let body = mouse_area(body).on_scroll(Message::Scroll)
            .on_right_press(Message::OpenMenu);
        self.core.applet.autosize_window(body).into()
    }

    fn view_window(&self, id: window::Id) -> Element<'_, Message> {
        if let Some(p) = &self.popover && p.id == id { return self.view_popover(p); }
        if self.context_menu.is_some_and(|m| m.id == id) { return self.view_context_menu(); }
        widget::space::horizontal().into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shown_count_follows_live_list() {
        assert_eq!((shown_count(0), shown_count(2), shown_count(6)), (1, 2, 6));
    }
    #[test]
    fn expanded_overflow_starts_above_four_workspaces() {
        assert_eq!([1, 2, 3, 4, 5, 8].map(expanded_overflow), [false, false, false, false, true, true]);
        assert_eq!([0, 1, 3, 4, 7].map(icon_panes), [1, 1, 3, 4, 4]);
    }
    #[test]
    fn click_routing_opens_overlay_only_from_hide_inactive_icon() {
        assert_eq!(body_press(true, None), BodyPress::Overlay);
        assert_eq!(body_press(true, Some(2)), BodyPress::Overlay);
        assert_eq!(body_press(false, Some(0)), BodyPress::Activate(0));
        assert_eq!(body_press(false, Some(3)), BodyPress::Activate(3));
        assert_eq!(body_press(false, None), BodyPress::None);
    }
    #[test]
    fn cycle_wraps_both_directions() {
        assert_eq!((cycle_index(3, 4, 1), cycle_index(0, 4, -1), cycle_index(1, 4, 1), cycle_index(0, 0, 1)), (Some(0), Some(3), Some(2), None));
    }
    #[test]
    fn tile_is_28px_on_standard_superbar() {
        assert_eq!((tile_size(40.0), tile_size(30.0)), (28.0, 18.0));
    }
    #[test]
    fn hide_inactive_round_trips_through_config_file() {
        let dir = std::env::temp_dir().join(format!("aero-workspaces-hide-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(HIDE_KEY);
        write_atomic(&path, "true\n").unwrap();
        assert_eq!(ron::from_str::<bool>(std::fs::read_to_string(&path).unwrap().trim()).ok(), Some(true));
        write_atomic(&path, "false\n").unwrap();
        assert_eq!(ron::from_str::<bool>(std::fs::read_to_string(&path).unwrap().trim()).ok(), Some(false));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
