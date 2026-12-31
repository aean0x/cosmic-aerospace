// SPDX-License-Identifier: GPL-3.0-only
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use aero_common::color::fallback_rgb_for_app_id;
use aero_common::define_config_watch;
use aero_common::panel::{COSMIC_PANEL_CONFIG_ID, panel_has_custom_center_or_trailing_left_applets, request_open_aero_settings};
use aero_common::minimize::{ButtonRect, diff_button_rects, send_minimize_lines};
use aero_common::peek::{send_peek_clear, send_peek_window};
use aero_common::pins::{load_pinned_tasks, save_pinned_tasks, toggle_pinned_task};
use aero_common::prelude::*;
use aero_common::task_menu::{TaskMenu, TaskMenuEntry, TASK_MENU_WIDTH};
use aero_common::tasks_config::AERO_TASKS_CONFIG_ID;
use cosmic_launch::gpu;
use cosmic::cctk::sctk::reexports::calloop;
use cosmic::cctk::toplevel_info::ToplevelInfo;
use cosmic::cctk::wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1;
use cosmic::cctk::wayland_protocols::ext::workspace::v1::client::ext_workspace_handle_v1::ExtWorkspaceHandleV1;
use cosmic::cosmic_config::ConfigGet;
use cosmic::desktop::{DesktopEntryData, fde};
use cosmic::iced::keyboard;
use cosmic_protocols::toplevel_info::v1::client::zcosmic_toplevel_handle_v1;

use crate::config::*;
use crate::hover::{
    HoverGlowState, HoverSlotSpan, group_preview_anchor, hover_frame_ms, hover_hit_test,
};
use crate::reorder::*;
use crate::task_button::{ButtonSpec, TilePosition, view_task_button, view_task_button_parts, wrap_shared_group_frame};
use aero_common::workspace_preview::PREVIEW_HOVER_OPEN_MS;
use aero_common::preview_layout::*;
use crate::urgency::{UrgencyTracker, WindowObservation, WindowStateFlags};
use crate::wayland::{WaylandRequest, WaylandUpdate};

static LEFT_BUTTON_DOWN: AtomicBool = AtomicBool::new(false);

static TASK_MENU_ID: LazyLock<widget::Id> = LazyLock::new(|| widget::Id::new("aero-tasks-task-menu-autosize"));
const CLOSE_GRACE_MS: u64 = 220;
const DRAG_THRESHOLD_PX: f32 = 6.0;
const GROUP_GAP: f32 = 2.0;

define_config_watch!(AppListFavorites, "favorites", Vec<String>, |c| c.get::<Vec<String>>("favorites").unwrap_or_default());
define_config_watch!(TasksConfigWatch, "combine_mode", String, |_c| format!("{:?}", load_tasks_config().combine_mode));

#[derive(Debug, Clone, Default, PartialEq)]
struct PanelPluginsWatch(bool);
impl cosmic::cosmic_config::CosmicConfigEntry for PanelPluginsWatch {
    const VERSION: u64 = 1;
    fn write_entry(&self, _: &cosmic::cosmic_config::Config) -> Result<(), cosmic::cosmic_config::Error> { Ok(()) }
    fn get_entry(_: &cosmic::cosmic_config::Config) -> Result<Self, (Vec<cosmic::cosmic_config::Error>, Self)> {
        Ok(Self(panel_has_custom_center_or_trailing_left_applets()))
    }
    fn update_keys<T: AsRef<str>>(&mut self, _: &cosmic::cosmic_config::Config, keys: &[T]) -> (Vec<cosmic::cosmic_config::Error>, Vec<&'static str>) {
        let mut updated = Vec::new();
        for key in ["plugins_center", "plugins_wings"] {
            if keys.iter().any(|k| k.as_ref() == key) { updated.push(key); }
        }
        if !updated.is_empty() { self.0 = panel_has_custom_center_or_trailing_left_applets(); }
        (Vec::new(), updated)
    }
}

fn is_window_visible_on_ws(w: &ToplevelInfo, ws: &HashSet<ExtWorkspaceHandleV1>) -> bool {
    ws.is_empty() || w.workspace.is_empty() || w.state.contains(&zcosmic_toplevel_handle_v1::State::Sticky) || w.workspace.iter().any(|x| ws.contains(x))
}

#[derive(Debug, Clone)]
pub struct TaskGroup {
    pub app_id: String, pub app_key: String, pub display_name: String, pub icon_name: String, pub dominant_rgb: [u8; 3],
    icon_16: widget::icon::Handle, icon_24: widget::icon::Handle, icon_menu_16: widget::icon::Handle,
    pub pinned: bool, pub desktop_entry: Option<DesktopEntryData>, pub windows: Vec<ToplevelInfo>, pub last_active_idx: usize,
}
impl TaskGroup {
    fn from_app(locales: &[String], app_id: String, fallback: String, pinned: bool, windows: Vec<ToplevelInfo>) -> Self {
        let entry = aero_common::icons::find_desktop_entry(locales, &app_id);
        let icon_name = entry.as_ref().map_or_else(
            || aero_common::icons::app_icon_name(&app_id, None),
            |e| aero_common::icons::icon_source_name(&e.icon, &app_id),
        );
        let display_name = entry.as_ref().map_or(fallback, |e| e.name.clone());
        let app_key = app_id.to_lowercase();
        let icon_16 = aero_common::icons::icon_handle(&icon_name, 16, &["utilities-terminal", "application-x-executable"]);
        let icon_24 = aero_common::icons::icon_handle(&icon_name, 24, &["utilities-terminal", "application-x-executable"]);
        let icon_menu_16 = aero_common::icons::icon_handle(&icon_name, 16, &["application-x-executable"]);
        Self { dominant_rgb: fallback_rgb_for_app_id(&app_id), app_id, app_key, display_name, icon_name, icon_16, icon_24, icon_menu_16, pinned, desktop_entry: entry, windows, last_active_idx: 0 }
    }
    pub fn task_icon_handle(&self, size: u16) -> widget::icon::Handle {
        match size {
            16 => self.icon_16.clone(),
            24 => self.icon_24.clone(),
            _ => aero_common::icons::icon_handle(&self.icon_name, size, &["utilities-terminal", "application-x-executable"]),
        }
    }
    pub fn menu_icon_handle(&self) -> widget::icon::Handle { self.icon_menu_16.clone() }
    pub fn window_is_minimized(w: &ToplevelInfo) -> bool { w.state.contains(&zcosmic_toplevel_handle_v1::State::Minimized) }
    pub fn window_is_maximized(w: &ToplevelInfo) -> bool { w.state.contains(&zcosmic_toplevel_handle_v1::State::Maximized) }
    pub fn window_is_active(w: &ToplevelInfo) -> bool { w.state.contains(&zcosmic_toplevel_handle_v1::State::Activated) && !Self::window_is_minimized(w) }
    pub fn visible_window_count(&self, ws: &HashSet<ExtWorkspaceHandleV1>) -> usize {
        if ws.is_empty() { self.windows.len() } else { self.windows.iter().filter(|w| is_window_visible_on_ws(w, ws)).count() }
    }
    pub fn has_visible_windows(&self, ws: &HashSet<ExtWorkspaceHandleV1>) -> bool {
        if ws.is_empty() { !self.windows.is_empty() } else { self.windows.iter().any(|w| is_window_visible_on_ws(w, ws)) }
    }
    pub fn visible_windows<'a>(&'a self, ws: &HashSet<ExtWorkspaceHandleV1>) -> Vec<(usize, &'a ToplevelInfo)> {
        if ws.is_empty() { return self.windows.iter().enumerate().collect(); }
        self.windows.iter().enumerate().filter(|(_, w)| is_window_visible_on_ws(w, ws)).collect()
    }
    pub fn is_active_on(&self, ws: &HashSet<ExtWorkspaceHandleV1>) -> bool {
        self.windows.iter().any(|w| is_window_visible_on_ws(w, ws) && Self::window_is_active(w))
    }
    pub fn foremost<'a>(&'a self, ws: &HashSet<ExtWorkspaceHandleV1>) -> Option<(usize, &'a ToplevelInfo)> {
        let (mut first, mut last_active) = (None, None);
        for (i, w) in self.windows.iter().enumerate() {
            if !is_window_visible_on_ws(w, ws) { continue; }
            if Self::window_is_active(w) { return Some((i, w)); }
            if i == self.last_active_idx { last_active = Some((i, w)); }
            if first.is_none() { first = Some((i, w)); }
        }
        last_active.or(first)
    }
}

#[derive(Debug, Clone)] struct PreviewPopup { id: window::Id, group_idx: usize, app_id: String, window_count: usize }
#[derive(Debug, Clone)] struct TaskMenuPopup { id: window::Id, group_idx: usize, win_idx: Option<usize> }
#[derive(Debug, Clone)] struct DragState { app_key: String, group_idx: usize, win_idx: Option<usize>, press_x: f32, grab_offset_x: f32, caught_anim: bool, current_x: f32, dragging: bool }

