// SPDX-License-Identifier: GPL-3.0-only
use std::any::TypeId;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use aero_common::define_config_watch;
use aero_common::panel::{AERO_START_CONFIG_ID, SMALL_PANEL_HEIGHT, STANDARD_PANEL_HEIGHT, set_small_icons_mode};
use aero_common::pins::{is_pinned_task, load_pinned_tasks, toggle_pinned_task};
use aero_common::prelude::*;
use aero_common::tasks_config::{CombineMode, TasksConfig, load_tasks_config, save_tasks_config};
use cosmic::Application;
use cosmic::applet::cosmic_panel_config::PanelAnchor;
use cosmic::cctk::sctk::reexports::calloop;
use cosmic::cctk::sctk::reexports::protocols::xdg::shell::client::xdg_positioner::ConstraintAdjustment;
use cosmic::cosmic_config::{self, ConfigGet};
use cosmic::desktop::fde;
use cosmic::iced::event::Status as EventStatus;
use cosmic::iced::futures::SinkExt;
use cosmic::iced::keyboard::{self, Key, key::Named};
use cosmic::iced::platform_specific::runtime::wayland::CornerRadius;
use cosmic::iced::platform_specific::runtime::wayland::popup::{SctkPopupSettings, SctkPositioner};
use cosmic::iced::platform_specific::shell::commands::{activation::request_token, blur as wayland_blur, popup as wayland_popup};
use cosmic::iced::widget::{operation, scrollable::AbsoluteOffset};
use cosmic::iced::{Point, Size, stream};
use pop_launcher::{GpuPreference, Response, SearchResult};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::net::UnixListener;
use tokio::sync::mpsc;

use crate::avatar::*;
use crate::catalog::*;
use crate::config::*;
use crate::hover_aim::*;
use crate::launch::*;
use crate::launcher::*;
use crate::nav::*;
use crate::orb::{ORB_CLOSE_GRACE_MS, OrbState};
use crate::orb_bleed::*;
use crate::places::*;
use crate::power::*;
use crate::recent_files::*;
use crate::theme::{CornerGlowSprites, load_corner_glow_sprites};
use crate::view::{view_context_menu_popup, view_start_menu};

define_config_watch!(StartSettingsTriggerWatch, "open_settings_nonce", u64, |c| c.get::<u64>("open_settings_nonce").unwrap_or(0));

#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum ActivateMod { Normal, NonDefaultGpu, ContextMenu }
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum KeyNavDir { Up, Down, Left, Right, PageUp, PageDown, Home, End, TabNext, TabPrev }
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum ScrollPane { Sidebar = 0, Categories = 1, Results = 2 }
#[derive(Debug, Clone, Copy)]
pub enum SettingChange { SmallIcons(bool), CombineMode(CombineMode), SizePreset(MenuSizePreset), SearchPosition(SearchPosition), CategoryHover, ShowDescriptions, ShowRecentFiles, AvatarOverhang, CompactRightList, Place(PlaceToggle), ResetDefaults }
#[derive(Debug, Clone, Copy)] enum DragMode { PopupTopRight { right_inset: f32, top_inset: f32 }, SidebarDivider { start_x: f32, start_sidebar_w: u32 } }

#[derive(Debug, Clone)]
pub enum ActionMenuAction {
    LaunchCatalog { id: String, gpu: GpuPreference, action: Option<String> }, LauncherContext { result_id: u32, context_id: u32 },
    ToggleFavorite(String), MoveFavorite(usize, isize), ToggleTaskbarPin(String),
    OpenPlace(PathBuf), OpenRecentFile(String), OpenRecentFileFolder(String), ClearRecentFiles,
}
#[derive(Debug, Clone)] pub struct ActionMenuItem { pub label: String, pub action: ActionMenuAction }
impl ActionMenuItem { fn new(l: impl Into<String>, action: ActionMenuAction) -> Self { Self { label: l.into(), action } } }
#[derive(Debug, Clone)] pub struct ActionMenu { pub title: String, pub items: Vec<ActionMenuItem>, pub selected: usize }
#[derive(Debug, Clone)]
pub struct BackgroundRefreshSnapshot {
    pub catalog: Catalog, pub known_app_ids: HashSet<String>, pub categories: Vec<CategoryEntry>, pub places: Vec<PlaceItem>,
    pub recent_files: Vec<RecentFile>, pub taskbar_pins: Vec<String>, pub tasks_config: TasksConfig, pub panel_height: u32, pub follow_cosmic_accent: bool,
}

#[derive(Debug, Clone)]
pub enum Message {
    Noop, ToggleMenu, ToggleMenuFromIpc, OrbHover(bool), OrbHoverTick, OrbBleedEvent(OrbBleedEvent),
    WindowEvent(window::Id, bool), PopupFocused(window::Id), PopupResized(window::Id, Size), PopupClosed(window::Id),
    OrbCloseGraceExpired(u64), SearchChanged(String), ClearSearch, SelectAllSearch, KeyNav(KeyNavDir),
    KeyActivate(ActivateMod), QuickLaunch(usize), KeyCharFallback(String), CursorMoved(window::Id, Point),
    StartPopupResize, StartSidebarResize, EndResizeDrag, DividerHover(bool), CornerGripHover(bool),
    TogglePowerOverflow, ClosePowerOverflow, CategoryHovered(CategoryId), CategorySelected(CategoryId),
    HoverAimDwell(u64), ScrollChanged(ScrollPane, f32, f32),
    LaunchCatalogApp { id: String, gpu: GpuPreference, action: Option<String> },
    OpenPlace(PathBuf), OpenRecentFile(String), ClearRecentFiles, ActivateSearchResult(usize),
    OpenAppContext(String), OpenFavoriteContext(usize, String), OpenPlaceContext(PathBuf), OpenRecentFileContext(String),
    RequestSearchContext(usize), ExecuteActionMenuItem(usize), CloseActionMenu, OpenUserSettings,
    RemoteOpenSettings(u64), OpenSettingsMenu, OpenSettingsMenuNow, LaunchCosmicSettings, Power(PowerAction),
    ToggleCustomizer, Setting(SettingChange), PanelHeightChanged(u32), AvatarLoaded(Option<StampedAvatar>),
    BackgroundRefreshDone(Box<BackgroundRefreshSnapshot>), LaunchEnvReady(LaunchEnv),
    LaunchWithToken { req: LaunchRequest, token: Option<String> }, LauncherEvent(LauncherEvent), Surface(surface::Action<Message>),
}

struct ToggleIpcSubId;
fn toggle_ipc_subscription() -> Subscription<Message> {
    Subscription::run_with(TypeId::of::<ToggleIpcSubId>(), |_| {
        stream::channel(4, |mut out: cosmic::iced::futures::channel::mpsc::Sender<Message>| async move {
            let Some(sock) = crate::toggle_socket_path() else { return };
            let _ = std::fs::remove_file(&sock);
            let Ok(l) = UnixListener::bind(&sock) else { return };
            loop {
                match l.accept().await {
                    Ok((s, _)) => {
                        let mut line = String::new();
                        if matches!(tokio::time::timeout(Duration::from_millis(50), BufReader::new(s).read_line(&mut line)).await, Ok(Ok(_)))
                            && line.trim() == "toggle" && out.send(Message::ToggleMenuFromIpc).await.is_err() { break; }
                    }
                    Err(err) => { tracing::warn!(%err, "aero-start IPC accept error"); tokio::time::sleep(Duration::from_millis(100)).await; }
                }
            }
        })
    })
}