#[derive(Debug, Clone)]
pub enum Message {
    Wayland(Box<WaylandUpdate>),
    HoverFrameTick(Instant),
    PreviewDelayElapsed { group_idx: usize, token: u64 },
    ClosePreviewIfUnhovered(u64),
    PointerSurfaceEvent { id: window::Id, entered: bool }, PointerMoved { id: window::Id, x: f32 },
    LeftMouseReleased, ModifiersChanged(keyboard::Modifiers),
    ButtonPress { group_idx: usize, win_idx: Option<usize>, anchor_x: i32, btn_w: i32 },
    ScrollGroup { group_idx: usize, delta: mouse::ScrollDelta },
    LaunchNewInstance(usize), LaunchTask { group_idx: usize, action: Option<String>, gpu: Option<gpu::Preference> },
    ActivateWindow(ExtForeignToplevelHandleV1), WindowAction(WaylandRequest),
    CloseWindow(ExtForeignToplevelHandleV1), CloseGroupWindows(usize, Option<usize>),
    PeekCardEnter { handle: ExtForeignToplevelHandleV1, identifier: String, app_id: String, title: String },
    PeekCardExit(ExtForeignToplevelHandleV1),
    OpenTaskMenu { group_idx: usize, win_idx: Option<usize>, anchor_x: i32, btn_w: i32 },
    TogglePinApp(String), TasksConfigUpdated, CaptureTick, FlashTick,
    LaunchTimeout { app_key: String, token: u64 }, ReorderAnimTick, PopupClosed(window::Id),
    PinsUpdated, PanelHeightChanged(u32), PanelPluginsChanged(bool), OpenSettings(&'static str), OpenAeroSettings, Surface(surface::Action<Message>),
}

pub struct AeroTasks {
    core: app::Core, locales: Arc<[String]>, tx: Option<calloop::channel::Sender<WaylandRequest>>, config: TasksConfig,
    groups: Vec<TaskGroup>, active_ws: HashSet<ExtWorkspaceHandleV1>, initial_sync_done: bool,
    urgency: UrgencyTracker<ExtWorkspaceHandleV1, ExtForeignToplevelHandleV1>,
    hovered: Option<usize>, hover_glows: HoverGlowState, hover_gen: u64, pending_preview_gen: Option<u64>, preview_popup: Option<PreviewPopup>,
    hover_watch: bool, hover_fast: bool,
    hovered_preview_win: Option<ExtForeignToplevelHandleV1>, popup_hovered: bool, peek_active: bool, task_menu: Option<TaskMenuPopup>,
    launch_flashes: HashMap<String, Instant>, pending_launches: PendingLaunches, gpus: Option<Arc<[gpu::Descriptor]>>,
    thumbnails: HashMap<ExtForeignToplevelHandleV1, image::Handle>, panel_height: u32, output_width: Option<u32>,
    modifiers: keyboard::Modifiers, last_pointer_x: Option<f32>, drag_state: Option<DragState>,
    reorder_anims: HashMap<String, ReorderSnapAnim>, settling_key: Option<String>,
    task_anims: TaskAnimState<ExtForeignToplevelHandleV1>, last_scroll_at: Option<Instant>,
    minimize_rects: HashMap<String, ButtonRect>, layout_dirty: bool, has_custom_panel_applets: bool,
    accent: [f32; 3],
}

fn window_observation(w: &ToplevelInfo) -> WindowObservation<ExtWorkspaceHandleV1> {
    WindowObservation {
        title: w.title.clone(),
        flags: WindowStateFlags {
            active: TaskGroup::window_is_active(w),
            minimized: TaskGroup::window_is_minimized(w),
            maximized: TaskGroup::window_is_maximized(w),
            fullscreen: w.state.contains(&zcosmic_toplevel_handle_v1::State::Fullscreen),
            sticky: w.state.contains(&zcosmic_toplevel_handle_v1::State::Sticky),
        },
        workspaces: w.workspace.clone(),
    }
}

fn render_closing_group<'a>(gh: &'a ClosingGroupGhost, pm: &PanelMetrics, sx: f32, now: Instant, accent: [f32; 3]) -> Option<(f32, f32, Element<'a, Message>)> {
    if !gh.anim.is_active(now) { return None; }
    let w = gh.anim.current_width(now);
    let gap_px = GROUP_GAP * gh.anim.gap_factor(now);
    let sp = ButtonSpec::ghost(0, TilePosition::Single, sx, w, gh.from_w, pm, gh.label.clone(), gh.was_active, false, false, gh.grouped_sliver, accent);
    Some((w, gap_px, view_task_button_parts(gh.icon_name.as_str(), gh.dominant_rgb, sp)))
}

fn desktop_menu_actions(entry: &DesktopEntryData, locales: &[String]) -> Vec<String> {
    if let Some(path) = &entry.path
        && let Ok(de) = fde::DesktopEntry::from_path(path.clone(), Some(locales))
        && let Some(actions) = de.actions()
    {
        let mut labels = Vec::new();
        for action in actions {
            if action == "new-window" || de.action_entry(action, "Exec").is_none() {
                continue;
            }
            if let Some(name) = de.action_entry_localized(action, "Name", locales) {
                labels.push(name.into_owned());
            }
        }
        return labels;
    }
    entry.desktop_actions.iter().filter(|a| !a.name.eq_ignore_ascii_case("New Window")).map(|a| a.name.clone()).collect()
}

fn gpu_preference(entry: &DesktopEntryData) -> gpu::Preference {
    if entry.prefers_dgpu { gpu::Preference::NonDefault } else { gpu::Preference::Default }
}


/// Per visible window, the applet-local button rectangle that minimize/unminimize should target.
/// Grouped or collapsed windows share their group button; expanded tiles use their own tile.
fn minimize_button_rects(
    groups: &[TaskGroup],
    active_ws: &HashSet<ExtWorkspaceHandleV1>,
    spans: &[(f32, f32)],
    collapsed: &[bool],
    labeled: bool,
    button_width: f32,
    bar_h: f32,
) -> HashMap<String, ButtonRect> {
    let mut out = HashMap::new();
    let h = bar_h.round().max(1.0) as i32;
    for (gi, g) in groups.iter().enumerate() {
        let Some(&(x0, x1)) = spans.get(gi) else { continue };
        let vis = g.visible_windows(active_ws);
        if vis.is_empty() { continue; }
        let rect = |x: f32, w: f32| -> ButtonRect {
            let xi = x.round() as i32;
            (xi, 0, ((x + w).round() as i32 - xi).max(1), h)
        };
        if collapsed.get(gi).copied().unwrap_or(true) || !labeled || vis.len() == 1 {
            let r = rect(x0, x1 - x0);
            for (_, w) in vis { if !w.identifier.is_empty() { out.insert(w.identifier.clone(), r); } }
        } else {
            for (i, (_, w)) in vis.iter().enumerate() {
                if !w.identifier.is_empty() {
                    out.insert(w.identifier.clone(), rect(x0 + button_width * i as f32, button_width));
                }
            }
        }
    }
    out
}

impl AeroTasks {

    fn publish_minimize_rects(&mut self) {
        let pm = PanelMetrics::for_height(self.panel_height);
        let l = self.compute_layout(&pm);
        let spans = self.group_spans(&pm, &l);
        let mut next = minimize_button_rects(&self.groups, &self.active_ws, &spans, &l.collapsed_groups, l.labeled, l.button_width, pm.bar_h);
        // Windows hidden on another workspace keep their last published button until they close.
        for g in &self.groups {
            for w in &g.windows {
                if !next.contains_key(&w.identifier) && let Some(prev) = self.minimize_rects.get(&w.identifier) {
                    next.insert(w.identifier.clone(), *prev);
                }
            }
        }
        let lines = diff_button_rects(&self.minimize_rects, &next);
        if send_minimize_lines(&lines) { self.minimize_rects = next; }
    }

    fn send_req(&self, r: WaylandRequest) { if let Some(tx) = &self.tx { let _ = tx.send(r); } }
    fn is_dragging(&self) -> bool { self.drag_state.as_ref().is_some_and(|d| d.dragging) }
    fn clear_peek(&mut self) { if std::mem::take(&mut self.peek_active) { send_peek_clear(); } }
    fn group_keys(&self) -> Vec<String> { self.groups.iter().map(|g| g.app_key.clone()).collect() }
    fn compute_layout(&self, pm: &PanelMetrics) -> TaskbarLayoutPlan {
        let counts: Vec<_> = self.groups.iter().map(|g| g.visible_window_count(&self.active_ws)).collect();
        plan_taskbar_layout(self.config.combine_mode, &counts, pm.task_compact_w, pm.task_expanded_w, MIN_EXPANDED_BTN_W, GROUP_GAP, available_taskbar_width_px(self.output_width, pm))
    }
    fn group_widths(&self, pm: &PanelMetrics, l: &TaskbarLayoutPlan) -> Vec<f32> {
        self.groups.iter().enumerate().map(|(i, g)| {
            let vc = g.visible_window_count(&self.active_ws);
            if vc == 0 || !l.labeled { pm.task_compact_w } else if l.collapsed_groups.get(i).copied().unwrap_or(true) { l.button_width } else { l.button_width * vc as f32 }
        }).collect()
    }
    fn group_spans(&self, pm: &PanelMetrics, l: &TaskbarLayoutPlan) -> Vec<(f32, f32)> { compute_group_spans(&self.group_widths(pm, l), GROUP_GAP) }
    fn hover_geometry(&self, pm: &PanelMetrics, l: &TaskbarLayoutPlan, now: Instant) -> (Vec<(f32, f32)>, Vec<HoverSlotSpan>) {
        let closing_groups = self.task_anims.closing_groups();
        let (mut cg_idx, mut si, mut cur_x) = (0usize, 0usize, 0.0_f32);
        let mut spans = vec![(0.0, 0.0); self.groups.len()];
        let mut slots: Vec<HoverSlotSpan> = Vec::new();
        let mut push_closing = |limit: usize, cur_x: &mut f32| {
            while cg_idx < closing_groups.len() && closing_groups[cg_idx].group_pos <= limit {
                let gh = &closing_groups[cg_idx];
                if gh.anim.is_active(now) {
                    *cur_x += gh.anim.current_width(now) + GROUP_GAP * gh.anim.gap_factor(now);
                }
                cg_idx += 1;
            }
        };
        for (gi, g) in self.groups.iter().enumerate() {
            push_closing(gi, &mut cur_x);
            let sx = cur_x;
            let key = g.app_key.as_str();
            let vis = g.visible_windows(&self.active_ws);
            let col = l.collapsed_groups.get(gi).copied().unwrap_or(true);
            let group_anim = self.task_anims.group_anim(key).filter(|a| a.anim.is_active(now));
            let tile_ghosts = self.task_anims.closing_tiles_for(key, now);
            let anim_dims = |steady: f32| match group_anim {
                Some(GroupWidthAnim { kind: GroupAnimKind::NewGroup, anim }) => (anim.current_width_to(steady, now), anim.gap_factor(now)),
                Some(GroupWidthAnim { kind: GroupAnimKind::PinExpand { .. }, anim }) => (anim.current_width_to(steady, now), 1.0),
                _ => (steady, 1.0),
            };
            let (item_w, gap_factor) = if vis.is_empty() {
                let w = match group_anim {
                    Some(GroupWidthAnim { kind: GroupAnimKind::PinCollapse { .. }, anim }) => anim.current_width_to(pm.task_compact_w, now),
                    _ => pm.task_compact_w,
                };
                slots.push(HoverSlotSpan { slot_idx: si, group_idx: gi, x0: sx, x1: sx + w });
                si += 1;
                (w, 1.0)
            } else if col || !l.labeled {
                let steady = if l.labeled { l.button_width } else { pm.task_compact_w };
                let (w, gf) = anim_dims(steady);
                slots.push(HoverSlotSpan { slot_idx: si, group_idx: gi, x0: sx, x1: sx + w });
                si += 1;
                (w, gf)
            } else if vis.len() == 1 && tile_ghosts.is_empty() {
                let (w, gf) = anim_dims(l.button_width);
                slots.push(HoverSlotSpan { slot_idx: si, group_idx: gi, x0: sx, x1: sx + w });
                si += 1;
                (w, gf)
            } else {
                enum VTile { Live { w: f32 }, Ghost { w: f32 } }
                let mut vtiles: Vec<VTile> = Vec::with_capacity(vis.len() + tile_ghosts.len());
                let mut tg_idx = 0usize;
                for (live_pos, (_, win)) in vis.iter().copied().enumerate() {
                    while tg_idx < tile_ghosts.len() && tile_ghosts[tg_idx].slot_pos <= live_pos {
                        let gw = tile_ghosts[tg_idx].anim.current_width(now);
                        if gw >= 0.5 { vtiles.push(VTile::Ghost { w: gw }); }
                        tg_idx += 1;
                    }
                    vtiles.push(VTile::Live { w: self.task_anims.tile_current_width(&win.foreign_toplevel, l.button_width, now) });
                }
                while tg_idx < tile_ghosts.len() {
                    let gw = tile_ghosts[tg_idx].anim.current_width(now);
                    if gw >= 0.5 { vtiles.push(VTile::Ghost { w: gw }); }
                    tg_idx += 1;
                }
                let (mut tile_x, mut total_w) = (sx, 0.0_f32);
                if vtiles.len() == 1 {
                    match vtiles.pop().unwrap() {
                        VTile::Live { w } => { slots.push(HoverSlotSpan { slot_idx: si, group_idx: gi, x0: sx, x1: sx + w }); si += 1; total_w = w; }
                        VTile::Ghost { w } => total_w = w,
                    }
                } else {
                    for vt in vtiles {
                        match vt {
                            VTile::Live { w } => { slots.push(HoverSlotSpan { slot_idx: si, group_idx: gi, x0: tile_x, x1: tile_x + w }); si += 1; tile_x += w; total_w += w; }
                            VTile::Ghost { w } => { tile_x += w; total_w += w; }
                        }
                    }
                }
                (total_w, 1.0)
            };
            spans[gi] = (sx, sx + item_w.max(0.0));
            cur_x += item_w + GROUP_GAP * gap_factor;
        }
        push_closing(usize::MAX, &mut cur_x);
        let layered = self.drag_state.as_ref().is_some_and(|d| d.dragging)
            || self.reorder_anims.values().any(|a| a.is_active(now));
        if layered && self.drag_state.as_ref().is_none_or(|d| !d.dragging) {
            let right = spans.iter().map(|&(_, x1)| x1).fold(0.0_f32, f32::max);
            for (gi, g) in self.groups.iter().enumerate() {
                let Some(a) = self.reorder_anims.get(g.app_key.as_str()) else { continue };
                let off = a.current_offset(now);
                if off.abs() < 0.01 { continue; }
                let (x0, x1) = spans[gi];
                let w = (x1 - x0).max(0.0);
                let px = (x0 + off).clamp(0.0, (right - w).max(0.0));
                let dx = px - x0;
                if dx.abs() < 0.01 { continue; }
                spans[gi] = (x0 + dx, x1 + dx);
                for s in &mut slots { if s.group_idx == gi { s.x0 += dx; s.x1 += dx; } }
            }
        }
        slots.sort_by(|a, b| a.x0.total_cmp(&b.x0));
        (spans, slots)
    }
    fn sync_hover_zone(&self) {
        let pm = PanelMetrics::for_height(self.panel_height);
        let l = self.compute_layout(&pm);
        let (_, slots) = self.hover_geometry(&pm, &l, Instant::now());
        crate::hover::set_zone(slots.first().zip(slots.last()).map(|(a, b)| (a.x0, b.x1)));
    }
    fn preview_anchor(&self, gi: usize) -> (i32, i32) {
        let pm = PanelMetrics::for_height(self.panel_height);
        let l = self.compute_layout(&pm);
        let (spans, _) = self.hover_geometry(&pm, &l, Instant::now());
        spans.get(gi).map_or((0, 30), |&span| group_preview_anchor(span))
    }
    fn preview_group(&self, p: &PreviewPopup) -> Option<&TaskGroup> {
        self.groups.get(p.group_idx).filter(|g| g.app_id.eq_ignore_ascii_case(&p.app_id)).or_else(|| self.groups.iter().find(|g| g.app_id.eq_ignore_ascii_case(&p.app_id)))
    }
    fn clear_preview_state(&mut self) {
        self.clear_peek(); self.hovered_preview_win = None; self.popup_hovered = false; self.pending_preview_gen = None; self.thumbnails.clear();
    }
    fn close_preview(&mut self) -> app::Task<Message> { self.clear_preview_state(); ui::destroy_popup(self.preview_popup.take().map(|p| p.id)) }
    fn close_task_menu(&mut self) -> app::Task<Message> { ui::destroy_popup(self.task_menu.take().map(|m| m.id)) }

    fn is_visible_on_active_ws(&self, w: &ToplevelInfo) -> bool {
        self.active_ws.is_empty()
            || w.workspace.is_empty()
            || w.state.contains(&zcosmic_toplevel_handle_v1::State::Sticky)
            || w.workspace.iter().any(|x| self.active_ws.contains(x))
    }

    fn current_group_width(&self, gi: usize, pm: &PanelMetrics, l: &TaskbarLayoutPlan, now: Instant) -> f32 {
        let Some(g) = self.groups.get(gi) else { return pm.task_compact_w };
        let key = g.app_key.as_str();
        let vis = g.visible_windows(&self.active_ws);
        let col = l.collapsed_groups.get(gi).copied().unwrap_or(true);
        let group_anim = self.task_anims.group_anim(key).filter(|a| a.anim.is_active(now));
        if vis.is_empty() {
            if let Some(a) = group_anim && matches!(a.kind, GroupAnimKind::PinCollapse { .. }) {
                return a.anim.current_width_to(pm.task_compact_w, now);
            }
            return pm.task_compact_w;
        }
        if col || !l.labeled {
            let steady = if l.labeled { l.button_width } else { pm.task_compact_w };
            return group_anim.map_or(steady, |a| a.anim.current_width_to(steady, now));
        }
        let tile_ghosts = self.task_anims.closing_tiles_for(key, now);
        if vis.len() == 1 && tile_ghosts.is_empty() {
            return group_anim.map_or(l.button_width, |a| a.anim.current_width_to(l.button_width, now));
        }
        let live_w: f32 = vis.iter().map(|(_, w)| self.task_anims.tile_current_width(&w.foreign_toplevel, l.button_width, now)).sum();
        let ghost_w: f32 = tile_ghosts.iter().map(|gh| gh.anim.current_width(now)).filter(|&w| w >= 0.5).sum();
        live_w + ghost_w
    }

    fn upsert_window(&mut self, info: ToplevelInfo) {
        let now = Instant::now();
        let id = if info.app_id.is_empty() { "unknown".into() } else { info.app_id.clone() };
        let act = TaskGroup::window_is_active(&info);
        let handle = info.foreign_toplevel.clone();
        let visible = self.is_visible_on_active_ws(&info);
        self.urgency.on_window_upsert(handle.clone(), window_observation(&info), self.initial_sync_done, now);

        let already_tracked = self.groups.iter().any(|g| g.windows.iter().any(|w| w.foreign_toplevel == handle));
        if let Some(gi) = self.groups.iter().position(|g| g.app_id.eq_ignore_ascii_case(&id)) {
            if let Some(i) = self.groups[gi].windows.iter().position(|w| w.foreign_toplevel == handle) {
                self.groups[gi].windows[i] = info;
                if act { self.groups[gi].last_active_idx = i; }
                return;
            }
            let pm = PanelMetrics::for_height(self.panel_height);
            let prev_vis = self.groups[gi].visible_windows(&self.active_ws).len();
            let prev_layout = self.compute_layout(&pm);
            let prev_w = self.current_group_width(gi, &pm, &prev_layout, now);
            let key = self.groups[gi].app_id.to_lowercase();
            if act { self.groups[gi].last_active_idx = self.groups[gi].windows.len(); }
            self.groups[gi].windows.push(info);
            self.pending_launches.clear_on_window_open(&id);

            if self.initial_sync_done && !already_tracked && visible {
                let new_layout = self.compute_layout(&pm);
                let new_col = new_layout.collapsed_groups.get(gi).copied().unwrap_or(true);
                if prev_vis == 0 {
                    if new_layout.labeled && (new_layout.button_width - prev_w).abs() >= 1.0 {
                        self.task_anims.start_pin_expand(key, prev_w, pm.task_compact_w, new_layout.button_width, now);
                    }
                } else if new_layout.labeled && !new_col {
                    self.task_anims.start_tile_expand(handle, new_layout.button_width, now);
                }
            }
            return;
        }

        self.pending_launches.clear_on_window_open(&id);
        let fb = info.title.clone();
        let g = TaskGroup::from_app(&self.locales, id, fb, false, vec![info]);
        let key = g.app_id.to_lowercase();
        if let Some(e) = &g.desktop_entry { self.pending_launches.clear_on_window_open(&e.id); }
        self.groups.push(g);
        if self.initial_sync_done && !already_tracked && visible {
            let pm = PanelMetrics::for_height(self.panel_height);
            let new_layout = self.compute_layout(&pm);
            let target_w = if new_layout.labeled { new_layout.button_width } else { pm.task_compact_w };
            self.task_anims.start_new_group_expand(key, target_w, now);
        }
    }

    fn remove_window(&mut self, h: &ExtForeignToplevelHandleV1) {
        let now = Instant::now();
        self.urgency.on_window_removed(h);
        self.thumbnails.remove(h);
        if self.hovered_preview_win.as_ref() == Some(h) { self.hovered_preview_win = None; self.clear_peek(); }

        let found = self.groups.iter().enumerate().find_map(|(gi, g)| {
            g.windows.iter().position(|w| &w.foreign_toplevel == h).map(|wi| (gi, wi))
        });
        if let Some((gi, wi)) = found {
            let pm = PanelMetrics::for_height(self.panel_height);
            let prev_layout = self.compute_layout(&pm);
            let prev_col = prev_layout.collapsed_groups.get(gi).copied().unwrap_or(true);
            let (vis_pos, prev_vis_len, win_title, win_active, key) = {
                let g = &self.groups[gi];
                let vis = g.visible_windows(&self.active_ws);
                let vp = vis.iter().position(|(idx, _)| *idx == wi);
                let w = &g.windows[wi];
                let title = if w.title.is_empty() { g.display_name.clone() } else { w.title.clone() };
                (vp, vis.len(), title, TaskGroup::window_is_active(w), g.app_id.to_lowercase())
            };
            let tile_from_w = self.task_anims.tile_current_width(h, prev_layout.button_width, now);
            let group_from_w = self.current_group_width(gi, &pm, &prev_layout, now);
            self.task_anims.remove_tile_expand(h);

            let g = &mut self.groups[gi];
            g.windows.remove(wi);
            if g.windows.is_empty() { g.last_active_idx = 0; }
            else { g.last_active_idx = g.last_active_idx.min(g.windows.len() - 1); }

            let remove_group = !g.pinned && g.windows.is_empty();
            let removed_group = remove_group.then(|| self.groups.remove(gi));
            if remove_group {
                self.reorder_anims.remove(&key);
                if self.settling_key.as_deref() == Some(key.as_str()) { self.settling_key = None; }
            }

            if self.initial_sync_done && let Some(vpos) = vis_pos {
                if let Some(rg) = removed_group {
                    self.task_anims.remove_group_anim(&key);
                    self.task_anims.clear_closing_tiles_for(&key);
                    if group_from_w >= 1.0 {
                        self.task_anims.insert_closing_group(gi, ClosingGroupGhost {
                            app_key: key, group_pos: gi, icon_name: rg.icon_name, dominant_rgb: rg.dominant_rgb,
                            label: prev_layout.labeled.then_some(win_title), was_active: win_active,
                            grouped_sliver: false, from_w: group_from_w,
                            anim: TaskWidthAnim::new(group_from_w, 0.0, now),
                        });
                    }
                } else if prev_vis_len == 1 {
                    self.task_anims.clear_closing_tiles_for(&key);
                    if prev_layout.labeled && group_from_w > pm.task_compact_w + 0.5 {
                        self.task_anims.start_pin_collapse(key, group_from_w, pm.task_compact_w, win_title, win_active, now);
                    } else {
                        self.task_anims.remove_group_anim(&key);
                    }
                } else if prev_layout.labeled && !prev_col && tile_from_w >= 1.0 {
                    self.task_anims.insert_closing_tile(key, vpos, ClosingTileGhost {
                        slot_pos: vpos, label: win_title, was_active: win_active,
                        from_w: tile_from_w, anim: TaskWidthAnim::new(tile_from_w, 0.0, now),
                    });
                }
            } else if remove_group {
                self.task_anims.remove_group_anim(&key);
                self.task_anims.clear_closing_tiles_for(&key);
            }
        }

        if let Some(d) = self.drag_state.as_mut() {
            match self.groups.iter().position(|g| g.app_id.eq_ignore_ascii_case(&d.app_key)) { Some(i) => d.group_idx = i, None => self.drag_state = None }
        }
    }