pub struct AeroStart {
    core: app::Core, locales: Arc<[String]>, known_app_ids: HashSet<String>, user_name: String,
    pub catalog: Catalog, pub categories: Vec<CategoryEntry>, pub active_category: CategoryId,
    pub places: Vec<PlaceItem>, pub recent_files: Vec<RecentFile>, pub config: StartConfig,
    pub taskbar_pins: Vec<String>, pub orb: OrbState, orb_bleed_tx: Option<calloop::channel::Sender<OrbBleedCommand>>,
    pub avatar: AvatarState, pub corner_glow: CornerGlowSprites, pub popup: Option<window::Id>, pub context_popup: Option<window::Id>,
    surface_width: u32, surface_total_h: u32, last_cursor_pos: Point, drag_mode: Option<DragMode>,
    pub divider_hovered: bool, pub corner_grip_hovered: bool, pub power_overflow_open: bool, pub power_overflow_selected: usize,
    pub search_query: String, pub search_input_id: widget::Id, scroll_ids: [widget::Id; 3], scroll_y: [f32; 3], viewport_h: [f32; 3],
    pub nav: NavState, hover_aim: HoverAim, launcher_tx: Option<mpsc::UnboundedSender<LauncherRequest>>,
    pub launcher_unavailable: bool, pub search_pending: bool, search_seq: u64, search_focused_once: bool,
    last_resize_sent: Option<Instant>, last_refresh_at: Option<Instant>, refresh_in_flight: bool,
    pub search_results: Vec<SearchResult>, pub search_icons: Vec<Option<widget::icon::Handle>>,
    pub search_category_icons: Vec<Option<widget::icon::Handle>>, pending_context_result: Option<SearchResult>,
    pub action_menu: Option<ActionMenu>, launch_env: LaunchEnv, pub customizer_open: bool, pub panel_height: u32,
    pub tasks_config: TasksConfig, pub is_dark: bool, pub system_accent_rgb: [f32; 3], pub follow_cosmic_accent: bool, last_settings_nonce: u64,
}