    fn sync_pins(&mut self, pins: Vec<String>) {
        self.task_anims.clear_closing_ghosts();
        let before = (!self.reorder_anims.is_empty()).then(|| { let pm = PanelMetrics::for_height(self.panel_height); let s = self.group_spans(&pm, &self.compute_layout(&pm)); (pm, self.group_keys(), s) });
        for g in &mut self.groups { g.pinned = pins.iter().any(|p| p.eq_ignore_ascii_case(&g.app_id)); }
        self.groups.retain(|g| g.pinned || !g.windows.is_empty());
        for pin in &pins {
            if !self.groups.iter().any(|g| g.app_id.eq_ignore_ascii_case(pin)) {
                let at = self.groups.iter().rposition(|g| g.pinned).map_or(0, |i| i + 1);
                self.groups.insert(at, TaskGroup::from_app(&self.locales, pin.clone(), pin.clone(), true, Vec::new()));
            }
        }
        reconcile_pinned_slots(&mut self.groups, &pins, |g| &g.app_id, |g| g.pinned);
        self.layout_dirty = true;
        if let Some((pm, kb, sb)) = before {
            let ka = self.group_keys();
            self.reorder_anims.retain(|k, _| ka.contains(k));
            if self.settling_key.as_ref().is_some_and(|k| !self.reorder_anims.contains_key(k)) { self.settling_key = None; }
            let sa = self.group_spans(&pm, &self.compute_layout(&pm));
            retarget_displaced_anims(&mut self.reorder_anims, &kb, &sb, &ka, &sa, "", Instant::now());
        }
    }

    fn open_preview(&mut self, gi: usize) -> app::Task<Message> {
        let Some(g) = self.groups.get(gi) else { return Task::none() };
        let vis = g.visible_windows(&self.active_ws);
        if vis.is_empty() { return Task::none(); }
        let (ax, bw) = self.preview_anchor(gi);
        let (app_id, l) = (g.app_id.clone(), compute_preview_layout(vis.len(), self.output_width));
        let hs: Vec<_> = vis.into_iter().take(l.visible_count).map(|(_, w)| w.foreign_toplevel.clone()).collect();
        if hs.is_empty() { return Task::none(); }
        self.send_req(WaylandRequest::CaptureOnce(hs.clone()));
        let cnt = hs.len();
        if let Some(p) = self.preview_popup.as_mut() && p.app_id.eq_ignore_ascii_case(&app_id) && p.window_count == cnt { p.group_idx = gi; return Task::none(); }
        let (pres, was_hov, close) = (hs.iter().filter_map(|h| self.thumbnails.get(h).map(|i| (h.clone(), i.clone()))).collect(), self.popup_hovered, self.close_preview());
        self.thumbnails = pres; self.popup_hovered = was_hov;
        let (pw, ph, bh) = (l.popup_w.round() as u32, l.popup_h.round() as u32, PanelMetrics::for_height(self.panel_height).bar_h.round() as i32);
        let id = window::Id::unique();
        let open = surface::surface_task(surface::action::app_popup(
            |_| surface::action::LiveSettings { blur: Some(false), ..Default::default() },
            move |app: &mut Self| {
                app.preview_popup = Some(PreviewPopup { id, group_idx: gi, app_id: app_id.clone(), window_count: cnt });
                let s = app.core.applet.get_popup_settings(app.core.main_window_id().unwrap(), id, Some((pw, ph)), None, None);
                ui::configure_taskbar_popup(s, Limits::NONE.min_width(pw as f32).max_width(pw as f32).min_height(ph as f32).max_height(ph as f32), false, Rectangle { x: ax, y: 0, width: bw.max(30), height: bh }, TASKBAR_POPUP_GAP_PX, (Anchor::Top, Gravity::Top))
            }, None,
        ));
        Task::batch([close, open])
    }

    fn sync_preview(&mut self) -> app::Task<Message> {
        let Some(p) = self.preview_popup.clone() else { return Task::none() };
        let Some((i, n)) = self.groups.iter().enumerate().find(|(_, g)| g.app_id.eq_ignore_ascii_case(&p.app_id)).map(|(i, g)| (i, g.visible_window_count(&self.active_ws))).filter(|&(_, n)| n > 0) else { return self.close_preview() };
        if compute_preview_layout(n, self.output_width).visible_count != p.window_count { return self.open_preview(i); }
        if let Some(pp) = self.preview_popup.as_mut() { pp.group_idx = i; }
        Task::none()
    }

    fn schedule_preview(&mut self, gi: usize) -> app::Task<Message> {
        if self.groups.get(gi).is_none_or(|g| !g.has_visible_windows(&self.active_ws)) || !should_allow_hover_preview(self.drag_state.is_some(), self.task_menu.is_some(), true) { return Task::none(); }
        if self.preview_popup.is_some() { return self.open_preview(gi); }
        self.hover_gen = self.hover_gen.wrapping_add(1);
        let token = self.hover_gen; self.pending_preview_gen = Some(token);
        Task::perform(async { tokio::time::sleep(Duration::from_millis(PREVIEW_HOVER_OPEN_MS)).await }, move |_| cosmic::Action::App(Message::PreviewDelayElapsed { group_idx: gi, token }))
    }

    fn schedule_close(&mut self) -> app::Task<Message> {
        if self.preview_popup.is_none() || self.popup_hovered { return Task::none(); }
        self.hover_gen = self.hover_gen.wrapping_add(1);
        let tok = self.hover_gen;
        Task::perform(async { tokio::time::sleep(Duration::from_millis(CLOSE_GRACE_MS)).await }, move |_| cosmic::Action::App(Message::ClosePreviewIfUnhovered(tok)))
    }

    fn spawn_group(&mut self, idx: usize) -> app::Task<Message> { self.spawn_group_action(idx, None, None) }

    fn spawn_group_action(&mut self, idx: usize, action: Option<String>, gpu_override: Option<gpu::Preference>) -> app::Task<Message> {
        let Some((id, pinned, entry)) = self.groups.get(idx).map(|g| (g.app_id.clone(), g.pinned, g.desktop_entry.clone())) else { return Task::none() };
        self.launch_flashes.insert(id.to_lowercase(), Instant::now());
        let to = if pinned {
            let (tok, ak) = (self.pending_launches.mark_launching(&id, Instant::now()), id.to_lowercase());
            Task::perform(async { tokio::time::sleep(Duration::from_millis(LAUNCH_PENDING_TIMEOUT_MS)).await }, move |_| cosmic::Action::App(Message::LaunchTimeout { app_key: ak.clone(), token: tok }))
        } else { Task::none() };
        if let Some(e) = entry {
            let gpus = self.gpus.clone();
            tokio::spawn(async move {
                if let Ok(c) = zbus::Connection::session().await {
                    let _ = cosmic_launch::spawn(&c, &e, action.as_deref(), gpus.as_deref().unwrap_or_default(), gpu_override, Vec::new(), &[] as &[String]).await;
                }
            });
        }
        to
    }

    fn cycle_window(&mut self, gi: usize, fwd: bool) {
        let Some(g) = self.groups.get_mut(gi) else { return };
        let vis = g.visible_windows(&self.active_ws);
        if vis.is_empty() { return; }
        let cur = vis.iter().position(|(_, w)| TaskGroup::window_is_active(w)).or_else(|| vis.iter().position(|(i, _)| *i == g.last_active_idx));
        let (wi, w) = vis[cur.map_or(0, |p| if fwd { (p + 1) % vis.len() } else { (p + vis.len() - 1) % vis.len() })];
        let h = w.foreign_toplevel.clone(); g.last_active_idx = wi;
        self.send_req(WaylandRequest::Activate(h));
    }

    fn click_slot(&mut self, gi: usize, wi: Option<usize>) -> app::Task<Message> {
        self.hover_gen = self.hover_gen.wrapping_add(1); self.pending_preview_gen = None;
        let cjl = self.close_task_menu();
        if self.modifiers.shift() { return Task::batch([cjl, self.close_preview(), self.spawn_group(gi)]); }
        let vlen = self.groups.get(gi).map_or(0, |g| g.visible_window_count(&self.active_ws));
        if self.modifiers.control() && vlen > 0 { self.cycle_window(gi, true); return Task::batch([cjl, self.close_preview()]); }
        if wi.is_none() && vlen >= 2 {
            let t = if self.preview_popup.as_ref().is_some_and(|p| p.group_idx == gi) { self.close_preview() } else { self.open_preview(gi) };
            return Task::batch([cjl, t]);
        }
        let cp = self.close_preview();
        let target = self.groups.get(gi).map(|g| {
            let vis = g.visible_windows(&self.active_ws);
            wi.and_then(|i| g.windows.get(i)).or_else(|| vis.first().map(|(_, w)| *w)).map(|w| (w.foreign_toplevel.clone(), TaskGroup::window_is_active(w)))
        });
        let act = match target {
            Some(None) => self.spawn_group(gi),
            Some(Some((h, a))) => { self.send_req(if a { WaylandRequest::Minimize(h) } else { WaylandRequest::Activate(h) }); Task::none() }
            None => Task::none(),
        };
        Task::batch([cjl, cp, act])
    }