impl AeroStart {
    pub fn search_active(&self) -> bool { !self.search_query.trim().is_empty() }
    pub fn user_display_name(&self) -> &str { &self.user_name }
    pub fn scroll_id(&self, p: ScrollPane) -> widget::Id { self.scroll_ids[p as usize].clone() }
    pub fn is_dragging_popup(&self) -> bool { matches!(self.drag_mode, Some(DragMode::PopupTopRight { .. })) }
    pub fn is_dragging_sidebar(&self) -> bool { matches!(self.drag_mode, Some(DragMode::SidebarDivider { .. })) }
    pub fn bleed_anchor(&self) -> BleedAnchor { match self.core.applet.anchor { PanelAnchor::Bottom => BleedAnchor::Bottom, PanelAnchor::Top => BleedAnchor::Top, _ => BleedAnchor::None } }
    pub fn result_row_height(&self) -> f32 { if self.config.compact_right_list { RESULT_ROW_H_COMPACT_LIST } else if self.config.show_descriptions { RESULT_ROW_H_DESC } else { RESULT_ROW_H_COMPACT } }
    pub fn visible_browse_apps(&self) -> Vec<&AppItem> { self.catalog.apps_for_category(self.active_category, &self.config.recent_ids) }
    pub fn visible_local_search_apps(&self) -> Vec<&AppItem> { self.catalog.search_local(&self.search_query) }
    pub fn resolved_favorites(&self) -> Vec<(usize, &AppItem)> {
        let mut out: Vec<(usize, &AppItem)> = Vec::new();
        for (i, id) in self.config.favorite_apps.iter().enumerate() { if let Some(a) = self.catalog.find_by_id(id) && !out.iter().any(|(_, e)| e.id == a.id) { out.push((i, a)); } }
        out
    }
    fn sync_bleed_render(&self) { if let Some(tx) = &self.orb_bleed_tx { let _ = tx.send(OrbBleedCommand::Render { popup_open: self.popup.is_some(), hover_progress: self.orb.hover_progress }); } }
    fn sync_bleed_cfg(&mut self) {
        let (pm, anchor) = (PanelMetrics::for_height(self.panel_height), self.bleed_anchor());
        let sprites = self.orb.ensure_slices(&pm, anchor);
        let geometry = BleedGeometry { bar_h: pm.bar_h.round() as u32, slot_w: pm.start_slot_w.round() as u32, bleed_h: pm.orb_bleed_px().round() as u32, anchor };
        if let Some(tx) = &self.orb_bleed_tx { let _ = tx.send(OrbBleedCommand::Configure { geometry, sprites }); }
        self.sync_bleed_render();
    }
    fn send_launcher(&self, r: LauncherRequest) { if let Some(tx) = &self.launcher_tx { let _ = tx.send(r); } }
    fn nav_counts(&self) -> NavCounts {
        let results = if self.search_active() { if !self.launcher_unavailable { self.search_results.len() } else { self.visible_local_search_apps().len() } }
            else if self.active_category == CategoryId::RecentFiles { if self.recent_files.is_empty() { 0 } else { self.recent_files.len() + 1 } }
            else { self.visible_browse_apps().len() };
        NavCounts { sidebar: self.places.len() + self.resolved_favorites().len(), categories: if self.search_active() { 0 } else { self.categories.len() }, results, power_rail: self.config.power_rail_layout().focus_slot_count() }
    }
    fn refresh_browse(&mut self, mark_new: bool) {
        self.catalog = Catalog::scan(&self.locales, &mut self.known_app_ids, mark_new);
        self.categories = self.catalog.categories(self.config.show_recent_files);
        if !self.categories.iter().any(|c| c.id == self.active_category) { self.active_category = CategoryId::All; }
        self.places = load_places(&self.config.places);
        self.recent_files = if self.config.show_recent_files { load_recent_files() } else { Vec::new() };
        self.nav.clamp(self.nav_counts());
    }
    fn refresh_avatar(&mut self) -> app::Task<Message> {
        self.avatar.refresh_sync();
        let Ok(u) = std::env::var("USER") else { return Task::none() };
        let prev = self.avatar.stamp.clone();
        Task::perform(async move { load_user_avatar_stamped(query_dbus_accounts_icon(u).await, prev.as_ref()) }, |r| cosmic::Action::App(Message::AvatarLoaded(r)))
    }
    fn focus_search(&self) -> app::Task<Message> { let id = self.search_input_id.clone(); Task::batch([widget::text_input::focus(id.clone()), widget::text_input::move_cursor_to_end(id)]) }
    fn reset_scrolls(&mut self) -> app::Task<Message> { self.scroll_y = [0.0; 3]; Task::batch(self.scroll_ids.iter().map(|id| operation::scroll_to(id.clone(), AbsoluteOffset { x: None, y: Some(0.0) }))) }
    fn scroll_results_top(&mut self) -> app::Task<Message> { self.scroll_y[2] = 0.0; operation::scroll_to(self.scroll_ids[2].clone(), AbsoluteOffset { x: None, y: Some(0.0) }) }
    fn scroll_active(&mut self) -> app::Task<Message> {
        let (g, c) = (self.config.geometry(), self.nav_counts());
        let (p, i, ih, pad, ex, dv) = match self.nav.column {
            FocusColumn::Sidebar => (0, self.nav.sidebar_idx, self.config.sidebar_metrics().row_height_px + 2.0, 2.0, 16.0, (g.main_glass_h as f32 - 120.0).max(160.0)),
            FocusColumn::Categories => (1, self.nav.category_idx, CATEGORY_ROW_H + 1.0, 5.0, 24.0, g.list_viewport_h),
            FocusColumn::Results => (2, self.nav.result_idx, self.result_row_height() + 1.0, 5.0, 10.0, g.list_viewport_h),
            FocusColumn::PowerRail => return Task::none(),
        };
        let vp = if self.viewport_h[p] > 10.0 { self.viewport_h[p] } else { dv };
        if let Some(y) = compute_scroll_offset(self.scroll_y[p], vp, i as f32 * ih + pad, ih, [c.sidebar, c.categories, c.results][p] as f32 * ih + ex) {
            self.scroll_y[p] = y; return operation::scroll_to(self.scroll_ids[p].clone(), AbsoluteOffset { x: None, y: Some(y) });
        }
        Task::none()
    }
    fn select_cat(&mut self, cat: CategoryId) -> app::Task<Message> {
        self.active_category = cat;
        if let Some(p) = self.categories.iter().position(|e| e.id == cat) { self.nav.category_idx = p; }
        self.nav.result_idx = 0; self.action_menu = None; self.power_overflow_open = false;
        self.scroll_results_top()
    }
    fn launch_entry(&mut self, entry: cosmic::desktop::DesktopEntryData, gpu: GpuPreference, action: Option<String>) -> app::Task<Message> {
        self.config.record_recent(&entry.id); let _ = save_config(&self.config);
        self.catalog.mark_launched(&entry.id, &mut self.known_app_ids);
        let req = LaunchRequest { entry: Arc::new(entry), action_name: action, gpu_preference: gpu };
        let tok = request_token(Some(String::from(Self::APP_ID)), self.popup).map(move |token| cosmic::Action::App(Message::LaunchWithToken { req: req.clone(), token }));
        Task::batch([tok, self.close_popup()])
    }
    fn add_pin_items(&self, items: &mut Vec<ActionMenuItem>, id: &str) {
        items.push(ActionMenuItem::new(if self.config.is_favorite(id) { "Remove from Start Favorites" } else { "Pin to Start Favorites" }, ActionMenuAction::ToggleFavorite(id.into())));
        items.push(ActionMenuItem::new(if is_pinned_task(&self.taskbar_pins, id) { "Unpin from Taskbar" } else { "Pin to Taskbar" }, ActionMenuAction::ToggleTaskbarPin(id.into())));
    }
    fn app_menu(&self, it: &AppItem, fav: Option<usize>) -> ActionMenu {
        let mut items = vec![ActionMenuItem::new("Open", ActionMenuAction::LaunchCatalog { id: it.id.clone(), gpu: GpuPreference::Default, action: None })];
        for (gi, lbl) in gpu_context_labels(self.launch_env.gpus.as_deref().unwrap_or_default(), it.entry.prefers_dgpu) { items.push(ActionMenuItem::new(lbl, ActionMenuAction::LaunchCatalog { id: it.id.clone(), gpu: GpuPreference::SpecificIdx(gi as u32), action: None })); }
        for a in &it.entry.desktop_actions { items.push(ActionMenuItem::new(a.name.as_str(), ActionMenuAction::LaunchCatalog { id: it.id.clone(), gpu: GpuPreference::Default, action: Some(a.name.clone()) })); }
        if let Some(i) = fav {
            if i > 0 { items.push(ActionMenuItem::new("Move Up", ActionMenuAction::MoveFavorite(i, -1))); }
            if i + 1 < self.config.favorite_apps.len() { items.push(ActionMenuItem::new("Move Down", ActionMenuAction::MoveFavorite(i, 1))); }
        }
        self.add_pin_items(&mut items, &it.id);
        ActionMenu { title: it.name.clone(), items, selected: 0 }
    }
    fn recent_menu(title: String, uri: String) -> ActionMenu {
        ActionMenu { title, selected: 0, items: vec![ActionMenuItem::new("Open", ActionMenuAction::OpenRecentFile(uri.clone())), ActionMenuItem::new("Open Containing Folder", ActionMenuAction::OpenRecentFileFolder(uri)), ActionMenuItem::new("Clear Recent Files", ActionMenuAction::ClearRecentFiles)] }
    }
    fn close_ctx(&mut self) -> app::Task<Message> { self.action_menu = None; ui::destroy_popup(self.context_popup.take()) }
    fn open_ctx(&mut self, menu: ActionMenu, origin: Point) -> app::Task<Message> {
        let cp = self.close_ctx();
        let Some(parent) = self.popup else { self.action_menu = Some(menu); return cp };
        let (w, h, id) = (232u32, (8 + if menu.title.is_empty() { 0 } else { 28 } + menu.items.len() as u32 * 29).clamp(36, 480), window::Id::unique());
        self.action_menu = Some(menu); self.context_popup = Some(id);
        let (ax, ay, ca) = (origin.x.round().max(0.0) as i32, origin.y.round().max(0.0) as i32, (ConstraintAdjustment::FlipX | ConstraintAdjustment::FlipY | ConstraintAdjustment::SlideX | ConstraintAdjustment::SlideY).bits());
        let open = surface::surface_task(surface::action::app_popup(
            |_| surface::action::LiveSettings { corners: Some(CornerRadius { top_left: 6, top_right: 6, bottom_right: 6, bottom_left: 6 }), ..Default::default() },
            move |app: &mut Self| {
                app.context_popup = Some(id);
                SctkPopupSettings {
                    parent, id, parent_size: None, grab: true, close_with_children: false, input_zone: None,
                    positioner: SctkPositioner {
                        size: Some((w, h)), size_limits: Limits::NONE.min_width(w as f32).max_width(w as f32).min_height(h as f32).max_height(h as f32),
                        anchor_rect: Rectangle { x: ax, y: ay, width: 1, height: 1 }, anchor: Anchor::None, gravity: Gravity::BottomRight, constraint_adjustment: ca, offset: (0, 0), reactive: true,
                    },
                }
            },
            Some(Box::new(|app: &Self| Element::from(view_context_menu_popup(app)).map(cosmic::Action::App))),
        ));
        Task::batch([cp, open])
    }
    fn bg_refresh(&mut self, mark_new: bool) -> app::Task<Message> {
        if self.refresh_in_flight { return Task::none(); }
        self.refresh_in_flight = true;
        let (loc, mut kn, pcfg, srec) = (Arc::clone(&self.locales), self.known_app_ids.clone(), self.config.places, self.config.show_recent_files);
        Task::perform(async move {
            tokio::task::spawn_blocking(move || {
                let catalog = Catalog::scan(&loc, &mut kn, mark_new);
                let categories = catalog.categories(srec);
                Box::new(BackgroundRefreshSnapshot { catalog, known_app_ids: kn, categories, places: load_places(&pcfg), recent_files: if srec { load_recent_files() } else { Vec::new() }, taskbar_pins: load_pinned_tasks(), tasks_config: load_tasks_config(), panel_height: panel_height_px(), follow_cosmic_accent: load_follow_cosmic_accent() })
            }).await.ok()
        }, |s| cosmic::Action::App(s.map_or(Message::Noop, Message::BackgroundRefreshDone)))
    }
    fn resize_live(&self, id: window::Id) -> app::Task<Message> {
        let g = self.config.geometry();
        Task::batch([wayland_popup::set_size(id, g.width, g.total_h), wayland_blur::blur(id, Some(vec![Rectangle::new(Point::new(0.0, g.overhang_px as f32), Size::new(g.width as f32, g.main_glass_h as f32))])).discard()])
    }
    fn open_popup(&mut self, grab: bool) -> app::Task<Message> {
        let g = self.config.geometry(); self.surface_width = g.width; self.surface_total_h = g.total_h;
        let (sid, foc, id) = (self.search_input_id.clone(), !self.customizer_open, window::Id::unique());
        self.popup = Some(id);
        let br = Rectangle::new(Point::new(0.0, g.overhang_px as f32), Size::new(g.width as f32, g.main_glass_h as f32));
        let open = surface::surface_task(surface::action::app_popup(
            |_| surface::action::LiveSettings { blur: Some(false), corners: Some(CornerRadius { top_left: 8, top_right: 8, bottom_right: 0, bottom_left: 0 }), padding: None },
            move |app: &mut Self| {
                app.popup = Some(id);
                let (pm, pl) = (PanelMetrics::for_height(app.panel_height), if matches!(app.core.applet.anchor, PanelAnchor::Top) { (Anchor::BottomLeft, Gravity::BottomRight) } else { (Anchor::TopLeft, Gravity::TopRight) });
                let s = app.core.applet.get_popup_settings(app.core.main_window_id().unwrap(), id, Some((g.width, g.total_h)), None, None);
                ui::configure_taskbar_popup(s, Limits::NONE.min_width(MIN_POPUP_WIDTH_PX as f32).max_width(MAX_POPUP_WIDTH_PX as f32).min_height(MIN_POPUP_HEIGHT_PX as f32).max_height((MAX_POPUP_HEIGHT_PX + AVATAR_OVERHANG_PX) as f32), grab, Rectangle { x: 0, y: 0, width: pm.start_slot_w.round() as i32, height: pm.bar_h.round() as i32 }, 0, pl)
            },
            Some(Box::new(|app: &Self| Element::from(view_start_menu(app)).map(cosmic::Action::App))),
        )).chain(wayland_blur::blur(id, Some(vec![br])).discard());
        if foc { open.chain(widget::text_input::focus(sid)) } else { open }
    }
    fn reset_state(&mut self) {
        if self.drag_mode.take().is_some() { let _ = save_config(&self.config); }
        self.divider_hovered = false; self.corner_grip_hovered = false; self.power_overflow_open = false; self.power_overflow_selected = 0;
        self.customizer_open = false; self.search_query.clear(); self.search_results.clear(); self.search_icons.clear(); self.search_category_icons.clear();
        self.search_pending = false; self.search_seq = self.search_seq.wrapping_add(1); self.search_focused_once = false; self.last_resize_sent = None;
        self.pending_context_result = None; self.action_menu = None; self.active_category = CategoryId::All;
        self.nav.reset_for_open(); self.hover_aim.reset(); self.send_launcher(LauncherRequest::Interrupt);
    }
    fn close_popup(&mut self) -> app::Task<Message> {
        self.orb.on_popup_close_reset();
        let (cc, rs, dp) = (self.close_ctx(), self.reset_scrolls(), ui::destroy_popup(self.popup.take()));
        self.reset_state(); self.sync_bleed_render();
        Task::batch([cc, rs, dp])
    }
    fn open_fresh(&mut self, grab: bool) -> app::Task<Message> {
        self.orb.on_popup_open(); let cc = self.close_ctx(); self.sync_bleed_cfg(); self.reset_state();
        let (rs, op) = (self.reset_scrolls(), self.open_popup(grab)); self.sync_bleed_render();
        if self.last_refresh_at.is_none_or(|t| t.elapsed() >= Duration::from_secs(10)) {
            let (bg, av) = (self.bg_refresh(true), self.refresh_avatar()); Task::batch([cc, rs, op, bg, av])
        } else { Task::batch([cc, rs, op]) }
    }
    fn exec_menu(&mut self, i: usize) -> app::Task<Message> {
        let (menu, cc) = (self.action_menu.take(), ui::destroy_popup(self.context_popup.take()));
        let Some(menu) = menu else { return cc };
        let Some(item) = menu.items.into_iter().nth(i) else { return self.focus_search() };
        match item.action {
            ActionMenuAction::LaunchCatalog { id, gpu, action } => if let Some(a) = self.catalog.find_by_id(&id).cloned() { return Task::batch([cc, self.launch_entry(a.entry, gpu, action)]); }
            ActionMenuAction::LauncherContext { result_id, context_id } => self.send_launcher(LauncherRequest::ActivateContext(result_id, context_id)),
            ActionMenuAction::ToggleFavorite(id) => { self.config.toggle_favorite(&id); let _ = save_config(&self.config); self.nav.clamp(self.nav_counts()); }
            ActionMenuAction::MoveFavorite(fi, d) => if self.config.move_favorite(fi, d) { let _ = save_config(&self.config); }
            ActionMenuAction::ToggleTaskbarPin(id) => if let Ok((u, _)) = toggle_pinned_task(&id) { self.taskbar_pins = u; }
            ActionMenuAction::OpenPlace(p) => { xdg_open(p.to_string_lossy().into_owned()); return Task::batch([cc, self.close_popup()]); }
            ActionMenuAction::OpenRecentFile(u) => { xdg_open(u); return self.close_popup(); }
            ActionMenuAction::OpenRecentFileFolder(u) => { show_in_file_manager(u); return self.close_popup(); }
            ActionMenuAction::ClearRecentFiles => if clear_recent_files().is_ok() { self.recent_files.clear(); self.nav.clamp(self.nav_counts()); }
        }
        Task::batch([cc, self.focus_search()])
    }
    fn apply_setting(&mut self, c: SettingChange) -> app::Task<Message> {
        let mut rsz = false;
        match c {
            SettingChange::SmallIcons(s) => { self.panel_height = if s { SMALL_PANEL_HEIGHT } else { STANDARD_PANEL_HEIGHT }; let _ = set_small_icons_mode(s); return Task::none(); }
            SettingChange::CombineMode(m) => { self.tasks_config.combine_mode = m; let _ = save_tasks_config(&self.tasks_config); return Task::none(); }
            SettingChange::SizePreset(p) => { let (w, h) = p.dimensions(); if (self.config.popup_width, self.config.popup_height) == (w, h) { return Task::none(); } self.config.popup_width = w; self.config.popup_height = h; self.config.sidebar_width = self.config.clamped_sidebar_width(); rsz = true; }
            SettingChange::SearchPosition(sp) => { if self.config.search_position == sp { return Task::none(); } self.config.search_position = sp; }
            SettingChange::CategoryHover => { self.config.category_hover = !self.config.category_hover; self.hover_aim.reset(); }
            SettingChange::ShowDescriptions => self.config.show_descriptions = !self.config.show_descriptions,
            SettingChange::CompactRightList => self.config.compact_right_list = !self.config.compact_right_list,
            SettingChange::AvatarOverhang => { self.config.avatar_overhang = !self.config.avatar_overhang; rsz = true; }
            SettingChange::ShowRecentFiles => {
                self.config.show_recent_files = !self.config.show_recent_files;
                self.categories = self.catalog.categories(self.config.show_recent_files);
                self.recent_files = if self.config.show_recent_files { load_recent_files() } else { Vec::new() };
                if !self.config.show_recent_files && self.active_category == CategoryId::RecentFiles { self.active_category = CategoryId::All; }
                self.nav.clamp(self.nav_counts());
            }
            SettingChange::Place(t) => { self.config.places.toggle(t); self.places = load_places(&self.config.places); self.nav.clamp(self.nav_counts()); }
            SettingChange::ResetDefaults => {
                let (prev, rec) = ((self.config.popup_width, self.config.popup_height, self.config.avatar_overhang), std::mem::take(&mut self.config.recent_ids));
                self.config = StartConfig { recent_ids: rec, ..StartConfig::default() };
                self.places = load_places(&self.config.places); self.categories = self.catalog.categories(self.config.show_recent_files);
                self.recent_files = if self.config.show_recent_files { load_recent_files() } else { Vec::new() };
                self.power_overflow_open = false; self.nav.clamp(self.nav_counts());
                rsz = (self.config.popup_width, self.config.popup_height, self.config.avatar_overhang) != prev;
            }
        }
        let _ = save_config(&self.config);
        if rsz && let Some(id) = self.popup { return self.resize_live(id); }
        Task::none()
    }
    fn trigger_rail(&mut self, a: PowerRailAction) -> app::Task<Message> {
        self.power_overflow_open = false;
        self.update(crate::view::power_action_message(a))
    }
}