    fn update_drag(&mut self, x: f32) -> app::Task<Message> {
        self.last_pointer_x = Some(x);
        let Some(d) = self.drag_state.as_mut() else { return Task::none() };
        d.current_x = x;
        let started = !d.dragging && (x - d.press_x).abs() >= DRAG_THRESHOLD_PX;
        if started { d.dragging = true; }
        if !d.dragging { return Task::none(); }
        let (key, mut grab, caught) = (d.app_key.clone(), d.grab_offset_x, d.caught_anim);
        let Some(di) = self.groups.iter().position(|g| g.app_id.eq_ignore_ascii_case(&key)) else { self.drag_state = None; return Task::none() };
        if let Some(d) = self.drag_state.as_mut() { d.group_idx = di; }
        let pm = PanelMetrics::for_height(self.panel_height);
        let wb = self.group_widths(&pm, &self.compute_layout(&pm));
        let sb = compute_group_spans(&wb, GROUP_GAP);
        let (right, Some(&dw)) = (spans_total_width(&sb), wb.get(di)) else { return Task::none() };
        if started {
            self.hovered = None; self.hover_glows.clear_all(); self.pending_preview_gen = None; self.settling_key = None;
            self.hover_watch = false; self.hover_fast = false; crate::hover::reset_pointer();
            self.task_anims.clear_closing_ghosts();
            let lo = self.reorder_anims.remove(&key).map_or(0.0, |a| a.current_offset(Instant::now()));
            if (caught || lo.abs() >= 0.01) && let Some(&(sx, _)) = sb.get(di) {
                grab = (x - (sx + lo).clamp(0.0, (right - dw).max(0.0))).clamp(0.0, dw);
                if let Some(d) = self.drag_state.as_mut() { d.grab_offset_x = grab; }
            }
        }
        let tgt = resolve_drag_swaps(&wb, GROUP_GAP, di, clamped_drag_left(x, grab, dw, right), SWAP_HYSTERESIS_PX);
        if tgt != di && tgt < self.groups.len() {
            let kb = self.group_keys();
            let it = self.groups.remove(di); self.groups.insert(tgt, it);
            let (sa, ka) = (self.group_spans(&pm, &self.compute_layout(&pm)), self.group_keys());
            retarget_displaced_anims(&mut self.reorder_anims, &kb, &sb, &ka, &sa, &key, Instant::now());
            if let Some(d) = self.drag_state.as_mut() { d.group_idx = tgt; }
            self.layout_dirty = true;
        }
        if started { Task::batch([self.close_preview(), self.close_task_menu()]) } else { Task::none() }
    }

    fn finish_drag(&mut self, d: DragState) {
        let pm = PanelMetrics::for_height(self.panel_height);
        let (spans, right) = { let s = self.group_spans(&pm, &self.compute_layout(&pm)); let r = spans_total_width(&s); (s, r) };
        if let Some(i) = self.groups.iter().position(|g| g.app_id.eq_ignore_ascii_case(&d.app_key)) && let Some(&(x0, x1)) = spans.get(i) {
            let vx = clamped_drag_left(d.current_x, d.grab_offset_x, x1 - x0, right);
            self.settling_key = start_release_snap(&mut self.reorder_anims, &d.app_key, vx, x0, Instant::now()).then_some(d.app_key);
        }
        let ord: Vec<_> = self.groups.iter().filter(|g| g.pinned).map(|g| g.app_id.clone()).collect();
        let ex = load_pinned_tasks();
        if ex.len() != ord.len() || !ex.iter().zip(&ord).all(|(a, b)| a.eq_ignore_ascii_case(b)) { let _ = save_pinned_tasks(&ord); }
    }

    fn view_preview(&self, p: &PreviewPopup) -> Element<'_, Message> {
        let Some(g) = self.preview_group(p) else { return widget::space::horizontal().into() };
        let vis = g.visible_windows(&self.active_ws);
        if vis.is_empty() { return widget::space::horizontal().into(); }
        let l = compute_preview_layout(vis.len(), self.output_width);
        let fb_sz = if l.thumb_w < 140.0 { 36 } else { 48 };
        let cards: Vec<_> = vis.into_iter().take(l.visible_count).map(|(_, w)| {
            let title = if w.title.is_empty() { g.display_name.clone() } else { w.title.clone() };
            let (bg, bc, tc) = preview_card_colors(preview_card_visual(TaskGroup::window_is_active(w), self.hovered_preview_win.as_ref() == Some(&w.foreign_toplevel)), self.accent);
            let hdr = container(row::with_children(vec![widget::icon::icon(g.menu_icon_handle()).size(16).into(), preview_header_title(title)]).spacing(PREVIEW_HEADER_SPACING).align_y(Vertical::Center))
                .width(Length::Fill).height(Length::Fixed(PREVIEW_HEADER_H)).align_y(Vertical::Center);
            let media: Element<'_, Message> = if let Some(h) = self.thumbnails.get(&w.foreign_toplevel) { image(h.clone()).width(Length::Fixed(l.thumb_w)).height(Length::Fixed(l.thumb_h)).into() }
                else { container(widget::icon::icon(aero_common::icons::icon_handle(g.icon_name.as_str(), fb_sz, &["application-x-executable"])).size(fb_sz)).width(Length::Fixed(l.thumb_w)).height(Length::Fixed(l.thumb_h)).align_x(Horizontal::Center).align_y(Vertical::Center).into() };
            let cov = preview_corner_overlay(preview_close_button(Message::CloseWindow(w.foreign_toplevel.clone())), l.thumb_w, l.thumb_h, true);
            let tf = container(stack(vec![media, cov.into()]).width(Length::Fixed(l.thumb_w)).height(Length::Fixed(l.thumb_h)))
                .padding(1).class(preview_thumb_frame_class(tc));
            mouse_area(container(column::with_children(vec![hdr.into(), tf.into()]).spacing(PREVIEW_HEADER_SPACING))
                .width(Length::Fixed(l.card_w)).height(Length::Fixed(l.card_h)).padding(PREVIEW_CARD_PAD_H)
                .class(ContainerClass::custom(move |_| container::Style { background: Some(bg), border: Border { color: bc, width: 1.0, radius: Radius::from(4.0) }, shadow: Shadow::default(), ..Default::default() })))
                .on_enter(Message::PeekCardEnter { handle: w.foreign_toplevel.clone(), identifier: w.identifier.clone(), app_id: w.app_id.clone(), title: w.title.clone() })
                .on_exit(Message::PeekCardExit(w.foreign_toplevel.clone()))
                .on_press(Message::ActivateWindow(w.foreign_toplevel.clone()))
                .on_middle_press(Message::CloseWindow(w.foreign_toplevel.clone())).into()
        }).collect();
        row::with_children(cards).spacing(l.card_gap).into()
    }

    fn build_task_menu(&self, group_idx: usize, win_idx: Option<usize>) -> TaskMenu<Message> {
        let Some(g) = self.groups.get(group_idx) else { return TaskMenu::default(); };
        let vis = g.visible_windows(&self.active_ws);
        let vc = vis.len();
        let mut menu = TaskMenu::default();
        if let Some(e) = g.desktop_entry.as_ref().filter(|e| e.exec.is_some()) {
            if vc > 0 {
                menu.launch.push(TaskMenuEntry::new("New Window", Message::LaunchTask { group_idx, action: None, gpu: None }));
            } else if let Some(gpus) = self.gpus.as_ref() {
                let default_idx = gpu_preference(e).preferred(gpus);
                for (i, desc) in gpus.iter().enumerate() {
                    let suffix = if Some(i) == default_idx { " (Default)" } else { "" };
                    let gpu_pref = (Some(i) != default_idx).then_some(gpu::Preference::Id(i));
                    menu.launch.push(TaskMenuEntry::new(format!("Run on {}{}", desc.name, suffix), Message::LaunchTask { group_idx, action: None, gpu: gpu_pref }));
                }
            } else {
                menu.launch.push(TaskMenuEntry::new("Run", Message::LaunchTask { group_idx, action: None, gpu: None }));
            }
            for label in desktop_menu_actions(e, &self.locales) {
                menu.launch.push(TaskMenuEntry::new(label.clone(), Message::LaunchTask { group_idx, action: Some(label), gpu: None }));
            }
        }
        for (_, w) in &vis {
            let title = if w.title.is_empty() { g.display_name.clone() } else { w.title.clone() };
            menu.windows.push(TaskMenuEntry::new(title, Message::ActivateWindow(w.foreign_toplevel.clone())));
        }
        if self.modifiers.shift() && vc > 0 {
            if let Some(w) = win_idx.and_then(|i| g.windows.get(i)).or_else(|| g.foremost(&self.active_ws).map(|(_, w)| w)) {
                let (min, max, h) = (TaskGroup::window_is_minimized(w), TaskGroup::window_is_maximized(w), &w.foreign_toplevel);
                menu.window_actions.push(TaskMenuEntry::new("Restore", Message::WindowAction(WaylandRequest::Restore(h.clone()))).enabled(min || max));
                menu.window_actions.push(TaskMenuEntry::new("Minimize", Message::WindowAction(WaylandRequest::Minimize(h.clone()))).enabled(!min));
                menu.window_actions.push(TaskMenuEntry::new("Maximize", Message::WindowAction(WaylandRequest::Maximize(h.clone()))).enabled(!max));
                menu.window_actions.push(TaskMenuEntry::new("Close", Message::CloseWindow(h.clone())));
            }
        } else if vc > 1 && let Some(w) = win_idx.and_then(|i| g.windows.get(i)) {
            menu.window_actions.push(TaskMenuEntry::new("Close window", Message::CloseWindow(w.foreign_toplevel.clone())));
        }
        menu.pin = Some(TaskMenuEntry::new("Pin to app tray", Message::TogglePinApp(g.app_id.clone())).checked(g.pinned));
        if vc > 0 {
            menu.quit = Some(TaskMenuEntry::new(if vc == 1 { "Quit" } else { "Quit All" }, Message::CloseGroupWindows(group_idx, None)));
        }
        menu
    }

    fn view_task_menu(&self, tm: &TaskMenuPopup) -> Element<'_, Message> {
        self.build_task_menu(tm.group_idx, tm.win_idx).view(TASK_MENU_ID.clone(), TASK_MENU_WIDTH)
    }

    fn handle_message(&mut self, msg: Message) -> app::Task<Message> {
        match msg {
            Message::Wayland(u) => match *u {
                WaylandUpdate::Ready(tx) => self.tx = Some(tx),
                WaylandUpdate::OutputWidth(w) => { self.output_width = Some(w); self.layout_dirty = true; }
                WaylandUpdate::InitialSyncDone => { self.initial_sync_done = true; self.layout_dirty = true; }
                WaylandUpdate::Workspaces { active, urgent } => {
                    let ws_changed = self.active_ws != active;
                    self.active_ws = active;
                    if ws_changed { self.task_anims.clear(); self.layout_dirty = true; }
                    self.urgency.on_workspaces_updated(&urgent, self.initial_sync_done, Instant::now());
                }
                WaylandUpdate::Add(i) | WaylandUpdate::Update(i) => { self.upsert_window(i); self.layout_dirty = true; return self.sync_preview(); }
                WaylandUpdate::Remove(h) => { self.remove_window(&h); self.layout_dirty = true; return self.sync_preview(); }
                WaylandUpdate::Thumbnail { handle, width, height, rgba } if self.preview_popup.is_some() => { self.thumbnails.insert(handle, image::Handle::from_rgba(width, height, rgba)); }
                WaylandUpdate::Thumbnail { .. } => {}
                WaylandUpdate::ActivateSlot(s) => if let Some(i) = s.checked_sub(1).filter(|&i| i < self.groups.len()) {
                    let vis = self.groups[i].visible_windows(&self.active_ws);
                    if vis.is_empty() { return self.spawn_group(i); }
                    if vis.len() == 1 { let (h, a) = (vis[0].1.foreign_toplevel.clone(), TaskGroup::window_is_active(vis[0].1)); self.send_req(if a { WaylandRequest::Minimize(h) } else { WaylandRequest::Activate(h) }); }
                    else { self.cycle_window(i, true); }
                }
            },
            Message::ModifiersChanged(m) => self.modifiers = m,
            Message::PointerMoved { id, x } => {
                let (id, x) = crate::hover::take_drag_motion().unwrap_or((id, x));
                if self.core.main_window_id() == Some(id) {
                    let task = self.update_drag(x);
                    if !self.is_dragging() { crate::hover::disarm_drag_motion(); }
                    return task;
                }
            }
            Message::ButtonPress { group_idx: gi, win_idx: wi, anchor_x: ax, btn_w: bw } if !self.is_dragging() => {
                self.hover_gen = self.hover_gen.wrapping_add(1); self.pending_preview_gen = None;
                let Some(g) = self.groups.get(gi) else { return Task::none() };
                let cp = self.preview_popup.is_some() && (wi.is_some() || g.visible_window_count(&self.active_ws) <= 1);
                let (ak, pm) = (g.app_key.clone(), PanelMetrics::for_height(self.panel_height));
                let spans = self.group_spans(&pm, &self.compute_layout(&pm));
                let (sx, sx1) = spans.get(gi).copied().unwrap_or((ax as f32, ax as f32 + bw as f32));
                let (gw, off) = ((sx1 - sx).max(1.0), self.reorder_anims.get(&ak).map_or(0.0, |a| a.current_offset(Instant::now())));
                let (vx0, sxp) = ((sx + off).clamp(0.0, (spans_total_width(&spans) - gw).max(0.0)), self.last_pointer_x.unwrap_or(ax as f32 + bw as f32 * 0.5));
                self.drag_state = Some(DragState { app_key: ak, group_idx: gi, win_idx: wi, press_x: sxp, grab_offset_x: (sxp - vx0).clamp(0.0, gw), caught_anim: off.abs() >= 0.01, current_x: sxp, dragging: false });
                if cp { return self.close_preview(); }
            }
            Message::ButtonPress { .. } => {}
            Message::LeftMouseReleased => {
                let pending = crate::hover::take_drag_motion();
                crate::hover::reset_drag_motion();
                let drag_task = if let Some((id, x)) = pending && self.core.main_window_id() == Some(id) && self.drag_state.is_some() {
                    self.update_drag(x)
                } else {
                    Task::none()
                };
                if let Some(d) = self.drag_state.take() {
                    if d.dragging {
                        self.hovered = None; self.hover_glows.clear_all();
                        self.hover_watch = false; self.hover_fast = false; crate::hover::reset_pointer();
                        self.layout_dirty = true;
                        self.finish_drag(d);
                        return drag_task;
                    } else { return Task::batch([drag_task, self.click_slot(d.group_idx, d.win_idx)]); }
                }
                return drag_task;
            }
            Message::ScrollGroup { group_idx, delta } => {
                let (y, now) = (match delta { mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. } => y }, Instant::now());
                if y.abs() > 0.01 && self.last_scroll_at.is_none_or(|p| now.duration_since(p) >= Duration::from_millis(90)) { self.last_scroll_at = Some(now); self.cycle_window(group_idx, y < 0.0); }
            }
            Message::HoverFrameTick(now) => {
                self.hover_watch = true;
                let mut task = Task::none();
                let sample = crate::hover::take_pending();
                let quiet_tick = sample.is_none();
                self.hover_fast = !quiet_tick;
                if quiet_tick { crate::hover::mark_quiet(); }
                if let Some(sample) = sample {
                    if sample.left || sample.x.is_none() {
                        self.last_pointer_x = None;
                        if self.hovered.take().is_some() {
                            self.hover_glows.clear(now);
                            self.pending_preview_gen = None;
                            task = self.schedule_close();
                        }
                        crate::hover::reset_drag_motion();
                        if let Some(d) = self.drag_state.take() && d.dragging { self.finish_drag(d); }
                    } else if self.drag_state.is_none() {
                        let x = sample.x.unwrap();
                        let pm = PanelMetrics::for_height(self.panel_height);
                        let l = self.compute_layout(&pm);
                        let (_, slots) = self.hover_geometry(&pm, &l, now);
                        crate::hover::set_zone(slots.first().zip(slots.last()).map(|(a, b)| (a.x0, b.x1)));
                        match hover_hit_test(x, &slots) {
                            Some(hit) => {
                                self.last_pointer_x = Some(x);
                                let entered = self.hover_glows.hover(hit.slot_idx, hit.x_norm, now);
                                self.hovered = Some(hit.slot_idx);
                                if entered
                                    || (self.preview_popup.is_none()
                                        && self.task_menu.is_none()
                                        && self.pending_preview_gen.is_none()
                                        && self.groups.get(hit.group_idx).is_some_and(|g| g.has_visible_windows(&self.active_ws)))
                                {
                                    task = self.schedule_preview(hit.group_idx);
                                }
                            }
                            None => if self.hovered.take().is_some() {
                                self.last_pointer_x = None;
                                self.hover_glows.clear(now);
                                self.pending_preview_gen = None;
                                task = self.schedule_close();
                            },
                        }
                    }
                }
                self.hover_glows.tick(now);
                if quiet_tick && !self.hover_glows.is_animating() && !crate::hover::has_pending() {
                    self.hover_watch = false;
                    self.hover_fast = false;
                    crate::hover::stop_watching();
                }
                return task;
            }
            Message::PreviewDelayElapsed { group_idx, token } if self.pending_preview_gen == Some(token) && self.hover_gen == token && should_allow_hover_preview(self.drag_state.is_some(), self.task_menu.is_some(), self.hovered.is_some()) => {
                self.pending_preview_gen = None; return self.open_preview(group_idx);
            }
            Message::PreviewDelayElapsed { .. } => {}
            Message::PointerSurfaceEvent { id, entered } => {
                if self.core.main_window_id() == Some(id) && !entered {
                    self.hovered = None; self.last_pointer_x = None; self.pending_preview_gen = None;
                    self.hover_glows.clear(Instant::now());
                    self.hover_watch = false; self.hover_fast = false; crate::hover::reset_pointer(); crate::hover::reset_drag_motion();
                    if let Some(d) = self.drag_state.take() && d.dragging { self.finish_drag(d); }
                    return self.schedule_close();
                } else if self.preview_popup.as_ref().is_some_and(|p| p.id == id) {
                    self.popup_hovered = entered;
                    if entered { self.hover_gen = self.hover_gen.wrapping_add(1); }
                    else { self.hovered_preview_win = None; self.clear_peek(); if self.hovered.is_none() { return self.schedule_close(); } }
                }
            }
            Message::ClosePreviewIfUnhovered(t) if self.hover_gen == t && self.hovered.is_none() && !self.popup_hovered => return self.close_preview(),
            Message::ClosePreviewIfUnhovered(_) => {}
            Message::PeekCardEnter { handle, identifier, app_id, title } => { self.hovered_preview_win = Some(handle); self.peek_active = true; send_peek_window(&identifier, &app_id, &title); }
            Message::PeekCardExit(h) if self.hovered_preview_win.as_ref() == Some(&h) => { self.hovered_preview_win = None; self.clear_peek(); }
            Message::PeekCardExit(_) => {}
            Message::LaunchNewInstance(i) => return Task::batch([self.close_task_menu(), self.close_preview(), self.spawn_group(i)]),
            Message::LaunchTask { group_idx, action, gpu: gpu_pref } => return Task::batch([self.close_task_menu(), self.close_preview(), self.spawn_group_action(group_idx, action, gpu_pref)]),
            Message::ActivateWindow(h) => {
                self.hover_gen = self.hover_gen.wrapping_add(1); self.clear_peek(); self.send_req(WaylandRequest::Activate(h));
                return Task::batch([self.close_task_menu(), self.close_preview()]);
            }
            Message::WindowAction(r) => { let c = self.close_task_menu(); self.send_req(r); return c; }
            Message::CloseWindow(h) => { let c = self.close_task_menu(); if self.hovered_preview_win.as_ref() == Some(&h) { self.hovered_preview_win = None; self.clear_peek(); } self.send_req(WaylandRequest::Close(h)); return c; }
            Message::CloseGroupWindows(gi, wi) => {
                let c = self.close_task_menu();
                let hs: Vec<_> = self.groups.get(gi).map(|g| match wi { Some(i) => g.windows.get(i).map(|w| w.foreign_toplevel.clone()).into_iter().collect(), None => g.visible_windows(&self.active_ws).into_iter().map(|(_, w)| w.foreign_toplevel.clone()).collect() }).unwrap_or_default();
                for h in hs { self.send_req(WaylandRequest::Close(h)); }
                return c;
            }
            Message::OpenTaskMenu { group_idx: gi, win_idx: wi, anchor_x: ax, btn_w: bw } if !self.is_dragging() => {
                self.hover_gen = self.hover_gen.wrapping_add(1);
                let (c1, c2) = (self.close_preview(), self.close_task_menu());
                if self.groups.get(gi).is_none() { return Task::batch([c1, c2]); }
                let (pw, eh) = (TASK_MENU_WIDTH as u32, self.build_task_menu(gi, wi).height());
                let bh = PanelMetrics::for_height(self.panel_height).bar_h.round() as i32;
                let open = surface::surface_task(surface::action::app_popup(
                    |_| surface::action::LiveSettings { blur: Some(false), ..Default::default() },
                    move |app: &mut Self| {
                        let id = window::Id::unique();
                        app.task_menu = Some(TaskMenuPopup { id, group_idx: gi, win_idx: wi });
                        let s = app.core.applet.get_popup_settings(app.core.main_window_id().unwrap(), id, None, None, None);
                        ui::configure_taskbar_popup(s, Limits::NONE.min_width(pw as f32).max_width(pw as f32).min_height(1.0).max_height((eh + 120.0) as f32), true, Rectangle { x: ax, y: 0, width: bw.max(30), height: bh }, TASKBAR_POPUP_GAP_PX, (Anchor::Top, Gravity::Top))
                    }, None,
                ));
                return Task::batch([c1, c2, open]);
            }
            Message::OpenTaskMenu { .. } => {}
            Message::TogglePinApp(id) => { let c = self.close_task_menu(); if let Ok((u, _)) = toggle_pinned_task(&id) { self.sync_pins(u); } return c; }
            Message::TasksConfigUpdated => { self.config = load_tasks_config(); self.has_custom_panel_applets = panel_has_custom_center_or_trailing_left_applets(); self.task_anims.clear(); self.hovered = None; self.hover_glows.clear_all(); self.hover_watch = false; self.hover_fast = false; crate::hover::reset_pointer(); self.layout_dirty = true; }
            Message::PanelHeightChanged(h) => { self.panel_height = h; self.has_custom_panel_applets = panel_has_custom_center_or_trailing_left_applets(); self.task_anims.clear(); self.hovered = None; self.hover_glows.clear_all(); self.hover_watch = false; self.hover_fast = false; crate::hover::reset_pointer(); self.layout_dirty = true; }
            Message::PanelPluginsChanged(v) => { self.has_custom_panel_applets = v; }
            Message::CaptureTick => if let Some(p) = &self.preview_popup && let Some(g) = self.preview_group(p) {
                let vis = g.visible_windows(&self.active_ws);
                let hs: Vec<_> = vis.iter().take(compute_preview_layout(vis.len(), self.output_width).visible_count).map(|(_, w)| w.foreign_toplevel.clone()).collect();
                if !hs.is_empty() { self.send_req(WaylandRequest::CaptureOnce(hs)); }
            }
            Message::FlashTick => self.launch_flashes.retain(|_, s| s.elapsed().as_millis() < u128::from(LAUNCH_FLASH_DURATION_MS)),
            Message::LaunchTimeout { app_key, token } => { self.pending_launches.clear_if_token_matches(&app_key, token); self.pending_launches.prune_expired(Instant::now()); }
            Message::ReorderAnimTick => {
                let drag_task = if let Some((id, x)) = crate::hover::take_drag_motion() && self.core.main_window_id() == Some(id) {
                    self.update_drag(x)
                } else {
                    Task::none()
                };
                let now = Instant::now(); self.reorder_anims.retain(|_, a| a.is_active(now));
                if self.settling_key.as_ref().is_some_and(|k| !self.reorder_anims.contains_key(k)) { self.settling_key = None; }
                self.task_anims.prune_finished(now);
                return drag_task;
            }
            Message::PopupClosed(id) => {
                if self.preview_popup.as_ref().is_some_and(|p| p.id == id) { self.preview_popup = None; self.clear_preview_state(); }
                if self.task_menu.as_ref().is_some_and(|m| m.id == id) { self.task_menu = None; }
            }
            Message::PinsUpdated => if self.drag_state.is_none() { self.sync_pins(load_pinned_tasks()); },
            Message::OpenSettings(p) => ui::spawn_settings_clean_env(Some(p)),
            Message::OpenAeroSettings => { let _ = request_open_aero_settings(); }
            Message::Surface(a) => return surface::surface_task(a),
        }
        Task::none()
    }
}