impl Application for AeroStart {
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = "com.aerospace.AeroStart";
    fn core(&self) -> &app::Core { &self.core }
    fn core_mut(&mut self) -> &mut app::Core { &mut self.core }

    fn init(core: app::Core, _: ()) -> (Self, app::Task<Message>) {
        let (loc, cfg, mut known, sys) = (fde::get_languages_from_env(), load_config(), HashSet::new(), cosmic::theme::system_preference());
        let (g, cat) = (cfg.geometry(), Catalog::scan(&loc, &mut known, false));
        let (cats, places, rec) = (cat.categories(cfg.show_recent_files), load_places(&cfg.places), if cfg.show_recent_files { load_recent_files() } else { Vec::new() });
        let mut app = Self {
            core, locales: Arc::from(loc), known_app_ids: known, user_name: std::env::var("USER").unwrap_or_else(|_| "User".into()),
            catalog: cat, categories: cats, active_category: CategoryId::All, places, recent_files: rec, config: cfg,
            taskbar_pins: load_pinned_tasks(), orb: OrbState::load(), orb_bleed_tx: None, avatar: AvatarState::load(), corner_glow: load_corner_glow_sprites(),
            popup: None, context_popup: None, surface_width: g.width, surface_total_h: g.total_h, last_cursor_pos: Point::ORIGIN, drag_mode: None,
            divider_hovered: false, corner_grip_hovered: false, power_overflow_open: false, power_overflow_selected: 0,
            search_query: String::new(), search_input_id: widget::Id::new("aero-start-search"),
            scroll_ids: [widget::Id::new("aero-start-sidebar-scroll"), widget::Id::new("aero-start-categories-scroll"), widget::Id::new("aero-start-results-scroll")],
            scroll_y: [0.0; 3], viewport_h: [0.0; 3], nav: NavState::default(), hover_aim: HoverAim::default(),
            launcher_tx: None, launcher_unavailable: false, search_pending: false, search_seq: 0, search_focused_once: false,
            last_resize_sent: None, last_refresh_at: Some(Instant::now()), refresh_in_flight: false, search_results: Vec::new(),
            search_icons: Vec::new(), search_category_icons: Vec::new(), pending_context_result: None, action_menu: None,
            launch_env: LaunchEnv::default(), customizer_open: false, panel_height: panel_height_px(), tasks_config: load_tasks_config(),
            is_dark: sys.cosmic().is_dark, system_accent_rgb: system_accent_rgb(sys.cosmic()), follow_cosmic_accent: load_follow_cosmic_accent(),
            last_settings_nonce: cosmic_config::Config::new(AERO_START_CONFIG_ID, 1).ok().and_then(|c| c.get::<u64>("open_settings_nonce").ok()).unwrap_or(0),
        };
        app.sync_bleed_cfg();
        let (av, ev) = (app.refresh_avatar(), Task::perform(init_launch_env(), |e| cosmic::Action::App(Message::LaunchEnvReady(e))));
        (app, Task::batch([cosmic::command::set_theme(sys), av, ev]))
    }

    fn system_theme_update(&mut self, _: &[&'static str], t: &cosmic::cosmic_theme::Theme) -> app::Task<Message> {
        self.is_dark = t.is_dark; self.system_accent_rgb = system_accent_rgb(t); self.follow_cosmic_accent = load_follow_cosmic_accent();
        cosmic::command::set_theme(cosmic::theme::system_preference())
    }
    fn system_theme_mode_update(&mut self, _: &[&'static str], _: &cosmic::cosmic_theme::ThemeMode) -> app::Task<Message> {
        let sys = cosmic::theme::system_preference();
        self.is_dark = sys.cosmic().is_dark; self.system_accent_rgb = system_accent_rgb(sys.cosmic()); self.follow_cosmic_accent = load_follow_cosmic_accent();
        cosmic::command::set_theme(sys)
    }
    fn on_close_requested(&self, id: window::Id) -> Option<Message> { Some(Message::PopupClosed(id)) }
    fn style(&self) -> Option<cosmic::iced::theme::Style> { Some(cosmic::applet::style()) }
    fn on_escape(&mut self) -> app::Task<Message> {
        if self.action_menu.is_some() || self.context_popup.is_some() { return Task::batch([self.close_ctx(), self.focus_search()]); }
        if std::mem::take(&mut self.power_overflow_open) || std::mem::take(&mut self.customizer_open) { return self.focus_search(); }
        if !self.search_query.is_empty() { return self.update(Message::ClearSearch); }
        if self.popup.is_some() { self.close_popup() } else { Task::none() }
    }

    fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            panel_size_subscription().map(Message::PanelHeightChanged),
            StartSettingsTriggerWatch::subscription(AERO_START_CONFIG_ID).filter_map(|n| (n > 0).then_some(Message::RemoteOpenSettings(n))),
            toggle_ipc_subscription(), crate::launcher::subscription().map(Message::LauncherEvent), crate::orb_bleed::subscription().map(Message::OrbBleedEvent),
            cosmic::iced::event::listen_with(|ev, _, id| match ev {
                Event::Mouse(mouse::Event::CursorEntered) => Some(Message::WindowEvent(id, true)),
                Event::Mouse(mouse::Event::CursorLeft) => Some(Message::WindowEvent(id, false)),
                Event::Window(window::Event::Opened { .. } | window::Event::Focused) => Some(Message::PopupFocused(id)),
                _ => None,
            }),
        ];
        if self.orb.is_animating(self.popup.is_some()) { subs.push(cosmic::iced::time::every(Duration::from_millis(16)).map(|_| Message::OrbHoverTick)); }
        if self.popup.is_some() {
            subs.push(cosmic::iced::event::listen_raw(|ev, _, id| match ev {
                Event::Mouse(mouse::Event::CursorMoved { position }) => Some(Message::CursorMoved(id, position)),
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => Some(Message::EndResizeDrag),
                Event::Window(window::Event::Resized(s)) => Some(Message::PopupResized(id, s)),
                _ => None,
            }));
        }
        if self.popup.is_some() && !self.customizer_open {
            subs.push(cosmic::iced::event::listen_raw(|ev, st, _| {
                let Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers: m, text, .. }) = ev else { return None };
                let (c, a, l, s, ign) = (m.control(), m.alt(), m.logo(), m.shift(), st == EventStatus::Ignored);
                let any = c || a || l || s;
                match key {
                    Key::Character(ch) if c && !a && !l => match ch.as_str() {
                        "a" | "A" => Some(Message::SelectAllSearch), "p" | "k" => Some(Message::KeyNav(KeyNavDir::Up)), "n" | "j" => Some(Message::KeyNav(KeyNavDir::Down)),
                        d if d.len() == 1 && matches!(d.as_bytes()[0], b'1'..=b'9') => Some(Message::QuickLaunch((d.as_bytes()[0] - b'1') as usize)), _ => None,
                    },
                    Key::Named(Named::ArrowUp) if !any => Some(Message::KeyNav(KeyNavDir::Up)),
                    Key::Named(Named::ArrowDown) if !any => Some(Message::KeyNav(KeyNavDir::Down)),
                    Key::Named(Named::ArrowLeft) if !any && ign => Some(Message::KeyNav(KeyNavDir::Left)),
                    Key::Named(Named::ArrowRight) if !any && ign => Some(Message::KeyNav(KeyNavDir::Right)),
                    Key::Named(Named::PageUp) if !any => Some(Message::KeyNav(KeyNavDir::PageUp)),
                    Key::Named(Named::PageDown) if !any => Some(Message::KeyNav(KeyNavDir::PageDown)),
                    Key::Named(Named::Home) if !any && ign => Some(Message::KeyNav(KeyNavDir::Home)),
                    Key::Named(Named::End) if !any && ign => Some(Message::KeyNav(KeyNavDir::End)),
                    Key::Named(Named::Tab) if s && !c && !a && !l => Some(Message::KeyNav(KeyNavDir::TabPrev)),
                    Key::Named(Named::Tab) if !any => Some(Message::KeyNav(KeyNavDir::TabNext)),
                    Key::Named(Named::Enter) if c && !a && !l => Some(Message::KeyActivate(ActivateMod::ContextMenu)),
                    Key::Named(Named::Enter) if s && !c && !a && !l => Some(Message::KeyActivate(ActivateMod::NonDefaultGpu)),
                    Key::Named(Named::Enter) if !any => Some(Message::KeyActivate(ActivateMod::Normal)),
                    Key::Named(Named::ContextMenu) if !any => Some(Message::KeyActivate(ActivateMod::ContextMenu)),
                    _ if ign && !c && !a && !l => { let p: String = text.as_deref().unwrap_or("").chars().filter(|ch| !ch.is_control()).collect(); (!p.is_empty()).then_some(Message::KeyCharFallback(p)) }
                    _ => None,
                }
            }));
        }
        Subscription::batch(subs)
    }

    fn update(&mut self, msg: Message) -> app::Task<Message> {
        match msg {
            Message::Noop => {}
            Message::OrbHover(e) => { self.orb.on_hover(e, self.popup.is_some()); self.sync_bleed_render(); }
            Message::OrbHoverTick => { self.orb.on_tick(self.popup.is_some()); self.sync_bleed_render(); }
            Message::OrbBleedEvent(ev) => match ev {
                OrbBleedEvent::Ready(tx) => { self.orb_bleed_tx = Some(tx); self.sync_bleed_cfg(); }
                OrbBleedEvent::Hover(e) => { self.orb.on_bleed_hover(e, self.popup.is_some()); self.sync_bleed_render(); }
                OrbBleedEvent::LeftClick => return self.update(Message::ToggleMenu),
                OrbBleedEvent::RightClick => return self.update(Message::OpenSettingsMenu),
            },
            Message::WindowEvent(id, e) => { self.orb.on_window_hover(self.core.main_window_id() == Some(id), self.popup.is_some(), e); self.sync_bleed_render(); }
            Message::PopupFocused(id) if self.popup == Some(id) && !self.search_focused_once && !self.customizer_open && self.action_menu.is_none() && !self.power_overflow_open => {
                self.search_focused_once = true; return widget::text_input::focus(self.search_input_id.clone());
            }
            Message::PopupFocused(_) => {}
            Message::PopupResized(id, s) if self.popup == Some(id) => { self.surface_width = s.width.round().max(1.0) as u32; self.surface_total_h = s.height.round().max(1.0) as u32; }
            Message::PopupResized(..) => {}
            Message::PopupClosed(id) => if self.context_popup == Some(id) { self.context_popup = None; self.action_menu = None; }
                else if self.popup == Some(id) { let cc = self.close_ctx(); self.popup = None; self.orb.on_popup_close_reset(); self.reset_state(); self.sync_bleed_render(); return cc; }
            Message::OrbCloseGraceExpired(s) => { self.orb.on_close_grace_expired(s); self.sync_bleed_render(); }
            Message::ToggleMenu => {
                if self.popup.is_some() {
                    let (cl, seq) = (self.close_popup(), self.orb.on_click_close()); self.sync_bleed_render();
                    return Task::batch([cl, Task::perform(async { tokio::time::sleep(Duration::from_millis(ORB_CLOSE_GRACE_MS)).await }, move |_| cosmic::Action::App(Message::OrbCloseGraceExpired(seq)))]);
                }
                return self.open_fresh(true);
            }
            Message::ToggleMenuFromIpc => return if self.popup.is_some() { self.close_popup() } else { self.open_fresh(false) },
            Message::RemoteOpenSettings(n) if n > self.last_settings_nonce => { self.last_settings_nonce = n; return self.update(Message::OpenSettingsMenu); }
            Message::RemoteOpenSettings(_) => {}
            Message::OpenSettingsMenu => return Task::perform(async { tokio::time::sleep(Duration::from_millis(80)).await }, |_| cosmic::Action::App(Message::OpenSettingsMenuNow)),
            Message::OpenSettingsMenuNow => {
                self.orb.on_popup_open(); self.action_menu = None; self.power_overflow_open = false; self.tasks_config = load_tasks_config();
                self.panel_height = panel_height_px(); self.follow_cosmic_accent = load_follow_cosmic_accent(); self.customizer_open = true;
                if self.popup.is_some() { return Task::none(); }
                self.config = load_config(); self.taskbar_pins = load_pinned_tasks(); self.refresh_browse(true);
                let (av, op) = (self.refresh_avatar(), self.open_popup(false)); return Task::batch([av, op]);
            }
            Message::LaunchCosmicSettings => { ui::spawn_settings(None); if self.popup.is_some() { return self.close_popup(); } }
            Message::OpenUserSettings => { ui::spawn_settings(Some("system")); return self.close_popup(); }
            Message::StartPopupResize => {
                let g = self.config.geometry(); let cw = if self.surface_width > 0 { self.surface_width } else { g.width } as f32;
                self.action_menu = None; self.power_overflow_open = false;
                self.drag_mode = Some(DragMode::PopupTopRight { right_inset: (cw - self.last_cursor_pos.x).clamp(0.0, 24.0), top_inset: self.last_cursor_pos.y.clamp(0.0, g.overhang_px as f32 + 24.0) });
            }
            Message::StartSidebarResize => { self.action_menu = None; self.power_overflow_open = false; self.drag_mode = Some(DragMode::SidebarDivider { start_x: self.last_cursor_pos.x, start_sidebar_w: self.config.clamped_sidebar_width() }); }
            Message::EndResizeDrag => {
                let wp = self.is_dragging_popup();
                if self.drag_mode.take().is_some() { self.last_resize_sent = None; let _ = save_config(&self.config); if wp && let Some(id) = self.popup { return self.resize_live(id); } }
            }
            Message::DividerHover(h) => self.divider_hovered = h,
            Message::CornerGripHover(h) => self.corner_grip_hovered = h,
            Message::TogglePowerOverflow => { self.action_menu = None; self.power_overflow_open = self.config.power_rail_layout().has_overflow() && !self.power_overflow_open; self.power_overflow_selected = 0; }
            Message::ClosePowerOverflow => { self.power_overflow_open = false; return self.focus_search(); }
            Message::SearchChanged(q) => {
                let cc = self.close_ctx(); self.power_overflow_open = false; self.pending_context_result = None; self.hover_aim.reset();
                self.search_query = q; self.search_seq = self.search_seq.wrapping_add(1); self.nav.reset_for_search();
                if self.search_query.trim().is_empty() {
                    self.search_results.clear(); self.search_icons.clear(); self.search_category_icons.clear(); self.search_pending = false; self.send_launcher(LauncherRequest::Interrupt);
                } else if !self.launcher_unavailable { self.search_pending = true; self.send_launcher(LauncherRequest::Search { seq: self.search_seq, query: self.search_query.clone() }); }
                let sc = if self.scroll_y[2] > 0.0 { self.scroll_results_top() } else { Task::none() };
                return Task::batch([cc, sc]);
            }
            Message::SelectAllSearch => if self.popup.is_some() && !self.customizer_open && !self.search_query.is_empty() { let id = self.search_input_id.clone(); return Task::batch([widget::text_input::focus(id.clone()), widget::text_input::select_all(id)]); }
            Message::ClearSearch => {
                self.action_menu = None; self.power_overflow_open = false; self.pending_context_result = None; self.hover_aim.reset();
                self.search_query.clear(); self.search_results.clear(); self.search_icons.clear(); self.search_category_icons.clear();
                self.search_pending = false; self.send_launcher(LauncherRequest::Interrupt); self.nav.reset_for_search();
                return Task::batch([self.scroll_results_top(), self.focus_search()]);
            }
            Message::KeyCharFallback(ch) => { self.action_menu = None; self.power_overflow_open = false; let n = format!("{}{ch}", self.search_query); return Task::batch([self.update(Message::SearchChanged(n)), self.focus_search()]); }
            Message::CursorMoved(id, pos) if self.popup == Some(id) => {
                self.last_cursor_pos = pos;
                match self.drag_mode {
                    Some(DragMode::PopupTopRight { right_inset, top_inset }) => {
                        let g = self.config.geometry(); let rh = if self.surface_total_h > 0 { self.surface_total_h } else { g.total_h };
                        let (nw, nh) = compute_top_right_resize(pos, rh, right_inset, top_inset, g.overhang_px, self.config.clamped_sidebar_width());
                        if (nw, nh) != (self.config.popup_width, self.config.popup_height) {
                            self.config.popup_width = nw; self.config.popup_height = nh;
                            let now = Instant::now();
                            if self.last_resize_sent.is_none_or(|t| now.duration_since(t) >= Duration::from_millis(16)) { self.last_resize_sent = Some(now); return self.resize_live(id); }
                        }
                    }
                    Some(DragMode::SidebarDivider { start_x, start_sidebar_w }) => {
                        let nsw = compute_sidebar_resize(start_sidebar_w, start_x, pos.x, self.config.geometry().width);
                        if nsw != self.config.sidebar_width { self.config.sidebar_width = nsw; if !self.config.power_rail_layout().has_overflow() { self.power_overflow_open = false; } self.nav.clamp(self.nav_counts()); }
                    }
                    None if !self.customizer_open && !self.search_active() && self.config.category_hover && self.action_menu.is_none() && !self.power_overflow_open => self.hover_aim.on_cursor_moved(pos, self.config.geometry().categories_rect),
                    None => {}
                }
            }
            Message::CursorMoved(..) => {}
            Message::CategoryHovered(c) if self.drag_mode.is_none() && !self.search_active() && self.config.category_hover && self.action_menu.is_none() && !self.power_overflow_open => match self.hover_aim.on_category_entered(c, self.active_category) {
                HoverDecision::SwitchNow(c) => return self.select_cat(c),
                HoverDecision::Defer { seq, .. } => return Task::perform(async { tokio::time::sleep(Duration::from_millis(DWELL_MS)).await }, move |_| cosmic::Action::App(Message::HoverAimDwell(seq))),
                HoverDecision::Ignore => {}
            },
            Message::CategoryHovered(_) => {}
            Message::HoverAimDwell(seq) if self.popup.is_some() && self.drag_mode.is_none() && !self.search_active() && self.config.category_hover => if let Some(c) = self.hover_aim.on_dwell_expired(seq) { return self.select_cat(c); }
            Message::HoverAimDwell(_) => {}
            Message::CategorySelected(c) if !self.search_active() => { self.hover_aim.reset(); return self.select_cat(c); }
            Message::CategorySelected(_) => {}
            Message::ScrollChanged(p, y, vp) => { self.scroll_y[p as usize] = y; self.viewport_h[p as usize] = vp; }
            Message::KeyNav(dir) => {
                if let Some(m) = &mut self.action_menu {
                    let l = m.items.len();
                    match dir {
                        KeyNavDir::Up if l > 0 => { m.selected = (m.selected + l - 1) % l; return Task::none(); }
                        KeyNavDir::Down if l > 0 => { m.selected = (m.selected + 1) % l; return Task::none(); }
                        KeyNavDir::PageUp => { m.selected = 0; return Task::none(); }
                        KeyNavDir::PageDown if l > 0 => { m.selected = l - 1; return Task::none(); }
                        KeyNavDir::Left | KeyNavDir::Right | KeyNavDir::TabNext | KeyNavDir::TabPrev => self.action_menu = None,
                        _ => return Task::none(),
                    }
                }
                if self.power_overflow_open {
                    let l = self.config.power_rail_layout().overflow.len();
                    match dir {
                        KeyNavDir::Up if l > 0 => { self.power_overflow_selected = (self.power_overflow_selected + l - 1) % l; return Task::none(); }
                        KeyNavDir::Down if l > 0 => { self.power_overflow_selected = (self.power_overflow_selected + 1) % l; return Task::none(); }
                        KeyNavDir::Left | KeyNavDir::Right | KeyNavDir::TabNext | KeyNavDir::TabPrev => self.power_overflow_open = false,
                        _ => return Task::none(),
                    }
                }
                let (sa, c) = (self.search_active(), self.nav_counts());
                match dir {
                    KeyNavDir::TabNext if sa => { if !self.launcher_unavailable && let Some(it) = self.search_results.get(self.nav.result_idx) { self.send_launcher(LauncherRequest::Complete(it.id)); } return Task::none(); }
                    KeyNavDir::TabPrev | KeyNavDir::Left | KeyNavDir::Right | KeyNavDir::Home | KeyNavDir::End if sa => return Task::none(),
                    KeyNavDir::Up => self.nav.move_vertical(-1, true, c), KeyNavDir::Down => self.nav.move_vertical(1, true, c),
                    KeyNavDir::PageUp => self.nav.move_vertical(-PAGE_STEP, false, c), KeyNavDir::PageDown => self.nav.move_vertical(PAGE_STEP, false, c),
                    KeyNavDir::Home => self.nav.move_home(c), KeyNavDir::End => self.nav.move_end(c),
                    KeyNavDir::Right | KeyNavDir::TabNext => { self.nav.move_horizontal(1, c, sa); }
                    KeyNavDir::Left | KeyNavDir::TabPrev => { self.nav.move_horizontal(-1, c, sa); }
                }
                let mut tasks = Vec::new();
                if !sa && self.nav.column == FocusColumn::Categories && let Some(id) = self.categories.get(self.nav.category_idx).map(|e| e.id) && id != self.active_category {
                    self.active_category = id; self.nav.result_idx = 0; tasks.push(self.scroll_results_top());
                }
                tasks.push(self.scroll_active()); return Task::batch(tasks);
            }
            Message::QuickLaunch(i) if self.search_active() => return self.update(Message::ActivateSearchResult(i)),
            Message::QuickLaunch(_) => {}
            Message::KeyActivate(mode) => {
                if let Some(sel) = self.action_menu.as_ref().map(|m| m.selected) { return self.exec_menu(sel); }
                if self.power_overflow_open { let ov = self.config.power_rail_layout().overflow; return if let Some(&a) = ov.get(self.power_overflow_selected) { self.trigger_rail(a) } else { self.power_overflow_open = false; Task::none() }; }
                let gpu = if mode == ActivateMod::NonDefaultGpu { GpuPreference::NonDefault } else { GpuPreference::Default };
                if self.search_active() {
                    let i = self.nav.result_idx;
                    if !self.launcher_unavailable {
                        let Some(it) = self.search_results.get(i).cloned() else { return Task::none() };
                        if mode == ActivateMod::ContextMenu { return self.update(Message::RequestSearchContext(i)); }
                        if mode == ActivateMod::NonDefaultGpu && it.window.is_none() && let Some(a) = self.catalog.find_by_name(&it.name).cloned() { return self.launch_entry(a.entry, GpuPreference::NonDefault, None); }
                        self.send_launcher(LauncherRequest::Activate(it.id));
                    } else if let Some(it) = self.visible_local_search_apps().get(i).copied().cloned() {
                        if mode == ActivateMod::ContextMenu { return self.open_ctx(self.app_menu(&it, None), self.last_cursor_pos); }
                        return self.launch_entry(it.entry, gpu, None);
                    }
                    return Task::none();
                }
                match self.nav.column {
                    FocusColumn::Sidebar => {
                        let plen = self.places.len();
                        if self.nav.sidebar_idx < plen { if let Some(p) = self.places.get(self.nav.sidebar_idx).cloned() { xdg_open(p.path.to_string_lossy().into_owned()); return self.close_popup(); } }
                        else if let Some((fi, a)) = self.resolved_favorites().get(self.nav.sidebar_idx - plen).map(|(i, a)| (*i, (*a).clone())) {
                            return if mode == ActivateMod::ContextMenu { self.open_ctx(self.app_menu(&a, Some(fi)), self.last_cursor_pos) } else { self.launch_entry(a.entry, gpu, None) };
                        }
                    }
                    FocusColumn::Categories => if let Some(id) = self.categories.get(self.nav.category_idx).map(|e| e.id) { let sc = self.select_cat(id); if self.nav_counts().results > 0 { self.nav.column = FocusColumn::Results; } return sc; }
                    FocusColumn::Results => if self.active_category == CategoryId::RecentFiles {
                        if self.nav.result_idx == self.recent_files.len() && !self.recent_files.is_empty() { return self.update(Message::ClearRecentFiles); }
                        if let Some(f) = self.recent_files.get(self.nav.result_idx).cloned() {
                            if mode == ActivateMod::ContextMenu { self.action_menu = Some(Self::recent_menu(f.name, f.uri)); return Task::none(); }
                            xdg_open(f.uri); return self.close_popup();
                        }
                    } else if let Some(it) = self.visible_browse_apps().get(self.nav.result_idx).copied().cloned() {
                        return if mode == ActivateMod::ContextMenu { self.open_ctx(self.app_menu(&it, None), self.last_cursor_pos) } else { self.launch_entry(it.entry, gpu, None) };
                    }
                    FocusColumn::PowerRail => {
                        let (l, i) = (self.config.power_rail_layout(), self.nav.power_idx);
                        if let Some(&a) = l.inline_secondary.get(i) { return self.trigger_rail(a); }
                        if i == l.inline_secondary.len() { return self.trigger_rail(PowerRailAction::PowerOff); }
                        if l.has_overflow() { return self.update(Message::TogglePowerOverflow); }
                    }
                }
            }
            Message::LaunchCatalogApp { id, gpu, action } => if let Some(it) = self.catalog.find_by_id(&id).cloned() { return self.launch_entry(it.entry, gpu, action); }
            Message::OpenPlace(p) => { xdg_open(p.to_string_lossy().into_owned()); return self.close_popup(); }
            Message::OpenRecentFile(u) => { xdg_open(u); return self.close_popup(); }
            Message::ClearRecentFiles => { if clear_recent_files().is_ok() { self.recent_files.clear(); self.nav.clamp(self.nav_counts()); } return self.focus_search(); }
            Message::ActivateSearchResult(i) => if !self.launcher_unavailable { if let Some(it) = self.search_results.get(i) { self.send_launcher(LauncherRequest::Activate(it.id)); } } else if let Some(it) = self.visible_local_search_apps().get(i).copied().cloned() { return self.launch_entry(it.entry, GpuPreference::Default, None); }
            Message::OpenAppContext(id) => if let Some(a) = self.catalog.find_by_id(&id).cloned() { return self.open_ctx(self.app_menu(&a, None), self.last_cursor_pos); }
            Message::OpenFavoriteContext(fi, id) => if let Some(a) = self.catalog.find_by_id(&id).cloned() { return self.open_ctx(self.app_menu(&a, Some(fi)), self.last_cursor_pos); }
            Message::OpenPlaceContext(p) => { let t = p.file_name().and_then(|n| n.to_str()).unwrap_or("Folder").into(); return self.open_ctx(ActionMenu { title: t, items: vec![ActionMenuItem::new("Open", ActionMenuAction::OpenPlace(p))], selected: 0 }, self.last_cursor_pos); }
            Message::OpenRecentFileContext(u) => { let t = self.recent_files.iter().find(|f| f.uri == u).map_or_else(|| "Recent File".into(), |f| f.name.clone()); return self.open_ctx(Self::recent_menu(t, u), self.last_cursor_pos); }
            Message::RequestSearchContext(i) => if let Some(it) = self.search_results.get(i).cloned() {
                if it.window.is_none() && let Some(a) = self.catalog.find_by_name(&it.name).cloned() { return self.open_ctx(self.app_menu(&a, None), self.last_cursor_pos); }
                self.pending_context_result = Some(it.clone()); self.send_launcher(LauncherRequest::Context(it.id));
            }
            Message::ExecuteActionMenuItem(i) => return self.exec_menu(i),
            Message::CloseActionMenu => return Task::batch([self.close_ctx(), self.focus_search()]),
            Message::Power(a) => { trigger_power_action(a); return self.close_popup(); }
            Message::ToggleCustomizer => {
                self.action_menu = None; self.power_overflow_open = false; self.customizer_open = !self.customizer_open;
                if self.customizer_open { self.tasks_config = load_tasks_config(); self.panel_height = panel_height_px(); } else { return self.focus_search(); }
            }
            Message::Setting(sc) => return self.apply_setting(sc),
            Message::PanelHeightChanged(h) => { self.panel_height = h; self.sync_bleed_cfg(); }
            Message::AvatarLoaded(l) => self.avatar.apply_loaded(l),
            Message::BackgroundRefreshDone(s) => {
                self.refresh_in_flight = false; self.last_refresh_at = Some(Instant::now());
                self.catalog = s.catalog; self.known_app_ids = s.known_app_ids; self.categories = s.categories;
                if !self.categories.iter().any(|c| c.id == self.active_category) { self.active_category = CategoryId::All; }
                self.places = s.places; self.recent_files = s.recent_files; self.taskbar_pins = s.taskbar_pins;
                self.tasks_config = s.tasks_config; self.follow_cosmic_accent = s.follow_cosmic_accent;
                let ch = self.panel_height != s.panel_height; self.panel_height = s.panel_height;
                if ch { self.sync_bleed_cfg(); } self.nav.clamp(self.nav_counts());
            }
            Message::LaunchEnvReady(e) => self.launch_env = e,
            Message::LaunchWithToken { req, token } => spawn_desktop_entry(self.launch_env.session_bus.clone(), self.launch_env.gpus.clone(), req, token, Arc::clone(&self.locales)),
            Message::LauncherEvent(ev) => match ev {
                LauncherEvent::Started(tx) => { let _ = tx.send(LauncherRequest::Warmup); self.launcher_tx = Some(tx); self.launcher_unavailable = false; }
                LauncherEvent::SearchResults { seq, results, icons, category_icons } if self.popup.is_some() && self.search_active() && seq == self.search_seq => {
                    self.search_results = results; self.search_icons = icons; self.search_category_icons = category_icons;
                    self.search_pending = false; self.nav.reset_for_search(); if self.scroll_y[2] > 0.0 { return self.scroll_results_top(); }
                }
                LauncherEvent::SearchResults { .. } => {}
                LauncherEvent::Unavailable => { self.launcher_unavailable = true; self.search_pending = false; }
                LauncherEvent::ServiceIsClosed => { self.send_launcher(LauncherRequest::ServiceIsClosed); self.search_pending = false; }
                LauncherEvent::Response(r) => match r {
                    Response::Close => return self.close_popup(),
                    Response::Fill(t) if self.popup.is_some() && self.search_active() => { self.search_query = t.clone(); self.search_seq = self.search_seq.wrapping_add(1); self.search_pending = true; self.send_launcher(LauncherRequest::Search { seq: self.search_seq, query: t }); return self.focus_search(); }
                    Response::DesktopEntry { path, gpu_preference, action_name } => return match cosmic::desktop::load_desktop_file(&self.locales, path.clone()).or_else(|| self.catalog.find_by_path(&path).map(|a| a.entry.clone())) { Some(e) => self.launch_entry(e, gpu_preference, action_name), None => self.close_popup() },
                    Response::Context { id, options } if self.popup.is_some() && self.search_active() => if let Some(res) = self.pending_context_result.take().filter(|r| r.id == id) {
                        let mut items: Vec<_> = options.into_iter().map(|o| ActionMenuItem::new(o.name, ActionMenuAction::LauncherContext { result_id: id, context_id: o.id })).collect();
                        let title = if res.window.is_some() { res.description } else { res.name.clone() };
                        if res.window.is_none() && let Some(a) = self.catalog.find_by_name(&res.name) { self.add_pin_items(&mut items, &a.id); }
                        if !items.is_empty() { return self.open_ctx(ActionMenu { title, items, selected: 0 }, self.last_cursor_pos); }
                    }
                    Response::Context { .. } => self.pending_context_result = None,
                    _ => {}
                },
            },
            Message::Surface(a) => return surface::surface_task(a),
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let orb = mouse_area(self.orb.view(self.popup.is_some(), &PanelMetrics::for_height(self.panel_height)))
            .on_enter(Message::OrbHover(true)).on_exit(Message::OrbHover(false)).on_press(Message::ToggleMenu);
        let ctx = win7_context_menu(orb, vec![context_menu_item("Taskbar & Start Menu Settings", Message::OpenSettingsMenu), context_menu_item("COSMIC Settings", Message::LaunchCosmicSettings)], self.core.main_window_id(), 230, Message::Surface);
        self.core.applet.autosize_window(ctx).into()
    }
    fn view_window(&self, id: window::Id) -> Element<'_, Message> { if self.context_popup == Some(id) { view_context_menu_popup(self) } else { view_start_menu(self) } }
}