impl cosmic::Application for AeroTasks {
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = "com.aerospace.AeroTasks";
    fn core(&self) -> &app::Core { &self.core }
    fn core_mut(&mut self) -> &mut app::Core { &mut self.core }
    fn init(core: app::Core, _: ()) -> (Self, app::Task<Message>) {
        crate::hover::set_main_window(core.main_window_id());
        crate::hover::reset_pointer();
        let loc = fde::get_languages_from_env();
        let groups = load_pinned_tasks().into_iter().map(|p| TaskGroup::from_app(&loc, p.clone(), p, true, Vec::new())).collect();
        let gpus: Option<Arc<[gpu::Descriptor]>> = futures::executor::block_on(async {
            let sys = zbus::Connection::system().await.ok()?;
            cosmic_launch::gpu::enumerate(&sys).await.map(|iter| Arc::from(iter.collect::<Vec<_>>()))
        });
        (Self {
            core, locales: Arc::from(loc), tx: None, config: load_tasks_config(), groups, active_ws: HashSet::new(),
            initial_sync_done: false, urgency: UrgencyTracker::default(),
            hovered: None, hover_glows: HoverGlowState::default(), hover_watch: false, hover_fast: false, hover_gen: 0, pending_preview_gen: None, preview_popup: None, hovered_preview_win: None, popup_hovered: false,
            peek_active: false, task_menu: None, launch_flashes: HashMap::new(), pending_launches: PendingLaunches::default(), gpus,
            thumbnails: HashMap::new(), panel_height: panel_height_px(), output_width: None, modifiers: keyboard::Modifiers::empty(),
            last_pointer_x: None, drag_state: None, reorder_anims: HashMap::new(), settling_key: None,
            task_anims: TaskAnimState::default(), last_scroll_at: None,
            minimize_rects: HashMap::new(), layout_dirty: true, has_custom_panel_applets: panel_has_custom_center_or_trailing_left_applets(),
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
    fn on_close_requested(&self, id: window::Id) -> Option<Message> { Some(Message::PopupClosed(id)) }
    fn on_escape(&mut self) -> app::Task<Message> { Task::batch([self.close_task_menu(), self.close_preview()]) }
    fn style(&self) -> Option<cosmic::iced::theme::Style> { Some(cosmic::applet::style()) }

    fn subscription(&self) -> Subscription<Message> {
        crate::hover::set_main_window(self.core.main_window_id());
        let mut subs = vec![
            crate::wayland::subscription().map(|u| Message::Wayland(Box::new(u))),
            AppListFavorites::subscription("com.system76.CosmicAppList").map(|_| Message::PinsUpdated),
            panel_size_subscription().map(Message::PanelHeightChanged),
            TasksConfigWatch::subscription(AERO_TASKS_CONFIG_ID).map(|_| Message::TasksConfigUpdated),
            cosmic::cosmic_config::config_subscription::<_, PanelPluginsWatch>(std::any::TypeId::of::<PanelPluginsWatch>(), std::borrow::Cow::Borrowed(COSMIC_PANEL_CONFIG_ID), 1).map(|u| Message::PanelPluginsChanged(u.config.0)),
            cosmic::iced::event::listen_with(|ev, _, id| match ev {
                Event::Mouse(mouse::Event::CursorLeft) => {
                    if crate::hover::is_main_window(id) {
                        if crate::hover::record_leave(id) { Some(Message::HoverFrameTick(Instant::now())) } else { None }
                    } else { Some(Message::PointerSurfaceEvent { id, entered: false }) }
                }
                Event::Window(window::Event::Unfocused) => Some(Message::PointerSurfaceEvent { id, entered: false }),
                Event::Mouse(mouse::Event::CursorEntered) => {
                    if crate::hover::is_main_window(id) { None } else { Some(Message::PointerSurfaceEvent { id, entered: true }) }
                }
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => { LEFT_BUTTON_DOWN.store(true, Ordering::Relaxed); crate::hover::reset_drag_motion(); None }
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => { LEFT_BUTTON_DOWN.store(false, Ordering::Relaxed); Some(Message::LeftMouseReleased) }
                Event::Mouse(mouse::Event::CursorMoved { position }) => {
                    if LEFT_BUTTON_DOWN.load(Ordering::Relaxed) {
                        if crate::hover::record_drag_motion(id, position.x) { Some(Message::PointerMoved { id, x: position.x }) } else { None }
                    } else if crate::hover::record_motion(id, position.x) {
                        Some(Message::HoverFrameTick(Instant::now()))
                    } else { None }
                }
                Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => Some(Message::ModifiersChanged(m)),
                _ => None,
            }),
        ];
        if self.preview_popup.is_some() && (self.hovered.is_some() || self.popup_hovered) { subs.push(cosmic::iced::time::every(Duration::from_millis(500)).map(|_| Message::CaptureTick)); }
        if !self.launch_flashes.is_empty() || self.urgency.any_animating(Instant::now()) { subs.push(cosmic::iced::time::every(Duration::from_millis(33)).map(|_| Message::FlashTick)); }
        if needs_anim_tick(self.is_dragging(), self.reorder_anims.is_empty(), &self.task_anims) { subs.push(cosmic::iced::time::every(Duration::from_millis(16)).map(|_| Message::ReorderAnimTick)); }
        if self.hover_watch || self.hover_glows.is_animating() {
            let ms = hover_frame_ms(self.hover_fast);
            subs.push(cosmic::iced::time::every(Duration::from_millis(ms)).map(|_| Message::HoverFrameTick(Instant::now())));
        }
        Subscription::batch(subs)
    }

    fn update(&mut self, msg: Message) -> app::Task<Message> {
        let task = self.handle_message(msg);
        let layout_changed = self.layout_dirty;
        if layout_changed {
            self.publish_minimize_rects();
            self.layout_dirty = false;
        }
        if layout_changed || !self.reorder_anims.is_empty() || !self.task_anims.is_empty() {
            self.sync_hover_zone();
        }
        task
    }

    fn view(&self) -> Element<'_, Message> {
        let pm = PanelMetrics::for_height(self.panel_height);
        let l = self.compute_layout(&pm);
        let now = Instant::now();
        let active_drag = self.drag_state.as_ref().filter(|d| d.dragging);
        let (layered, suppress) = (active_drag.is_some() || self.reorder_anims.values().any(|a| a.is_active(now)), active_drag.is_some());

        let closing_groups = self.task_anims.closing_groups();
        let (mut cg_idx, mut si, mut cur_x, mut last_gap_px) = (0usize, 0usize, 0.0_f32, 0.0_f32);
        let mut rendered: Vec<(Option<usize>, &str, f32, f32, f32, Element<'_, Message>)> =
            Vec::with_capacity(self.groups.len() + closing_groups.len());
        let mut push_closing = |limit: usize, rendered: &mut Vec<_>, cur_x: &mut f32, last_gap_px: &mut f32| {
            while cg_idx < closing_groups.len() && closing_groups[cg_idx].group_pos <= limit {
                let gh = &closing_groups[cg_idx];
                if let Some((w, gap_px, el)) = render_closing_group(gh, &pm, *cur_x, now, self.accent) {
                    rendered.push((None, gh.app_key.as_str(), *cur_x, w, gap_px, el));
                    *cur_x += w + gap_px;
                    *last_gap_px = gap_px;
                }
                cg_idx += 1;
            }
        };

        for (gi, g) in self.groups.iter().enumerate() {
            push_closing(gi, &mut rendered, &mut cur_x, &mut last_gap_px);
            let sx = cur_x;
            let (key, vis, col) = (g.app_key.as_str(), g.visible_windows(&self.active_ws), l.collapsed_groups.get(gi).copied().unwrap_or(true));
            let (fl, lnch, drag) = (
                self.launch_flashes.get(key).map_or(0.0, |s| launch_flash_intensity(s.elapsed().as_millis() as u64)),
                self.pending_launches.is_launching(&g.app_id, now),
                active_drag.is_some_and(|d| d.group_idx == gi),
            );
            let group_anim = self.task_anims.group_anim(key).filter(|a| a.anim.is_active(now));
            let tile_ghosts = self.task_anims.closing_tiles_for(key, now);

            let mk = |si: usize, wi: Option<usize>, tp: TilePosition, ax: f32, w: f32, cw: Option<f32>, pin_cw: Option<f32>, lbl: Option<String>, run: bool, act: bool, urg: f32| ButtonSpec {
                group_idx: gi, win_idx: wi, tile_pos: tp, anchor_x: ax.round() as i32, btn_width: w, btn_height: pm.bar_h,
                content_width: cw, pin_compact_w: pin_cw, interactive: true,
                icon_size: pm.task_icon_size, label_font_size: pm.task_label_font_size, label: lbl, running: run, active: act,
                left_neighbor_active: false, right_neighbor_active: false, grouped_sliver: false,
                hovered: !suppress && self.hovered == Some(si),
                hover_glow: (!suppress).then(|| self.hover_glows.sample(si, now)).flatten(),
                launching: lnch, flash_intensity: fl, urgent_intensity: urg, is_dragging: drag, accent_rgb: self.accent,
            };

            let anim_dims = |steady: f32| match group_anim {
                Some(GroupWidthAnim { kind: GroupAnimKind::NewGroup, anim }) => (anim.current_width_to(steady, now), Some(steady), None, anim.gap_factor(now)),
                Some(GroupWidthAnim { kind: GroupAnimKind::PinExpand { compact_w }, anim }) => (anim.current_width_to(steady, now), Some(steady), Some(*compact_w), 1.0),
                _ => (steady, None, None, 1.0),
            };
            let (item_w, gap_factor, el): (f32, f32, Element<'_, Message>) = if vis.is_empty() {
                si += 1;
                let urg = self.urgency.group_urgent_intensity(g.windows.iter().map(|w| &w.foreign_toplevel), now);
                if let Some(GroupWidthAnim { kind: GroupAnimKind::PinCollapse { compact_w, label, was_active }, anim }) = group_anim {
                    let w = anim.current_width_to(pm.task_compact_w, now);
                    let cw = anim.from_w.max(pm.task_compact_w);
                    (w, 1.0, view_task_button(g, mk(si - 1, None, TilePosition::Single, sx, w, Some(cw), Some(*compact_w), Some(label.clone()), true, *was_active, urg)))
                } else {
                    (pm.task_compact_w, 1.0, view_task_button(g, mk(si - 1, None, TilePosition::Single, sx, pm.task_compact_w, None, None, None, false, false, urg)))
                }
            } else if col || !l.labeled {
                let (w, cw, pin_cw, gf) = anim_dims(if l.labeled { l.button_width } else { pm.task_compact_w });
                let urg = self.urgency.group_urgent_intensity(g.windows.iter().map(|w| &w.foreign_toplevel), now);
                let lbl = l.labeled.then(|| g.foremost(&self.active_ws).map(|(_, w)| w.title.as_str()).filter(|t| !t.is_empty()).unwrap_or(&g.display_name).to_string());
                let mut sp = mk(si, None, TilePosition::Single, sx, w, cw, pin_cw, lbl, true, g.is_active_on(&self.active_ws), urg);
                sp.grouped_sliver = vis.len() >= 2;
                si += 1;
                (w, gf, view_task_button(g, sp))
            } else if vis.len() == 1 && tile_ghosts.is_empty() {
                let (w, cw, pin_cw, gf) = anim_dims(l.button_width);
                let (wi, win) = vis[0];
                let urg = self.urgency.window_urgent_intensity(&win.foreign_toplevel, now);
                let lbl = Some(if win.title.is_empty() { g.display_name.clone() } else { win.title.clone() });
                si += 1;
                (w, gf, view_task_button(g, mk(si - 1, Some(wi), TilePosition::Single, sx, w, cw, pin_cw, lbl, true, TaskGroup::window_is_active(win), urg)))
            } else {
                enum VTile<'a> {
                    Live { wi: usize, win: &'a ToplevelInfo, w: f32, cw: Option<f32>, active: bool, urg: f32 },
                    Ghost { gh: &'a ClosingTileGhost, w: f32 },
                }
                let mut vtiles: Vec<VTile<'_>> = Vec::with_capacity(vis.len() + tile_ghosts.len());
                let mut tg_idx = 0usize;
                for (live_pos, (wi, win)) in vis.iter().copied().enumerate() {
                    while tg_idx < tile_ghosts.len() && tile_ghosts[tg_idx].slot_pos <= live_pos {
                        let gh = tile_ghosts[tg_idx];
                        let gw = gh.anim.current_width(now);
                        if gw >= 0.5 { vtiles.push(VTile::Ghost { gh, w: gw }); }
                        tg_idx += 1;
                    }
                    let tw = self.task_anims.tile_current_width(&win.foreign_toplevel, l.button_width, now);
                    let cw = self.task_anims.is_tile_animating(&win.foreign_toplevel, now).then_some(l.button_width);
                    let act = TaskGroup::window_is_active(win);
                    let urg = self.urgency.window_urgent_intensity(&win.foreign_toplevel, now);
                    vtiles.push(VTile::Live { wi, win, w: tw, cw, active: act, urg });
                }
                while tg_idx < tile_ghosts.len() {
                    let gh = tile_ghosts[tg_idx];
                    let gw = gh.anim.current_width(now);
                    if gw >= 0.5 { vtiles.push(VTile::Ghost { gh, w: gw }); }
                    tg_idx += 1;
                }
                if vtiles.len() == 1 {
                    match vtiles.pop().unwrap() {
                        VTile::Live { wi, win, w, cw, active, urg } => {
                            let lbl = Some(if win.title.is_empty() { g.display_name.clone() } else { win.title.clone() });
                            si += 1;
                            (w, 1.0, view_task_button(g, mk(si - 1, Some(wi), TilePosition::Single, sx, w, cw, None, lbl, true, active, urg)))
                        }
                        VTile::Ghost { gh, w } => {
                            let sp = ButtonSpec::ghost(gi, TilePosition::Single, sx, w, gh.from_w, &pm, Some(gh.label.clone()), gh.was_active, false, false, false, self.accent);
                            (w, 1.0, view_task_button(g, sp))
                        }
                    }
                } else {
                    let n = vtiles.len();
                    let flags: Vec<bool> = vtiles.iter().map(|t| match t { VTile::Live { active, .. } => *active, VTile::Ghost { gh, .. } => gh.was_active }).collect();
                    let any_active = flags.iter().any(|&a| a);
                    let any_urgent = vtiles.iter().any(|t| matches!(t, VTile::Live { urg, .. } if *urg > 0.01));
                    let (mut tile_x, mut total_w) = (sx, 0.0_f32);
                    let tiles: Vec<Element<'_, Message>> = vtiles.into_iter().enumerate().map(|(pos, vt)| {
                        let tp = if pos == 0 { TilePosition::First } else if pos + 1 == n { TilePosition::Last } else { TilePosition::Middle };
                        let (l_act, r_act) = (pos > 0 && flags[pos - 1], pos + 1 < n && flags[pos + 1]);
                        match vt {
                            VTile::Live { wi, win, w, cw, active, urg } => {
                                let lbl = Some(if win.title.is_empty() { g.display_name.clone() } else { win.title.clone() });
                                let mut sp = mk(si, Some(wi), tp, tile_x, w, cw, None, lbl, true, active, urg);
                                sp.left_neighbor_active = l_act; sp.right_neighbor_active = r_act;
                                si += 1; tile_x += w; total_w += w;
                                view_task_button(g, sp)
                            }
                            VTile::Ghost { gh, w } => {
                                let sp = ButtonSpec::ghost(gi, tp, tile_x, w, gh.from_w, &pm, Some(gh.label.clone()), gh.was_active, l_act, r_act, false, self.accent);
                                tile_x += w; total_w += w;
                                view_task_button(g, sp)
                            }
                        }
                    }).collect();
                    (total_w, 1.0, wrap_shared_group_frame(tiles, total_w, pm.bar_h, any_active, any_urgent, drag, self.accent))
                }
            };
            let gap_px = GROUP_GAP * gap_factor;
            rendered.push((Some(gi), key, sx, item_w, gap_px, el));
            cur_x += item_w + gap_px;
            last_gap_px = gap_px;
        }
        push_closing(usize::MAX, &mut rendered, &mut cur_x, &mut last_gap_px);

        let tx = cur_x;
        let gtw = (cur_x - last_gap_px).max(0.0);
        let ew = if self.has_custom_panel_applets { 16.0 } else { (available_taskbar_width_px(self.output_width, &pm) - tx - 48.0).max(32.0) };
        let ectx = win7_context_menu(container(widget::space::horizontal().width(Length::Fixed(ew))).width(Length::Fixed(ew)).height(Length::Fixed(pm.bar_h)),
            vec![context_menu_item("Panel settings", Message::OpenSettings("panel")), context_menu_item("Taskbar & Start Menu settings", Message::OpenAeroSettings), context_menu_item("Appearance settings", Message::OpenSettings("appearance"))],
            self.core.main_window_id(), 230, Message::Surface);
        let content: Element<'_, Message> = if !layered {
            let mut tasks: Vec<Element<'_, Message>> = Vec::with_capacity(rendered.len() * 2);
            for (_, _, _, _, gap_px, e) in rendered {
                tasks.push(e);
                if gap_px >= 0.1 {
                    tasks.push(widget::space::horizontal().width(Length::Fixed(gap_px)).height(Length::Fixed(pm.bar_h)).into());
                }
            }
            let tasks: Element<'_, Message> = if tasks.is_empty() {
                widget::space::horizontal().width(Length::Fixed(0.0)).height(Length::Fixed(pm.bar_h)).into()
            } else {
                row::with_children(tasks).spacing(0).align_y(Vertical::Center).into()
            };
            // Hover is tracked by the global pointer listener, which maps pointer x across
            // the task strip and its interior gaps into one coalesced frame tick.
            row::with_children(vec![tasks, ectx]).spacing(0).align_y(Vertical::Center).into()
        } else {
            let sw = tx + ew;
            let base: Element<'_, Message> = if tx < 0.1 { ectx } else {
                let track = widget::space::horizontal().width(Length::Fixed(tx)).height(Length::Fixed(pm.bar_h));
                row::with_children(vec![track.into(), ectx]).spacing(0).align_y(Vertical::Center).into()
            };
            let put = |el, x: f32| Element::from(container(el).width(Length::Fixed(sw)).height(Length::Fixed(pm.bar_h)).padding(Padding::new(0.0).left(x)).align_x(Horizontal::Left).align_y(Vertical::Center));
            let (mut layers, mut fg) = (vec![base], None);
            for (opt_gi, key, sx, gw, _, el) in rendered {
                if let Some(gi) = opt_gi {
                    if let Some(d) = active_drag && d.group_idx == gi { fg = Some(put(el, clamped_drag_left(d.current_x, d.grab_offset_x, gw, gtw))); }
                    else {
                        let off = self.reorder_anims.get(key).map_or(0.0, |a| a.current_offset(now));
                        let ly = put(el, (sx + off).clamp(0.0, (gtw - gw).max(0.0)));
                        if active_drag.is_none() && self.settling_key.as_deref() == Some(key) && off.abs() >= 0.01 { fg = Some(ly); } else { layers.push(ly); }
                    }
                } else {
                    layers.push(put(el, sx));
                }
            }
            if let Some(f) = fg { layers.push(f); }
            stack(layers).width(Length::Fixed(sw)).height(Length::Fixed(pm.bar_h)).into()
        };
        self.core.applet.autosize_window(content).into()
    }

    fn view_window(&self, id: window::Id) -> Element<'_, Message> {
        if let Some(tm) = &self.task_menu && tm.id == id { return self.view_task_menu(tm); }
        if let Some(p) = &self.preview_popup && p.id == id { return self.view_preview(p); }
        widget::space::horizontal().into()
    }
}

fn should_allow_hover_preview(press_or_drag: bool, task_menu: bool, hov: bool) -> bool { !press_or_drag && !task_menu && hov }

#[cfg(test)]
mod click_preview_tests {
    use super::should_allow_hover_preview;
    #[test] fn hover_preview_is_blocked_while_mouse_button_is_pressed_before_drag_threshold() {
        assert!(should_allow_hover_preview(false, false, true) && !should_allow_hover_preview(true, false, true) && !should_allow_hover_preview(false, true, true) && !should_allow_hover_preview(false, false, false));
    }
}
