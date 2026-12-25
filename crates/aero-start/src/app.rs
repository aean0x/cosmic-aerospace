// SPDX-License-Identifier: GPL-3.0-only
use std::any::TypeId;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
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
use cosmic::widget::icon::IconFallback;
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
use crate::theme::{COGWHEEL_SVG, CornerGlowSprites, SEARCH_GLASS_DARK_SVG, SEARCH_GLASS_LIGHT_SVG, load_corner_glow_sprites};
use crate::view::{view_context_menu_popup, view_start_menu};

define_config_watch!(StartSettingsTriggerWatch, "open_settings_nonce", u64, |c| c.get::<u64>("open_settings_nonce").unwrap_or(0));

#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum ActivateMod { Normal, NonDefaultGpu, ContextMenu }
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum KeyNavDir { Up, Down, Left, Right, PageUp, PageDown, Home, End, TabNext, TabPrev }
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum ScrollPane { Sidebar = 0, Categories = 1, Results = 2 }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutKindTab { Place, Path, Command, DesktopEntry }
impl ShortcutKindTab {
    pub const ALL: [Self; 4] = [Self::Place, Self::Path, Self::Command, Self::DesktopEntry];
    pub const fn label(self) -> &'static str {
        match self { Self::Place => "Place", Self::Path => "Path", Self::Command => "Command", Self::DesktopEntry => "App" }
    }
}

#[derive(Debug, Clone)]
pub struct ShortcutEditorState {
    pub editing_idx: Option<usize>,
    pub kind: ShortcutKindTab,
    pub place: BuiltinPlace,
    pub label: String,
    pub target: String,
    pub icon: String,
    pub error: Option<&'static str>,
}
impl ShortcutEditorState {
    pub fn new_add() -> Self {
        Self { editing_idx: None, kind: ShortcutKindTab::Path, place: BuiltinPlace::Home, label: String::new(), target: String::new(), icon: String::new(), error: None }
    }
    pub fn from_existing(idx: usize, s: &SidebarShortcut) -> Self {
        let (kind, place, target) = match &s.kind {
            ShortcutKind::Place(bp) => (ShortcutKindTab::Place, *bp, String::new()),
            ShortcutKind::Path(p) => (ShortcutKindTab::Path, BuiltinPlace::Home, p.clone()),
            ShortcutKind::Command(c) => (ShortcutKindTab::Command, BuiltinPlace::Home, c.clone()),
            ShortcutKind::DesktopEntry(d) => (ShortcutKindTab::DesktopEntry, BuiltinPlace::Home, d.clone()),
        };
        Self { editing_idx: Some(idx), kind, place, label: s.label.clone(), target, icon: s.icon.clone().unwrap_or_default(), error: None }
    }
}

#[derive(Debug, Clone)]
pub enum ShortcutAction {
    OpenAdd, OpenEdit(usize), CancelEdit, SaveEdit,
    SetKind(ShortcutKindTab), SetPlace(BuiltinPlace), SetLabel(String), SetTarget(String), SetIcon(String),
    PickApp(String, String), QuickAddPlace(BuiltinPlace),
    Move(usize, isize), Toggle(usize), Delete(usize), ToggleGtkBookmarks,
}

#[derive(Debug, Clone, Copy)]
pub enum SettingChange { SmallIcons(bool), CombineMode(CombineMode), SizePreset(MenuSizePreset), SearchPosition(SearchPosition), CategoryHover, ShowDescriptions, ShowRecentFiles, AvatarOverhang, CompactRightList, HideSidebarIcons, CollapsibleThirdColumn, ResetDefaults }
#[derive(Debug, Clone, Copy)] enum DragMode { PopupTopRight { right_inset: f32, top_inset: f32 }, SidebarDivider { start_x: f32, start_sidebar_w: u32 } }

#[derive(Debug, Clone)]
pub enum ActionMenuAction {
    LaunchCatalog { id: String, gpu: GpuPreference, action: Option<String> }, LauncherContext { result_id: u32, context_id: u32 },
    ToggleFavorite(String), MoveFavorite(usize, isize), ToggleTaskbarPin(String),
    OpenPlace(PathBuf), OpenContainingFolder(PathBuf), RunCommand(String),
    OpenRecentFile(String), OpenRecentFileFolder(String), ClearRecentFiles,
}
#[derive(Debug, Clone)] pub struct ActionMenuItem { pub label: String, pub action: ActionMenuAction }
impl ActionMenuItem { fn new(l: impl Into<String>, action: ActionMenuAction) -> Self { Self { label: l.into(), action } } }
#[derive(Debug, Clone)] pub struct ActionMenu { pub title: String, pub items: Vec<ActionMenuItem>, pub selected: usize }
#[derive(Debug, Clone)]
pub struct BackgroundRefreshSnapshot {
    pub catalog: Catalog, pub known_app_ids: HashSet<String>, pub categories: Vec<CategoryEntry>,
    pub shortcuts_gen: u64, pub resolved_shortcuts: Vec<ResolvedShortcut>, pub shortcut_icons: Vec<widget::icon::Handle>,
    pub recent_files: Vec<RecentFile>, pub recent_file_icons: Vec<widget::icon::Handle>,
    pub taskbar_pins: Vec<String>, pub tasks_config: TasksConfig, pub panel_height: u32, pub follow_cosmic_accent: bool,
}

pub struct IconCache {
    categories: HashMap<CategoryId, widget::icon::Handle>,
    power: [widget::icon::Handle; 6],
    pub default_app: widget::icon::Handle,
    pub default_avatar: widget::icon::Handle,
    pub clear_recent: widget::icon::Handle,
    pub search_glass_light: widget::icon::Handle,
    pub search_glass_dark: widget::icon::Handle,
}
impl IconCache {
    pub fn new() -> Self {
        let mut categories = HashMap::with_capacity(14);
        for id in [
            CategoryId::All, CategoryId::Accessories, CategoryId::Education, CategoryId::Games, CategoryId::Graphics,
            CategoryId::Internet, CategoryId::Office, CategoryId::SoundVideo, CategoryId::Development, CategoryId::Other,
            CategoryId::Preferences, CategoryId::Administration, CategoryId::RecentApps, CategoryId::RecentFiles,
        ] {
            categories.insert(id, widget::icon::from_name(id.icon_name()).size(16).handle());
        }
        let power = [
            widget::icon::from_name(PowerRailAction::Lock.icon_name()).size(15).handle(),
            widget::icon::from_name(PowerRailAction::Suspend.icon_name()).size(15).handle(),
            widget::icon::from_name(PowerRailAction::Reboot.icon_name()).size(15).handle(),
            widget::icon::from_name(PowerRailAction::LogOff.icon_name()).size(15).handle(),
            widget::icon::from_svg_bytes(COGWHEEL_SVG),
            widget::icon::from_name(PowerRailAction::PowerOff.icon_name()).size(15).handle(),
        ];
        Self {
            categories, power,
            default_app: widget::icon::from_name("application-x-executable").size(32).handle(),
            default_avatar: widget::icon::from_name("avatar-default-symbolic").size(48).handle(),
            clear_recent: widget::icon::from_name("edit-clear-all-symbolic").size(16).handle(),
            search_glass_light: widget::icon::from_svg_bytes(SEARCH_GLASS_LIGHT_SVG),
            search_glass_dark: widget::icon::from_svg_bytes(SEARCH_GLASS_DARK_SVG),
        }
    }
    pub fn category(&self, id: CategoryId) -> widget::icon::Handle {
        self.categories.get(&id).cloned().unwrap_or_else(|| self.default_app.clone())
    }
    pub fn power(&self, a: PowerRailAction) -> widget::icon::Handle {
        let i = match a {
            PowerRailAction::Lock => 0, PowerRailAction::Suspend => 1, PowerRailAction::Reboot => 2,
            PowerRailAction::LogOff => 3, PowerRailAction::Settings => 4, PowerRailAction::PowerOff => 5,
        };
        self.power[i].clone()
    }
    pub fn search_glass(&self, is_dark: bool) -> widget::icon::Handle {
        if is_dark { self.search_glass_dark.clone() } else { self.search_glass_light.clone() }
    }
}

pub fn resolve_named_icon(name: &str, sz: u16, fallbacks: &[&str]) -> widget::icon::Handle {
    let t = name.trim();
    if t.contains('/') {
        let p = Path::new(t);
        if p.is_file() { return widget::icon::from_path(p.to_path_buf()); }
    }
    let primary = if t.is_empty() { fallbacks.first().copied().unwrap_or("application-x-executable") } else { t };
    let mut n = widget::icon::from_name(primary).prefer_svg(true).size(sz);
    if !fallbacks.is_empty() {
        n = n.fallback(Some(IconFallback::Names(fallbacks.iter().map(|s| (*s).to_string().into()).collect())));
    }
    n.handle()
}
fn resolve_shortcut_icons(shortcuts: &[ResolvedShortcut], catalog: &Catalog, default_app: &widget::icon::Handle) -> Vec<widget::icon::Handle> {
    shortcuts.iter().map(|s| {
        if let ResolvedShortcutTarget::DesktopEntry(id) = &s.target && s.icon_name.is_empty() {
            return catalog.find_by_id(id).or_else(|| catalog.find_by_path(Path::new(id)))
                .map_or_else(|| default_app.clone(), |a| a.icon_handle.clone());
        }
        resolve_named_icon(&s.icon_name, 24, &["folder-symbolic", "application-x-executable"])
    }).collect()
}
fn resolve_recent_file_icons(files: &[RecentFile]) -> Vec<widget::icon::Handle> {
    files.iter().map(|f| resolve_named_icon(&f.mime_type.replace('/', "-"), 32, &["text-x-generic", "application-x-executable"])).collect()
}
pub fn pop_search_query(q: &str, word: bool) -> String {
    if q.is_empty() { return String::new(); }
    if !word { let mut out = q.to_string(); out.pop(); return out; }
    let is_sep = |c: char| c.is_whitespace() || matches!(c, '/' | '-' | '_' | '.');
    let trimmed = q.trim_end_matches(is_sep);
    if trimmed.is_empty() { return String::new(); }
    let cut = trimmed.char_indices().rev().find(|&(_, c)| is_sep(c)).map_or(0, |(i, c)| i + c.len_utf8());
    trimmed[..cut].to_string()
}

struct CursorTrackState {
    popup_id: Option<window::Id>,
    last_pos: Point,
    hover_aim_enabled: bool,
    categories_rect: Rectangle,
    hover_aim: HoverAim,
}
static CURSOR_TRACK: LazyLock<Mutex<CursorTrackState>> = LazyLock::new(|| {
    Mutex::new(CursorTrackState {
        popup_id: None, last_pos: Point::ORIGIN, hover_aim_enabled: false,
        categories_rect: Rectangle::new(Point::ORIGIN, Size::ZERO), hover_aim: HoverAim::default(),
    })
});
fn cursor_track() -> &'static Mutex<CursorTrackState> { &CURSOR_TRACK }
fn last_tracked_cursor_pos() -> Point { cursor_track().lock().map_or(Point::ORIGIN, |g| g.last_pos) }
fn reset_tracked_hover_aim() { if let Ok(mut g) = cursor_track().lock() { g.hover_aim.reset(); } }
#[derive(Debug, Clone)]
pub enum Message {
    Noop, ToggleMenu, ToggleMenuFromIpc, OrbHover(bool), OrbHoverTick, OrbBleedEvent(OrbBleedEvent),
    WindowEvent(window::Id, bool), PopupFocused(window::Id), PopupResized(window::Id, Size), PopupClosed(window::Id),
    OrbCloseGraceExpired(u64), SearchChanged(String), ClearSearch, SelectAllSearch, KeyNav(KeyNavDir),
    KeyActivate(ActivateMod), QuickLaunch(usize), KeyCharFallback(String), KeyBackspaceFallback { word: bool }, CursorMoved(window::Id, Point),
    StartPopupResize, StartSidebarResize, EndResizeDrag, DividerHover(bool), CornerGripHover(bool),
    TogglePowerOverflow, ClosePowerOverflow, CategoryHovered(CategoryId), CategorySelected(CategoryId),
    HoverAimDwell(u64), ScrollChanged(ScrollPane, f32, f32),
    LaunchCatalogApp { id: String, gpu: GpuPreference, action: Option<String> },
    ActivateShortcut(usize), OpenShortcutContext(usize), OpenRecentFile(String), ClearRecentFiles, ActivateSearchResult(usize),
    OpenAppContext(String), OpenFavoriteContext(usize, String), OpenRecentFileContext(String),
    RequestSearchContext(usize), ExecuteActionMenuItem(usize), CloseActionMenu, OpenUserSettings,
    RemoteOpenSettings(u64), OpenSettingsMenu, OpenSettingsMenuNow, LaunchCosmicSettings, Power(PowerAction),
    ToggleCustomizer, Setting(SettingChange), DrawerTick, DrawerSurfaceFallback(u64), BlurSyncTick,
    Shortcut(ShortcutAction), PanelHeightChanged(u32), AvatarLoaded(Option<StampedAvatar>),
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
    pub icons: IconCache, pub catalog: Catalog, pub categories: Vec<CategoryEntry>, pub active_category: CategoryId,
    pub resolved_shortcuts: Vec<ResolvedShortcut>, pub shortcut_icons: Vec<widget::icon::Handle>,
    pub recent_files: Vec<RecentFile>, pub recent_file_icons: Vec<widget::icon::Handle>,
    pub cached_browse_indices: Vec<usize>, pub cached_local_search_indices: Vec<usize>, pub cached_favorite_indices: Vec<(usize, usize)>,
    pub config: StartConfig, pub taskbar_pins: Vec<String>, pub orb: OrbState, orb_bleed_tx: Option<calloop::channel::Sender<OrbBleedCommand>>,
    pub avatar: AvatarState, pub corner_glow: CornerGlowSprites, pub popup: Option<window::Id>, pub context_popup: Option<window::Id>,
    surface_width: u32, surface_total_h: u32, drag_mode: Option<DragMode>,
    resize_in_flight: Option<Instant>, last_drag_cursor: Option<Point>, last_sent_popup_size: Option<(u32, u32)>, last_blur_key: Option<(u32, u32, u32)>,
    pub divider_hovered: bool, pub corner_grip_hovered: bool, pub power_overflow_open: bool, pub power_overflow_selected: usize,
    pub search_query: String, pub search_input_id: widget::Id, scroll_ids: [widget::Id; 3], scroll_y: [f32; 3], viewport_h: [f32; 3],
    pub nav: NavState, launcher_tx: Option<mpsc::UnboundedSender<LauncherRequest>>,
    pub launcher_unavailable: bool, pub search_pending: bool, search_seq: u64,
    last_resize_sent: Option<Instant>, last_refresh_at: Option<Instant>, refresh_in_flight: bool,
    pub search_results: Vec<SearchResult>, pub search_icons: Vec<Option<widget::icon::Handle>>,
    pub search_category_icons: Vec<Option<widget::icon::Handle>>, pending_context_result: Option<SearchResult>,
    pub action_menu: Option<ActionMenu>, launch_env: LaunchEnv, pub customizer_open: bool, pub shortcut_editor: Option<ShortcutEditorState>,
    shortcuts_gen: u64, pub panel_height: u32, pub tasks_config: TasksConfig, pub is_dark: bool, pub system_accent_rgb: [f32; 3],
    pub follow_cosmic_accent: bool, last_settings_nonce: u64,
    /// Collapsible third column: true while a category click has revealed it.
    drawer_open: bool,
    /// Sweep position: 0 = compact 2-column, 1 = expanded 3-column.
    drawer_progress: f32, drawer_from: f32, drawer_to: f32, drawer_started: Option<Instant>,
    /// Expand requested; waiting for the one-time surface pre-expand configure before sweeping.
    drawer_wait_surface: bool, drawer_wait_since: Option<Instant>, drawer_seq: u64,
}

impl AeroStart {
    pub fn search_active(&self) -> bool { !self.search_query.trim().is_empty() }
    pub fn user_display_name(&self) -> &str { &self.user_name }
    pub fn scroll_id(&self, p: ScrollPane) -> widget::Id { self.scroll_ids[p as usize].clone() }
    pub fn scroll_y(&self, p: ScrollPane) -> f32 { self.scroll_y[p as usize] }
    pub fn viewport_h(&self, p: ScrollPane) -> f32 { self.viewport_h[p as usize] }
    pub fn is_dragging_popup(&self) -> bool { matches!(self.drag_mode, Some(DragMode::PopupTopRight { .. })) }
    pub fn is_surface_resizing(&self) -> bool { self.is_dragging_popup() || self.drawer_animating() || self.resize_in_flight.is_some() }
    pub fn is_dragging_sidebar(&self) -> bool { matches!(self.drag_mode, Some(DragMode::SidebarDivider { .. })) }
    pub fn surface_size(&self) -> (u32, u32) { (self.surface_width, self.surface_total_h) }
    pub fn bleed_anchor(&self) -> BleedAnchor { match self.core.applet.anchor { PanelAnchor::Bottom => BleedAnchor::Bottom, PanelAnchor::Top => BleedAnchor::Top, _ => BleedAnchor::None } }
    pub fn result_row_height(&self) -> f32 { if self.config.compact_right_list { RESULT_ROW_H_COMPACT_LIST } else if self.config.show_descriptions { RESULT_ROW_H_DESC } else { RESULT_ROW_H_COMPACT } }
    pub fn view_geometry(&self) -> PopupGeometry {
        // Draw the size the drag requested. libcosmic applies that size to the
        // popup window geometry immediately, while the xdg_popup configure that
        // updates surface_width/surface_total_h lags. Laying the menu out at the
        // lagged surface size leaves a transparent padding rectangle.
        self.config.geometry()
    }
    pub fn drawer_enabled(&self) -> bool { self.config.collapsible_third_column }
    /// Whether the third column should be revealed (category click, active search, or the customizer).
    fn drawer_revealed_target(&self) -> bool { !self.drawer_enabled() || self.customizer_open || self.drawer_open || self.search_active() }
    fn drawer_animating(&self) -> bool { self.drawer_started.is_some() || self.drawer_wait_surface }
    /// Sweep position evaluated from the clock so every redraw lands on the exact eased frame.
    pub fn drawer_progress_now(&self) -> f32 {
        let Some(st) = self.drawer_started else { return self.drawer_progress };
        let t = st.elapsed().as_secs_f32() * 1000.0 / DRAWER_SWEEP_MS as f32;
        if t >= 1.0 { self.drawer_to } else { self.drawer_from + (self.drawer_to - self.drawer_from) * ease_out_cubic(t) }
    }
    /// Width of the visible glass. Equals the configured width unless the collapsible third column is partly hidden.
    pub fn visible_menu_width(&self) -> u32 {
        let g = self.config.geometry();
        if !self.drawer_enabled() || self.customizer_open { return g.width; }
        sweep_width(compact_width_for(&g), g.width, self.drawer_progress_now())
    }
    /// True while the collapsible menu is settled in its compact 2-column state.
    pub fn drawer_compact_settled(&self) -> bool {
        self.drawer_enabled() && !self.customizer_open && !self.drawer_animating() && !self.drawer_revealed_target() && self.drawer_progress <= 0.001
    }
    /// Popup surface width the menu rests at: compact while the third column is hidden, otherwise the full width.
    fn resting_surface_width(&self) -> u32 {
        let g = self.config.geometry();
        if self.drawer_compact_settled() { compact_width_for(&g) } else { g.width }
    }
    fn sync_visible_blur(&mut self, id: window::Id) -> app::Task<Message> {
        let g = self.config.geometry();
        let w = self.visible_menu_width();
        let y_off = if self.bleed_anchor() == BleedAnchor::Top {
            g.overhang_px
        } else {
            self.surface_total_h.saturating_sub(g.total_h) + g.overhang_px
        };
        let key = (w, y_off, g.main_glass_h);
        if self.last_blur_key == Some(key) { return Task::none(); }
        self.last_blur_key = Some(key);
        let blur = wayland_blur::blur(id, Some(vec![Rectangle::new(Point::new(0.0, y_off as f32), Size::new(w as f32, g.main_glass_h as f32))])).discard();
        if self.is_dragging_popup() {
            let flush = Task::perform(async { tokio::time::sleep(Duration::from_millis(16)).await }, |_| cosmic::Action::App(Message::BlurSyncTick));
            Task::batch([blur, flush])
        } else { blur }
    }
    /// Resize the popup surface to its resting width (one request; deduplicated) and match the blur region.
    fn settle_surface(&mut self) -> app::Task<Message> {
        let Some(id) = self.popup else { return Task::none() };
        if self.drag_mode.is_some() { return Task::none(); }
        let g = self.config.geometry();
        let sz = self.request_popup_surface_size(id, self.resting_surface_width(), g.total_h);
        Task::batch([sz, self.sync_visible_blur(id)])
    }
    fn begin_drawer_sweep(&mut self) {
        self.drawer_wait_surface = false; self.drawer_wait_since = None;
        self.drawer_from = self.drawer_progress;
        self.drawer_started = Some(Instant::now());
    }
    /// Drive the sweep toward the current reveal target. Expanding pre-grows the transparent popup
    /// surface once (no per-frame xdg_popup.reposition); collapsing shrinks it once the sweep ends.
    fn sync_drawer(&mut self) -> app::Task<Message> {
        let want = if self.drawer_revealed_target() { 1.0 } else { 0.0 };
        if !self.drawer_enabled() {
            let changed = self.drawer_progress != 1.0 || self.drawer_animating();
            self.drawer_progress = 1.0; self.drawer_from = 1.0; self.drawer_to = 1.0;
            self.drawer_started = None; self.drawer_wait_surface = false; self.drawer_wait_since = None;
            return if changed || self.popup.is_some() { self.settle_surface() } else { Task::none() };
        }
        if self.drawer_animating() {
            if (self.drawer_to - want).abs() < 0.001 { return Task::none(); }
            // Reverse mid-sweep from the currently displayed position.
            let cur = self.drawer_progress_now();
            self.drawer_progress = cur;
            self.drawer_to = want;
            if want < 0.5 { self.begin_drawer_sweep(); return self.popup.map_or(Task::none(), |id| self.sync_visible_blur(id)); }
        } else if (self.drawer_progress - want).abs() < 0.001 {
            self.drawer_to = want;
            return Task::none();
        } else {
            self.drawer_to = want;
        }
        if want > 0.5 {
            let g = self.config.geometry();
            if let Some(id) = self.popup && self.surface_width + 1 < g.width && self.drag_mode.is_none() {
                self.drawer_wait_surface = true; self.drawer_wait_since = Some(Instant::now()); self.drawer_started = None;
                self.drawer_seq = self.drawer_seq.wrapping_add(1);
                let seq = self.drawer_seq;
                let bl = self.sync_visible_blur(id);
                let grow = self.request_popup_surface_size(id, g.width, g.total_h);
                let fallback = Task::perform(async move { tokio::time::sleep(Duration::from_millis(90)).await }, move |_| cosmic::Action::App(Message::DrawerSurfaceFallback(seq)));
                return Task::batch([bl, grow, fallback]);
            }
        }
        self.begin_drawer_sweep();
        Task::none()
    }
    fn on_drawer_tick(&mut self) -> app::Task<Message> {
        if self.drawer_wait_surface {
            if self.drawer_wait_since.is_some_and(|t| t.elapsed() >= Duration::from_millis(90)) { self.begin_drawer_sweep(); }
            return Task::none();
        }
        let Some(st) = self.drawer_started else { return Task::none() };
        let done = st.elapsed() >= Duration::from_millis(DRAWER_SWEEP_MS);
        self.drawer_progress = if done { self.drawer_to } else { self.drawer_progress_now() };
        if done { self.drawer_started = None; }
        let Some(id) = self.popup else { return Task::none() };
        if done && self.drawer_to < 0.5 { return self.settle_surface(); }
        self.sync_visible_blur(id)
    }
    fn on_category_clicked(&mut self, c: CategoryId) -> app::Task<Message> {
        if !self.drawer_enabled() { return self.select_cat(c); }
        let revealed = self.drawer_open && (self.drawer_to > 0.5 || !self.drawer_animating());
        match drawer_click(revealed, c == self.active_category) {
            DrawerClick::Collapse => { self.drawer_open = false; self.sync_drawer() }
            DrawerClick::Expand => { self.drawer_open = true; let sc = self.select_cat(c); Task::batch([sc, self.sync_drawer()]) }
            DrawerClick::Switch => self.select_cat(c),
        }
    }
    fn rebuild_browse_cache(&mut self) { self.cached_browse_indices = self.catalog.app_indices_for_category(self.active_category, &self.config.recent_ids); }
    fn rebuild_local_search_cache(&mut self) { self.cached_local_search_indices = if self.search_active() { self.catalog.search_local_indices(&self.search_query) } else { Vec::new() }; }
    fn rebuild_favorites_cache(&mut self) {
        let mut out: Vec<(usize, usize)> = Vec::new();
        for (i, id) in self.config.favorite_apps.iter().enumerate() {
            if let Some(ci) = self.catalog.index_by_id(id) && !out.iter().any(|(_, e)| *e == ci) { out.push((i, ci)); }
        }
        self.cached_favorite_indices = out;
    }
    fn rebuild_shortcuts(&mut self) {
        self.resolved_shortcuts = load_sidebar_shortcuts(self.config.shortcuts(), self.config.gtk_bookmarks_enabled());
        self.shortcut_icons = resolve_shortcut_icons(&self.resolved_shortcuts, &self.catalog, &self.icons.default_app);
    }
    fn sync_cursor_track(&self) {
        if let Ok(mut g) = cursor_track().lock() {
            g.popup_id = self.popup;
            g.hover_aim_enabled = self.popup.is_some() && self.drag_mode.is_none() && !self.customizer_open && !self.search_active()
                && self.config.category_hover && self.action_menu.is_none() && !self.power_overflow_open;
            g.categories_rect = self.config.geometry().categories_rect;
        }
    }
    fn sync_bleed_render(&self) { if let Some(tx) = &self.orb_bleed_tx { let _ = tx.send(OrbBleedCommand::Render { popup_open: self.popup.is_some(), hover_progress: self.orb.hover_progress }); } }
    fn sync_bleed_cfg(&mut self) {
        let (pm, anchor) = (PanelMetrics::for_height(self.panel_height), self.bleed_anchor());
        let sprites = self.orb.ensure_slices(&pm, anchor);
        let geometry = BleedGeometry { bar_h: pm.bar_h.round() as u32, slot_w: pm.orb_sprite_w().round() as u32, bleed_h: pm.orb_bleed_px().round() as u32, anchor };
        if let Some(tx) = &self.orb_bleed_tx { let _ = tx.send(OrbBleedCommand::Configure { geometry, sprites }); }
        self.sync_bleed_render();
    }
    fn send_launcher(&self, r: LauncherRequest) { if let Some(tx) = &self.launcher_tx { let _ = tx.send(r); } }
    fn nav_counts(&self) -> NavCounts {
        let results = if self.search_active() { if !self.launcher_unavailable { self.search_results.len() } else { self.cached_local_search_indices.len() } }
            else if self.active_category == CategoryId::RecentFiles { if self.recent_files.is_empty() { 0 } else { self.recent_files.len() + 1 } }
            else { self.cached_browse_indices.len() };
        NavCounts { sidebar: self.resolved_shortcuts.len() + self.cached_favorite_indices.len(), categories: if self.search_active() { 0 } else { self.categories.len() }, results, power_rail: self.config.power_rail_layout().focus_slot_count() }
    }
    fn refresh_browse(&mut self, mark_new: bool) {
        self.catalog = Catalog::scan(&self.locales, &mut self.known_app_ids, mark_new);
        self.categories = self.catalog.categories(self.config.show_recent_files);
        if !self.categories.iter().any(|c| c.id == self.active_category) { self.active_category = CategoryId::All; }
        self.rebuild_shortcuts();
        self.rebuild_favorites_cache();
        self.rebuild_browse_cache();
        self.rebuild_local_search_cache();
        self.recent_files = if self.config.show_recent_files { load_recent_files() } else { Vec::new() };
        self.recent_file_icons = resolve_recent_file_icons(&self.recent_files);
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
            FocusColumn::Sidebar => (0, self.nav.sidebar_idx, self.config.sidebar_row_height() + 2.0, 2.0, 16.0, (g.main_glass_h as f32 - 120.0).max(160.0)),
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
        self.rebuild_browse_cache();
        if let Some(p) = self.categories.iter().position(|e| e.id == cat) { self.nav.category_idx = p; }
        self.nav.result_idx = 0; self.action_menu = None; self.power_overflow_open = false;
        self.sync_cursor_track();
        self.scroll_results_top()
    }
    fn activate_shortcut(&mut self, idx: usize, gpu: GpuPreference) -> app::Task<Message> {
        let Some(sc) = self.resolved_shortcuts.get(idx).cloned() else { return Task::none() };
        match sc.target {
            ResolvedShortcutTarget::Path(p) => { xdg_open(p.to_string_lossy().into_owned()); self.close_popup() }
            ResolvedShortcutTarget::Command(cmd) => { spawn_custom_command(&cmd); self.close_popup() }
            ResolvedShortcutTarget::DesktopEntry(id) => {
                let entry = self.catalog.find_by_id(&id).or_else(|| self.catalog.find_by_path(Path::new(&id)))
                    .map(|a| a.entry.clone())
                    .or_else(|| cosmic::desktop::load_desktop_file(&self.locales, PathBuf::from(&id)));
                if let Some(e) = entry { self.launch_entry(e, gpu, None) } else { self.close_popup() }
            }
        }
    }
    fn shortcut_context_menu(&self, idx: usize) -> Option<ActionMenu> {
        let sc = self.resolved_shortcuts.get(idx)?;
        match &sc.target {
            ResolvedShortcutTarget::Path(p) => {
                let mut items = vec![ActionMenuItem::new("Open", ActionMenuAction::OpenPlace(p.clone()))];
                if p.is_file() && let Some(parent) = p.parent() {
                    items.push(ActionMenuItem::new("Open Containing Folder", ActionMenuAction::OpenContainingFolder(parent.to_path_buf())));
                }
                Some(ActionMenu { title: sc.label.clone(), items, selected: 0 })
            }
            ResolvedShortcutTarget::Command(cmd) => Some(ActionMenu { title: sc.label.clone(), items: vec![ActionMenuItem::new("Run", ActionMenuAction::RunCommand(cmd.clone()))], selected: 0 }),
            ResolvedShortcutTarget::DesktopEntry(id) => self.catalog.find_by_id(id).or_else(|| self.catalog.find_by_path(Path::new(id))).map(|a| self.app_menu(a, None)),
        }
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
    fn close_ctx(&mut self) -> app::Task<Message> { self.action_menu = None; self.sync_cursor_track(); ui::destroy_popup(self.context_popup.take()) }
    fn open_ctx(&mut self, menu: ActionMenu, origin: Point) -> app::Task<Message> {
        let cp = self.close_ctx();
        let Some(parent) = self.popup else { self.action_menu = Some(menu); self.sync_cursor_track(); return cp };
        let (w, h, id) = (232u32, (8 + if menu.title.is_empty() { 0 } else { 28 } + menu.items.len() as u32 * 29).clamp(36, 480), window::Id::unique());
        self.action_menu = Some(menu); self.context_popup = Some(id); self.sync_cursor_track();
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
        let (loc, mut kn, sc_gen, sc_list, inc_bm, srec, def_app) = (
            Arc::clone(&self.locales), self.known_app_ids.clone(), self.shortcuts_gen, self.config.shortcuts().to_vec(),
            self.config.gtk_bookmarks_enabled(), self.config.show_recent_files, self.icons.default_app.clone(),
        );
        Task::perform(async move {
            tokio::task::spawn_blocking(move || {
                let catalog = Catalog::scan(&loc, &mut kn, mark_new);
                let categories = catalog.categories(srec);
                let resolved_shortcuts = load_sidebar_shortcuts(&sc_list, inc_bm);
                let shortcut_icons = resolve_shortcut_icons(&resolved_shortcuts, &catalog, &def_app);
                let recent_files = if srec { load_recent_files() } else { Vec::new() };
                let recent_file_icons = resolve_recent_file_icons(&recent_files);
                Box::new(BackgroundRefreshSnapshot {
                    catalog, known_app_ids: kn, categories, shortcuts_gen: sc_gen, resolved_shortcuts, shortcut_icons,
                    recent_files, recent_file_icons, taskbar_pins: load_pinned_tasks(),
                    tasks_config: load_tasks_config(), panel_height: panel_height_px(), follow_cosmic_accent: load_follow_cosmic_accent(),
                })
            }).await.ok()
        }, |s| cosmic::Action::App(s.map_or(Message::Noop, Message::BackgroundRefreshDone)))
    }
    fn sync_popup_blur(&mut self, id: window::Id, w: u32, total_h: u32) -> app::Task<Message> {
        let ov = if self.config.avatar_overhang { AVATAR_OVERHANG_PX } else { 0 };
        let mgh = total_h.saturating_sub(ov).max(1);
        let key = (w, ov, mgh);
        if self.last_blur_key == Some(key) { return Task::none(); }
        self.last_blur_key = Some(key);
        wayland_blur::blur(id, Some(vec![Rectangle::new(Point::new(0.0, ov as f32), Size::new(w as f32, mgh as f32))])).discard()
    }
    fn request_popup_surface_size(&mut self, id: window::Id, w: u32, h: u32) -> app::Task<Message> {
        let target = (w, h);
        if self.last_sent_popup_size == Some(target) { return Task::none(); }
        let now = Instant::now();
        self.last_sent_popup_size = Some(target);
        self.resize_in_flight = Some(now);
        self.last_resize_sent = Some(now);
        wayland_popup::set_size(id, w, h)
    }
    fn request_popup_size(&mut self, id: window::Id) -> app::Task<Message> {
        let g = self.config.geometry();
        self.request_popup_surface_size(id, g.width, g.total_h)
    }
    fn resize_live(&mut self, id: window::Id) -> app::Task<Message> {
        let g = self.config.geometry();
        let sz = self.request_popup_size(id);
        let bl = self.sync_popup_blur(id, g.width, g.total_h);
        Task::batch([sz, bl])
    }
    fn open_popup(&mut self, grab: bool) -> app::Task<Message> {
        let Some(parent_id) = self.core.main_window_id() else { return Task::none() };
        let g = self.config.geometry();
        let open_w = self.resting_surface_width();
        self.surface_width = open_w; self.surface_total_h = g.total_h;
        self.last_sent_popup_size = Some((open_w, g.total_h));
        self.resize_in_flight = None;
        self.last_blur_key = Some((open_w, g.overhang_px, g.main_glass_h));
        let (sid, foc, id) = (self.search_input_id.clone(), !self.customizer_open, window::Id::unique());
        self.popup = Some(id);
        self.sync_cursor_track();
        let br = Rectangle::new(Point::new(0.0, g.overhang_px as f32), Size::new(open_w as f32, g.main_glass_h as f32));
        let open = surface::surface_task(surface::action::app_popup(
            |_| surface::action::LiveSettings { blur: Some(false), corners: Some(CornerRadius { top_left: 8, top_right: 8, bottom_right: 0, bottom_left: 0 }), padding: None },
            move |app: &mut Self| {
                app.popup = Some(id);
                let (pm, pl) = (PanelMetrics::for_height(app.panel_height), if matches!(app.core.applet.anchor, PanelAnchor::Top) { (Anchor::BottomLeft, Gravity::BottomRight) } else { (Anchor::TopLeft, Gravity::TopRight) });
                let s = app.core.applet.get_popup_settings(parent_id, id, Some((open_w, g.total_h)), None, None);
                let min_w = if app.drawer_enabled() { MIN_COMPACT_WIDTH_PX } else { MIN_POPUP_WIDTH_PX }; let mut s = ui::configure_taskbar_popup(s, Limits::NONE.min_width(min_w as f32).max_width(MAX_POPUP_WIDTH_PX as f32).min_height(MIN_POPUP_HEIGHT_PX as f32).max_height((MAX_POPUP_HEIGHT_PX + AVATAR_OVERHANG_PX) as f32), grab, Rectangle { x: 0, y: 0, width: pm.start_slot_w.round() as i32, height: pm.bar_h.round() as i32 }, 0, pl);
                s.positioner.constraint_adjustment = (ConstraintAdjustment::ResizeX | ConstraintAdjustment::ResizeY).bits();
                s.positioner.constraint_adjustment = (ConstraintAdjustment::SlideX | ConstraintAdjustment::SlideY | ConstraintAdjustment::ResizeX | ConstraintAdjustment::ResizeY).bits();
                s
            },
            Some(Box::new(|app: &Self| Element::from(view_start_menu(app)).map(cosmic::Action::App))),
        )).chain(wayland_blur::blur(id, Some(vec![br])).discard());
        if foc { open.chain(widget::text_input::focus(sid)) } else { open }
    }
    fn reset_state(&mut self) {
        if self.drag_mode.take().is_some() { let _ = save_config(&self.config); }
        self.resize_in_flight = None; self.last_sent_popup_size = None; self.last_blur_key = None;
        self.divider_hovered = false; self.corner_grip_hovered = false; self.power_overflow_open = false; self.power_overflow_selected = 0;
        self.customizer_open = false; self.shortcut_editor = None;
        self.search_query.clear(); self.cached_local_search_indices.clear();
        self.search_results.clear(); self.search_icons.clear(); self.search_category_icons.clear();
        self.search_pending = false; self.search_seq = self.search_seq.wrapping_add(1); self.last_resize_sent = None;
        self.pending_context_result = None; self.action_menu = None;
        self.drawer_open = false; self.drawer_started = None; self.drawer_wait_surface = false; self.drawer_wait_since = None;
        self.drawer_progress = 0.0; self.drawer_from = 0.0; self.drawer_to = 0.0;
        if self.active_category != CategoryId::All { self.active_category = CategoryId::All; self.rebuild_browse_cache(); }
        self.nav.reset_for_open(); reset_tracked_hover_aim(); self.sync_cursor_track(); self.send_launcher(LauncherRequest::Interrupt);
    }
    fn close_popup(&mut self) -> app::Task<Message> {
        let had_popup = self.popup.is_some();
        self.orb.on_popup_close_reset();
        let (cc, rs, dp) = (self.close_ctx(), self.reset_scrolls(), ui::destroy_popup(self.popup.take()));
        self.reset_state();
        if had_popup { self.sync_bleed_render(); }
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
        self.sync_cursor_track();
        let Some(menu) = menu else { return cc };
        let Some(item) = menu.items.into_iter().nth(i) else { return self.focus_search() };
        match item.action {
            ActionMenuAction::LaunchCatalog { id, gpu, action } => if let Some(a) = self.catalog.find_by_id(&id).cloned() { return Task::batch([cc, self.launch_entry(a.entry, gpu, action)]); }
            ActionMenuAction::LauncherContext { result_id, context_id } => self.send_launcher(LauncherRequest::ActivateContext(result_id, context_id)),
            ActionMenuAction::ToggleFavorite(id) => { self.config.toggle_favorite(&id); let _ = save_config(&self.config); self.rebuild_favorites_cache(); self.nav.clamp(self.nav_counts()); }
            ActionMenuAction::MoveFavorite(fi, d) => if self.config.move_favorite(fi, d) { let _ = save_config(&self.config); self.rebuild_favorites_cache(); }
            ActionMenuAction::ToggleTaskbarPin(id) => if let Ok((u, _)) = toggle_pinned_task(&id) { self.taskbar_pins = u; }
            ActionMenuAction::OpenPlace(p) | ActionMenuAction::OpenContainingFolder(p) => { xdg_open(p.to_string_lossy().into_owned()); return Task::batch([cc, self.close_popup()]); }
            ActionMenuAction::RunCommand(cmd) => { spawn_custom_command(&cmd); return Task::batch([cc, self.close_popup()]); }
            ActionMenuAction::OpenRecentFile(u) => { xdg_open(u); return self.close_popup(); }
            ActionMenuAction::OpenRecentFileFolder(u) => { show_in_file_manager(u); return self.close_popup(); }
            ActionMenuAction::ClearRecentFiles => if clear_recent_files().is_ok() { self.recent_files.clear(); self.recent_file_icons.clear(); self.nav.clamp(self.nav_counts()); }
        }
        Task::batch([cc, self.focus_search()])
    }
    fn apply_shortcut_action(&mut self, act: ShortcutAction) -> app::Task<Message> {
        let mut changed = false;
        match act {
            ShortcutAction::OpenAdd => { self.shortcut_editor = Some(ShortcutEditorState::new_add()); }
            ShortcutAction::OpenEdit(idx) => if let Some(s) = self.config.shortcuts().get(idx) { self.shortcut_editor = Some(ShortcutEditorState::from_existing(idx, s)); }
            ShortcutAction::CancelEdit => { self.shortcut_editor = None; }
            ShortcutAction::SetKind(k) => if let Some(ed) = &mut self.shortcut_editor {
                ed.kind = k; ed.error = None;
                if k == ShortcutKindTab::Place && ed.label.trim().is_empty() { ed.label = ed.place.label().into(); }
            }
            ShortcutAction::SetPlace(bp) => if let Some(ed) = &mut self.shortcut_editor {
                let prev_default = ed.place.label();
                if ed.label.trim().is_empty() || ed.label.trim() == prev_default { ed.label = bp.label().into(); }
                ed.place = bp; ed.error = None;
            }
            ShortcutAction::SetLabel(v) => if let Some(ed) = &mut self.shortcut_editor { ed.label = v; ed.error = None; }
            ShortcutAction::SetTarget(v) => if let Some(ed) = &mut self.shortcut_editor { ed.target = v; ed.error = None; }
            ShortcutAction::SetIcon(v) => if let Some(ed) = &mut self.shortcut_editor { ed.icon = v; ed.error = None; }
            ShortcutAction::PickApp(id, name) => if let Some(ed) = &mut self.shortcut_editor {
                ed.target = id;
                if ed.label.trim().is_empty() { ed.label = name; }
                ed.error = None;
            }
            ShortcutAction::SaveEdit => {
                let Some(mut ed) = self.shortcut_editor.take() else { return Task::none() };
                let tgt = ed.target.trim();
                let kind = match ed.kind {
                    ShortcutKindTab::Place => ShortcutKind::Place(ed.place),
                    ShortcutKindTab::Path => if tgt.is_empty() { ed.error = Some("Enter a folder or file path."); self.shortcut_editor = Some(ed); return Task::none(); } else { ShortcutKind::Path(tgt.into()) }
                    ShortcutKindTab::Command => if tgt.is_empty() { ed.error = Some("Enter a command to run."); self.shortcut_editor = Some(ed); return Task::none(); } else { ShortcutKind::Command(tgt.into()) }
                    ShortcutKindTab::DesktopEntry => if tgt.is_empty() { ed.error = Some("Choose an app or enter a .desktop ID or path."); self.shortcut_editor = Some(ed); return Task::none(); } else { ShortcutKind::DesktopEntry(tgt.into()) }
                };
                let label = if !ed.label.trim().is_empty() { ed.label.trim().to_string() } else {
                    match &kind {
                        ShortcutKind::Place(bp) => bp.label().into(),
                        ShortcutKind::Path(p) => Path::new(p).file_name().map(|n| n.to_string_lossy().into_owned()).filter(|n| !n.is_empty()).unwrap_or_else(|| p.clone()),
                        ShortcutKind::Command(c) => c.split_whitespace().next().unwrap_or(c).into(),
                        ShortcutKind::DesktopEntry(id) => self.catalog.find_by_id(id).map_or_else(|| id.clone(), |a| a.name.clone()),
                    }
                };
                let icon = (!ed.icon.trim().is_empty()).then(|| ed.icon.trim().to_string());
                if let Some(idx) = ed.editing_idx && let Some(prev) = self.config.shortcuts().get(idx).cloned() {
                    changed = self.config.update_shortcut(idx, SidebarShortcut { id: prev.id, label, kind, icon, enabled: prev.enabled });
                } else {
                    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_millis());
                    self.config.add_shortcut(SidebarShortcut { id: format!("shortcut-{nonce}"), label, kind, icon, enabled: true });
                    changed = true;
                }
            }
            ShortcutAction::QuickAddPlace(bp) => if !self.config.has_builtin_place(bp) { self.config.add_shortcut(SidebarShortcut::builtin(bp)); changed = true; }
            ShortcutAction::Move(idx, d) => {
                if self.config.move_shortcut(idx, d) {
                    changed = true;
                    if let Some(ed) = &mut self.shortcut_editor && let Some(ei) = ed.editing_idx {
                        let target = (idx as isize + d) as usize;
                        if ei == idx { ed.editing_idx = Some(target); } else if ei == target { ed.editing_idx = Some(idx); }
                    }
                }
            }
            ShortcutAction::Toggle(idx) => { changed = self.config.toggle_shortcut(idx); }
            ShortcutAction::Delete(idx) => {
                if self.config.remove_shortcut(idx) {
                    changed = true;
                    if let Some(ed) = &mut self.shortcut_editor && let Some(ei) = ed.editing_idx {
                        if ei == idx { self.shortcut_editor = None; } else if ei > idx { ed.editing_idx = Some(ei - 1); }
                    }
                }
            }
            ShortcutAction::ToggleGtkBookmarks => { let next = !self.config.gtk_bookmarks_enabled(); self.config.set_gtk_bookmarks_enabled(next); changed = true; }
        }
        if changed { self.shortcuts_gen = self.shortcuts_gen.wrapping_add(1); let _ = save_config(&self.config); self.rebuild_shortcuts(); self.nav.clamp(self.nav_counts()); }
        Task::none()
    }
    fn apply_setting(&mut self, c: SettingChange) -> app::Task<Message> {
        let mut rsz = false;
        match c {
            SettingChange::SmallIcons(s) => { self.panel_height = if s { SMALL_PANEL_HEIGHT } else { STANDARD_PANEL_HEIGHT }; let _ = set_small_icons_mode(s); return Task::none(); }
            SettingChange::CombineMode(m) => { self.tasks_config.combine_mode = m; let _ = save_tasks_config(&self.tasks_config); return Task::none(); }
            SettingChange::SizePreset(p) => { let (w, h) = p.dimensions(); if (self.config.popup_width, self.config.popup_height) == (w, h) { return Task::none(); } self.config.popup_width = w; self.config.popup_height = h; self.config.sidebar_width = self.config.clamped_sidebar_width(); rsz = true; }
            SettingChange::SearchPosition(sp) => { if self.config.search_position == sp { return Task::none(); } self.config.search_position = sp; }
            SettingChange::CategoryHover => { self.config.category_hover = !self.config.category_hover; reset_tracked_hover_aim(); }
            SettingChange::ShowDescriptions => self.config.show_descriptions = !self.config.show_descriptions,
            SettingChange::CompactRightList => self.config.compact_right_list = !self.config.compact_right_list,
            SettingChange::HideSidebarIcons => self.config.hide_sidebar_icons = !self.config.hide_sidebar_icons,
            SettingChange::CollapsibleThirdColumn => { self.config.collapsible_third_column = !self.config.collapsible_third_column; self.drawer_open = false; }
            SettingChange::AvatarOverhang => { self.config.avatar_overhang = !self.config.avatar_overhang; rsz = true; }
            SettingChange::ShowRecentFiles => {
                self.config.show_recent_files = !self.config.show_recent_files;
                self.categories = self.catalog.categories(self.config.show_recent_files);
                self.recent_files = if self.config.show_recent_files { load_recent_files() } else { Vec::new() };
                self.recent_file_icons = resolve_recent_file_icons(&self.recent_files);
                if !self.config.show_recent_files && self.active_category == CategoryId::RecentFiles { self.active_category = CategoryId::All; self.rebuild_browse_cache(); }
                self.nav.clamp(self.nav_counts());
            }
            SettingChange::ResetDefaults => {
                let (prev, rec) = ((self.config.popup_width, self.config.popup_height, self.config.avatar_overhang), std::mem::take(&mut self.config.recent_ids));
                self.config = StartConfig { recent_ids: rec, ..StartConfig::default() };
                self.shortcut_editor = None; self.shortcuts_gen = self.shortcuts_gen.wrapping_add(1);
                self.rebuild_shortcuts(); self.rebuild_favorites_cache(); self.rebuild_browse_cache();
                self.categories = self.catalog.categories(self.config.show_recent_files);
                self.recent_files = if self.config.show_recent_files { load_recent_files() } else { Vec::new() };
                self.recent_file_icons = resolve_recent_file_icons(&self.recent_files);
                self.power_overflow_open = false; self.nav.clamp(self.nav_counts());
                rsz = (self.config.popup_width, self.config.popup_height, self.config.avatar_overhang) != prev;
            }
        }
        self.sync_cursor_track();
        let _ = save_config(&self.config);
        if rsz && let Some(id) = self.popup {
            if !self.drawer_enabled() { return self.resize_live(id); }
            let r = self.resize_live(id); return Task::batch([r, self.sync_drawer(), self.settle_surface()]);
        }
        if matches!(c, SettingChange::CollapsibleThirdColumn | SettingChange::ResetDefaults) {
            let d = self.sync_drawer();
            return Task::batch([d, self.settle_surface()]);
        }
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
        let (g, cat, icons) = (cfg.geometry(), Catalog::scan(&loc, &mut known, false), IconCache::new());
        let cats = cat.categories(cfg.show_recent_files);
        let resolved_shortcuts = load_sidebar_shortcuts(cfg.shortcuts(), cfg.gtk_bookmarks_enabled());
        let shortcut_icons = resolve_shortcut_icons(&resolved_shortcuts, &cat, &icons.default_app);
        let rec = if cfg.show_recent_files { load_recent_files() } else { Vec::new() };
        let recent_file_icons = resolve_recent_file_icons(&rec);
        let cached_browse_indices = cat.app_indices_for_category(CategoryId::All, &cfg.recent_ids);
        let mut app = Self {
            core, locales: Arc::from(loc), known_app_ids: known, user_name: std::env::var("USER").unwrap_or_else(|_| "User".into()),
            icons, catalog: cat, categories: cats, active_category: CategoryId::All,
            resolved_shortcuts, shortcut_icons, recent_files: rec, recent_file_icons,
            cached_browse_indices, cached_local_search_indices: Vec::new(), cached_favorite_indices: Vec::new(),
            config: cfg, taskbar_pins: load_pinned_tasks(), orb: OrbState::load(), orb_bleed_tx: None, avatar: AvatarState::load(),
            corner_glow: load_corner_glow_sprites(), popup: None, context_popup: None, surface_width: g.width, surface_total_h: g.total_h,
            drag_mode: None, resize_in_flight: None, last_drag_cursor: None, last_sent_popup_size: None, last_blur_key: None,
            divider_hovered: false, corner_grip_hovered: false, power_overflow_open: false, power_overflow_selected: 0,
            search_query: String::new(), search_input_id: widget::Id::new("aero-start-search"),
            scroll_ids: [widget::Id::new("aero-start-sidebar-scroll"), widget::Id::new("aero-start-categories-scroll"), widget::Id::new("aero-start-results-scroll")],
            scroll_y: [0.0; 3], viewport_h: [0.0; 3], nav: NavState::default(),
            launcher_tx: None, launcher_unavailable: false, search_pending: false, search_seq: 0,
            last_resize_sent: None, last_refresh_at: Some(Instant::now()), refresh_in_flight: false, search_results: Vec::new(),
            search_icons: Vec::new(), search_category_icons: Vec::new(), pending_context_result: None, action_menu: None,
            launch_env: LaunchEnv::default(), customizer_open: false, shortcut_editor: None, shortcuts_gen: 0, panel_height: panel_height_px(),
            tasks_config: load_tasks_config(), is_dark: sys.cosmic().is_dark, system_accent_rgb: system_accent_rgb(sys.cosmic()),
            follow_cosmic_accent: load_follow_cosmic_accent(),
            drawer_open: false, drawer_progress: 0.0, drawer_from: 0.0, drawer_to: 0.0, drawer_started: None,
            drawer_wait_surface: false, drawer_wait_since: None, drawer_seq: 0,
            last_settings_nonce: cosmic_config::Config::new(AERO_START_CONFIG_ID, 1).ok().and_then(|c| c.get::<u64>("open_settings_nonce").ok()).unwrap_or(0),
        };
        app.rebuild_favorites_cache();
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
        if self.customizer_open && self.shortcut_editor.take().is_some() { return Task::none(); }
        let was_customizer = self.customizer_open;
        if std::mem::take(&mut self.power_overflow_open) || std::mem::take(&mut self.customizer_open) {
            self.sync_cursor_track();
            if was_customizer && self.drawer_enabled() {
                self.drawer_progress = if self.drawer_revealed_target() { 1.0 } else { 0.0 };
                self.drawer_to = self.drawer_progress; self.drawer_started = None; self.drawer_wait_surface = false;
                return Task::batch([self.settle_surface(), self.focus_search()]);
            }
            return self.focus_search();
        }
        if self.drawer_enabled() && self.drawer_open && !self.search_active() && self.popup.is_some() {
            // Escape first folds the revealed third column back into the compact 2-column menu.
            self.drawer_open = false; self.nav.column = FocusColumn::Categories;
            return self.sync_drawer();
        }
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
        if self.popup.is_some() && self.drawer_animating() { subs.push(cosmic::iced::time::every(Duration::from_millis(16)).map(|_| Message::DrawerTick)); }
        if self.popup.is_some() {
            subs.push(cosmic::iced::event::listen_raw(|ev, _, id| match ev {
                Event::Mouse(mouse::Event::CursorMoved { position }) => {
                    if let Ok(mut g) = cursor_track().lock() && g.popup_id == Some(id) {
                        g.last_pos = position;
                        if g.hover_aim_enabled { let r = g.categories_rect; g.hover_aim.on_cursor_moved(position, r); }
                    }
                    None
                }
                Event::Window(window::Event::Resized(s)) => Some(Message::PopupResized(id, s)),
                _ => None,
            }));
        }
        if self.drag_mode.is_some() {
            subs.push(cosmic::iced::event::listen_raw(|ev, _, id| match ev {
                Event::Mouse(mouse::Event::CursorMoved { position }) => Some(Message::CursorMoved(id, position)),
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => Some(Message::EndResizeDrag),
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
                    Key::Named(Named::Backspace) if ign && !a && !l => Some(Message::KeyBackspaceFallback { word: c }),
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
            Message::PopupFocused(id) if self.popup == Some(id) && !self.customizer_open && self.action_menu.is_none() && !self.power_overflow_open => {
                return self.focus_search();
            }
            Message::PopupFocused(_) => {}
            Message::PopupResized(id, s) if self.popup == Some(id) => {
                if s.width.is_finite() && s.height.is_finite() && s.width >= 100.0 && s.height >= 100.0 {
                    let min_w = if self.drawer_enabled() { MIN_COMPACT_WIDTH_PX } else { MIN_POPUP_WIDTH_PX };
                    self.surface_width = (s.width.round() as u32).clamp(min_w, MAX_POPUP_WIDTH_PX);
                    self.surface_total_h = (s.height.round() as u32).clamp(MIN_POPUP_HEIGHT_PX, MAX_POPUP_HEIGHT_PX + AVATAR_OVERHANG_PX);
                    self.resize_in_flight = None;
                    self.last_drag_cursor = None;
                    if self.drawer_wait_surface && self.surface_width + 1 >= self.config.geometry().width { self.begin_drawer_sweep(); }
                    return self.sync_visible_blur(id);
                }
            }
            Message::PopupResized(..) => {}
            Message::PopupClosed(id) => if self.context_popup == Some(id) { self.context_popup = None; self.action_menu = None; self.sync_cursor_track(); }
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
                self.panel_height = panel_height_px(); self.follow_cosmic_accent = load_follow_cosmic_accent(); self.customizer_open = true; self.shortcut_editor = None; self.sync_cursor_track();
                if self.popup.is_some() { return Task::none(); }
                self.config = load_config(); self.shortcuts_gen = self.shortcuts_gen.wrapping_add(1); self.taskbar_pins = load_pinned_tasks(); self.refresh_browse(true);
                let (av, op) = (self.refresh_avatar(), self.open_popup(false)); return Task::batch([av, op]);
            }
            Message::LaunchCosmicSettings => { ui::spawn_settings(None); if self.popup.is_some() { return self.close_popup(); } }
            Message::OpenUserSettings => { ui::spawn_settings(Some("system")); return self.close_popup(); }
            Message::StartPopupResize => {
                let g = self.config.geometry(); let cw = if self.surface_width > 0 { self.surface_width } else { g.width } as f32;
                let pos = last_tracked_cursor_pos();
                let ri = if pos.x.is_finite() { (cw - pos.x).clamp(0.0, 24.0) } else { 8.0 };
                let local_y = pos.y;
                let ti = if local_y.is_finite() { local_y.clamp(0.0, g.overhang_px as f32 + 24.0) } else { g.overhang_px as f32 + 6.0 };
                self.action_menu = None; self.power_overflow_open = false;
                self.last_drag_cursor = Some(pos);
                self.drag_mode = Some(DragMode::PopupTopRight { right_inset: ri, top_inset: ti });
                self.sync_cursor_track();
                if let Some(id) = self.popup {
                    // Expand transparent pointer-capture headroom once while keeping blur + shadow
                    // tightly locked to the exact live menu rectangle (zero glass overhang).
                    let cw = (g.width + 120).min(MAX_POPUP_WIDTH_PX).max(self.surface_width);
                    let ch = (g.total_h + 120).min(MAX_POPUP_HEIGHT_PX + g.overhang_px).max(self.surface_total_h);
                    return Task::batch([self.sync_visible_blur(id), self.request_popup_surface_size(id, cw, ch)]);
                }
            }
            Message::StartSidebarResize => {
                let pos = last_tracked_cursor_pos();
                self.action_menu = None; self.power_overflow_open = false;
                self.drag_mode = Some(DragMode::SidebarDivider { start_x: if pos.x.is_finite() { pos.x } else { self.config.clamped_sidebar_width() as f32 }, start_sidebar_w: self.config.clamped_sidebar_width() });
                self.sync_cursor_track();
            }
            Message::EndResizeDrag => {
                let wp = self.is_dragging_popup();
                if self.drag_mode.take().is_some() {
                    self.last_drag_cursor = None; self.last_resize_sent = None; self.resize_in_flight = None; self.sync_cursor_track();
                    let _ = save_config(&self.config);
                    if wp && let Some(id) = self.popup {
                        if self.drawer_enabled() { return self.settle_surface(); }
                        return self.resize_live(id);
                    }
                }
            }
            Message::DrawerTick => return self.on_drawer_tick(),
            Message::BlurSyncTick => {}
            Message::DrawerSurfaceFallback(seq) => {
                if self.drawer_wait_surface && seq == self.drawer_seq { self.begin_drawer_sweep(); }
            }
            Message::DividerHover(h) => self.divider_hovered = h,
            Message::CornerGripHover(h) => self.corner_grip_hovered = h,
            Message::TogglePowerOverflow => { self.action_menu = None; self.power_overflow_open = self.config.power_rail_layout().has_overflow() && !self.power_overflow_open; self.power_overflow_selected = 0; self.sync_cursor_track(); }
            Message::ClosePowerOverflow => { self.power_overflow_open = false; self.sync_cursor_track(); return self.focus_search(); }
            Message::SearchChanged(q) => {
                if q == self.search_query { return Task::none(); }
                let cc = self.close_ctx(); self.power_overflow_open = false; self.pending_context_result = None; reset_tracked_hover_aim();
                self.search_query = q; self.search_seq = self.search_seq.wrapping_add(1); self.nav.reset_for_search();
                self.rebuild_local_search_cache();
                if self.search_query.trim().is_empty() {
                    self.search_results.clear(); self.search_icons.clear(); self.search_category_icons.clear(); self.search_pending = false; self.send_launcher(LauncherRequest::Interrupt);
                } else if !self.launcher_unavailable { self.search_pending = true; self.send_launcher(LauncherRequest::Search { seq: self.search_seq, query: self.search_query.clone() }); }
                self.sync_cursor_track();
                let dr = if self.drawer_enabled() { self.sync_drawer() } else { Task::none() };
                let sc = if self.scroll_y[2] > 0.0 && !self.drawer_wait_surface { self.scroll_results_top() } else { Task::none() };
                return Task::batch([cc, sc, dr]);
            }
            Message::SelectAllSearch => if self.popup.is_some() && !self.customizer_open && !self.search_query.is_empty() { let id = self.search_input_id.clone(); return Task::batch([widget::text_input::focus(id.clone()), widget::text_input::select_all(id)]); }
            Message::ClearSearch => {
                self.action_menu = None; self.power_overflow_open = false; self.pending_context_result = None; reset_tracked_hover_aim();
                self.search_query.clear(); self.cached_local_search_indices.clear();
                self.search_results.clear(); self.search_icons.clear(); self.search_category_icons.clear();
                self.search_pending = false; self.send_launcher(LauncherRequest::Interrupt); self.nav.reset_for_search();
                self.sync_cursor_track();
                let dr = if self.drawer_enabled() { self.sync_drawer() } else { Task::none() };
                return Task::batch([self.scroll_results_top(), self.focus_search(), dr]);
            }
            Message::KeyCharFallback(ch) => { self.action_menu = None; self.power_overflow_open = false; let n = format!("{}{ch}", self.search_query); return Task::batch([self.update(Message::SearchChanged(n)), self.focus_search()]); }
            Message::KeyBackspaceFallback { word } => {
                self.action_menu = None; self.power_overflow_open = false;
                if !self.search_query.is_empty() {
                    let n = pop_search_query(&self.search_query, word);
                    return Task::batch([self.update(Message::SearchChanged(n)), self.focus_search()]);
                }
                return self.focus_search();
            }
            Message::CursorMoved(id, pos) if self.popup == Some(id) => {
                if !pos.x.is_finite() || !pos.y.is_finite() { return Task::none(); }
                // cosmic-panel turns a popup pointer-leave into a synthetic motion at (0, ~surface bottom).
                // Feeding that into the corner math snaps the menu to its minimum size.
                // Outward expand drags legitimately move past surf_w or above y=0, so only reject
                // the synthetic bottom-left leave and impossible cursor teleports.
                if self.is_dragging_popup() {
                    let surf_h = if self.surface_total_h > 0 { self.surface_total_h } else { self.config.geometry().total_h };
                    let synthetic_leave = pos.x <= 1.0 && pos.y >= surf_h.saturating_sub(8) as f32;
                    let jumped = self.last_drag_cursor.is_some_and(|prev| (pos.x - prev.x).abs() > 280.0 || (pos.y - prev.y).abs() > 280.0);
                    if synthetic_leave || jumped { return Task::none(); }
                    self.last_drag_cursor = Some(pos);
                }
                match self.drag_mode {
                    Some(DragMode::PopupTopRight { right_inset, top_inset }) => {
                        let g = self.config.geometry(); let rh = if self.surface_total_h > 0 { self.surface_total_h } else { g.total_h };
                        let (raw_w, raw_h) = compute_top_right_resize(pos, rh, right_inset, top_inset, g.overhang_px, self.config.clamped_sidebar_width());
                        let max_w = if self.surface_width >= MIN_POPUP_WIDTH_PX { self.surface_width } else { MAX_POPUP_WIDTH_PX };
                        let max_h = rh.saturating_sub(g.overhang_px).max(MIN_POPUP_HEIGHT_PX);
                        let raw_w = if self.drawer_enabled() && !self.customizer_open && self.drawer_progress_now() < 0.999 {
                            let full = g.width;
                            let compact = compact_width_for(&g);
                            let shown = sweep_width(compact, full, self.drawer_progress_now());
                            raw_w.saturating_add(full.saturating_sub(shown))
                        } else { raw_w };
                        let min_w = min_popup_width_for_sidebar(self.config.clamped_sidebar_width());
                        let row_step = self.result_row_height().round().max(16.0) as u32;
                        let snap_w = (min_w + ((raw_w.saturating_sub(min_w) + 8) / 16) * 16).clamp(min_w, max_w.min(MAX_POPUP_WIDTH_PX));
                        let snap_h = (MIN_POPUP_HEIGHT_PX + ((raw_h.saturating_sub(MIN_POPUP_HEIGHT_PX) + row_step / 2) / row_step) * row_step).clamp(MIN_POPUP_HEIGHT_PX, max_h.min(MAX_POPUP_HEIGHT_PX));
                        let (nw, nh) = (snap_w, snap_h);
                        if (nw, nh) != (self.config.popup_width, self.config.popup_height) {
                            self.config.popup_width = nw; self.config.popup_height = nh;
                            self.sync_cursor_track();
                            let ng = self.config.geometry();
                            let bl = self.sync_visible_blur(id);
                            let near_edge = (ng.width + 40 > self.surface_width && self.surface_width < MAX_POPUP_WIDTH_PX)
                                || (ng.total_h + 40 > self.surface_total_h && self.surface_total_h < MAX_POPUP_HEIGHT_PX + ng.overhang_px);
                            let in_flight = self.resize_in_flight.is_some_and(|t| t.elapsed() < Duration::from_millis(120));
                            if near_edge && !in_flight {
                                let cw = (ng.width + 120).min(MAX_POPUP_WIDTH_PX).max(self.surface_width);
                                let ch = (ng.total_h + 120).min(MAX_POPUP_HEIGHT_PX + ng.overhang_px).max(self.surface_total_h);
                                return Task::batch([bl, self.request_popup_surface_size(id, cw, ch)]);
                            }
                            return bl;
                        }
                    }
                    Some(DragMode::SidebarDivider { start_x, start_sidebar_w }) => {
                        let nsw = compute_sidebar_resize(start_sidebar_w, start_x, pos.x, self.config.geometry().width);
                        if nsw != self.config.sidebar_width {
                            let prev_slots = self.config.power_rail_layout().focus_slot_count();
                            self.config.sidebar_width = nsw;
                            let layout = self.config.power_rail_layout();
                            if !layout.has_overflow() { self.power_overflow_open = false; }
                            if layout.focus_slot_count() != prev_slots { self.nav.clamp(self.nav_counts()); }
                            self.sync_cursor_track();
                        }
                    }
                    None => {}
                }
            }
            Message::CursorMoved(..) => {}
            Message::CategoryHovered(c) if self.drag_mode.is_none() && !self.search_active() && self.config.category_hover && self.action_menu.is_none() && !self.power_overflow_open => {
                let decision = cursor_track().lock().map_or(HoverDecision::SwitchNow(c), |mut g| g.hover_aim.on_category_entered(c, self.active_category));
                match decision {
                    HoverDecision::SwitchNow(c) => return self.select_cat(c),
                    HoverDecision::Defer { seq, .. } => return Task::perform(async { tokio::time::sleep(Duration::from_millis(DWELL_MS)).await }, move |_| cosmic::Action::App(Message::HoverAimDwell(seq))),
                    HoverDecision::Ignore => {}
                }
            }
            Message::CategoryHovered(_) => {}
            Message::HoverAimDwell(seq) if self.popup.is_some() && self.drag_mode.is_none() && !self.search_active() && self.config.category_hover => {
                let expired = cursor_track().lock().ok().and_then(|mut g| g.hover_aim.on_dwell_expired(seq));
                if let Some(c) = expired { return self.select_cat(c); }
            }
            Message::HoverAimDwell(_) => {}
            Message::CategorySelected(c) if !self.search_active() => { reset_tracked_hover_aim(); return self.on_category_clicked(c); }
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
                if !sa && self.drawer_enabled() {
                    let toward_results = matches!(dir, KeyNavDir::Right | KeyNavDir::TabNext);
                    let away_from_results = matches!(dir, KeyNavDir::Left | KeyNavDir::TabPrev);
                    if toward_results && !self.drawer_open && self.nav.column == FocusColumn::Results {
                        // Moving right out of the categories reveals the third column.
                        self.drawer_open = true; tasks.push(self.sync_drawer());
                    } else if away_from_results && self.drawer_open && self.nav.column != FocusColumn::Results {
                        // Moving left out of the results folds it back.
                        self.drawer_open = false; tasks.push(self.sync_drawer());
                    }
                }
                if !sa && self.nav.column == FocusColumn::Categories && let Some(id) = self.categories.get(self.nav.category_idx).map(|e| e.id) && id != self.active_category {
                    self.active_category = id; self.rebuild_browse_cache(); self.nav.result_idx = 0; tasks.push(self.scroll_results_top());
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
                    } else if let Some(&ci) = self.cached_local_search_indices.get(i) && let Some(it) = self.catalog.apps.get(ci).cloned() {
                        if mode == ActivateMod::ContextMenu { return self.open_ctx(self.app_menu(&it, None), last_tracked_cursor_pos()); }
                        return self.launch_entry(it.entry, gpu, None);
                    }
                    return Task::none();
                }
                match self.nav.column {
                    FocusColumn::Sidebar => {
                        let slen = self.resolved_shortcuts.len();
                        if self.nav.sidebar_idx < slen {
                            if mode == ActivateMod::ContextMenu {
                                if let Some(m) = self.shortcut_context_menu(self.nav.sidebar_idx) { return self.open_ctx(m, last_tracked_cursor_pos()); }
                            } else { return self.activate_shortcut(self.nav.sidebar_idx, gpu); }
                        } else if let Some(&(fi, ci)) = self.cached_favorite_indices.get(self.nav.sidebar_idx - slen) && let Some(a) = self.catalog.apps.get(ci).cloned() {
                            return if mode == ActivateMod::ContextMenu { self.open_ctx(self.app_menu(&a, Some(fi)), last_tracked_cursor_pos()) } else { self.launch_entry(a.entry, gpu, None) };
                        }
                    }
                    FocusColumn::Categories => if let Some(id) = self.categories.get(self.nav.category_idx).map(|e| e.id) {
                        let sc = if self.drawer_enabled() && !self.drawer_open { self.drawer_open = true; let s = self.select_cat(id); Task::batch([s, self.sync_drawer()]) } else { self.select_cat(id) };
                        if self.nav_counts().results > 0 { self.nav.column = FocusColumn::Results; }
                        return sc;
                    }
                    FocusColumn::Results => if self.active_category == CategoryId::RecentFiles {
                        if self.nav.result_idx == self.recent_files.len() && !self.recent_files.is_empty() { return self.update(Message::ClearRecentFiles); }
                        if let Some(f) = self.recent_files.get(self.nav.result_idx).cloned() {
                            if mode == ActivateMod::ContextMenu { self.action_menu = Some(Self::recent_menu(f.name, f.uri)); self.sync_cursor_track(); return Task::none(); }
                            xdg_open(f.uri); return self.close_popup();
                        }
                    } else if let Some(&ci) = self.cached_browse_indices.get(self.nav.result_idx) && let Some(it) = self.catalog.apps.get(ci).cloned() {
                        return if mode == ActivateMod::ContextMenu { self.open_ctx(self.app_menu(&it, None), last_tracked_cursor_pos()) } else { self.launch_entry(it.entry, gpu, None) };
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
            Message::ActivateShortcut(i) => return self.activate_shortcut(i, GpuPreference::Default),
            Message::OpenShortcutContext(i) => if let Some(m) = self.shortcut_context_menu(i) { return self.open_ctx(m, last_tracked_cursor_pos()); }
            Message::OpenRecentFile(u) => { xdg_open(u); return self.close_popup(); }
            Message::ClearRecentFiles => { if clear_recent_files().is_ok() { self.recent_files.clear(); self.recent_file_icons.clear(); self.nav.clamp(self.nav_counts()); } return self.focus_search(); }
            Message::ActivateSearchResult(i) => if !self.launcher_unavailable { if let Some(it) = self.search_results.get(i) { self.send_launcher(LauncherRequest::Activate(it.id)); } } else if let Some(&ci) = self.cached_local_search_indices.get(i) && let Some(it) = self.catalog.apps.get(ci).cloned() { return self.launch_entry(it.entry, GpuPreference::Default, None); }
            Message::OpenAppContext(id) => if let Some(a) = self.catalog.find_by_id(&id).cloned() { return self.open_ctx(self.app_menu(&a, None), last_tracked_cursor_pos()); }
            Message::OpenFavoriteContext(fi, id) => if let Some(a) = self.catalog.find_by_id(&id).cloned() { return self.open_ctx(self.app_menu(&a, Some(fi)), last_tracked_cursor_pos()); }
            Message::OpenRecentFileContext(u) => { let t = self.recent_files.iter().find(|f| f.uri == u).map_or_else(|| "Recent File".into(), |f| f.name.clone()); return self.open_ctx(Self::recent_menu(t, u), last_tracked_cursor_pos()); }
            Message::RequestSearchContext(i) => if let Some(it) = self.search_results.get(i).cloned() {
                if it.window.is_none() && let Some(a) = self.catalog.find_by_name(&it.name).cloned() { return self.open_ctx(self.app_menu(&a, None), last_tracked_cursor_pos()); }
                self.pending_context_result = Some(it.clone()); self.send_launcher(LauncherRequest::Context(it.id));
            }
            Message::ExecuteActionMenuItem(i) => return self.exec_menu(i),
            Message::CloseActionMenu => return Task::batch([self.close_ctx(), self.focus_search()]),
            Message::Power(a) => { trigger_power_action(a); return self.close_popup(); }
            Message::ToggleCustomizer => {
                self.action_menu = None; self.power_overflow_open = false; self.shortcut_editor = None;
                self.customizer_open = !self.customizer_open; self.sync_cursor_track();
                if self.customizer_open { self.tasks_config = load_tasks_config(); self.panel_height = panel_height_px(); }
                if self.drawer_enabled() {
                    // Settings always use the full width; grow the surface once before showing them.
                    let g = self.config.geometry();
                    let grow = if self.customizer_open && let Some(id) = self.popup { self.request_popup_surface_size(id, g.width, g.total_h) } else { Task::none() };
                    self.drawer_progress = if self.drawer_revealed_target() { 1.0 } else { 0.0 };
                    self.drawer_to = self.drawer_progress; self.drawer_started = None; self.drawer_wait_surface = false;
                    let st = self.settle_surface();
                    let f = if self.customizer_open { Task::none() } else { self.focus_search() };
                    return Task::batch([grow, st, f]);
                }
                if !self.customizer_open { return self.focus_search(); }
            }
            Message::Setting(sc) => return self.apply_setting(sc),
            Message::Shortcut(sa) => return self.apply_shortcut_action(sa),
            Message::PanelHeightChanged(h) => { self.panel_height = h; self.sync_bleed_cfg(); }
            Message::AvatarLoaded(l) => self.avatar.apply_loaded(l),
            Message::BackgroundRefreshDone(s) => {
                self.refresh_in_flight = false; self.last_refresh_at = Some(Instant::now());
                self.catalog = s.catalog; self.known_app_ids = s.known_app_ids; self.categories = s.categories;
                if !self.categories.iter().any(|c| c.id == self.active_category) { self.active_category = CategoryId::All; }
                if s.shortcuts_gen == self.shortcuts_gen { self.resolved_shortcuts = s.resolved_shortcuts; self.shortcut_icons = s.shortcut_icons; } else { self.rebuild_shortcuts(); }
                self.recent_files = s.recent_files; self.recent_file_icons = s.recent_file_icons;
                self.rebuild_favorites_cache(); self.rebuild_browse_cache(); self.rebuild_local_search_cache();
                self.taskbar_pins = s.taskbar_pins; self.tasks_config = s.tasks_config; self.follow_cosmic_accent = s.follow_cosmic_accent;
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
                    Response::Fill(t) if self.popup.is_some() && self.search_active() => { self.search_query = t.clone(); self.rebuild_local_search_cache(); self.sync_cursor_track(); self.search_seq = self.search_seq.wrapping_add(1); self.search_pending = true; self.send_launcher(LauncherRequest::Search { seq: self.search_seq, query: t }); return self.focus_search(); }
                    Response::DesktopEntry { path, gpu_preference, action_name } => return match cosmic::desktop::load_desktop_file(&self.locales, path.clone()).or_else(|| self.catalog.find_by_path(&path).map(|a| a.entry.clone())) { Some(e) => self.launch_entry(e, gpu_preference, action_name), None => self.close_popup() },
                    Response::Context { id, options } if self.popup.is_some() && self.search_active() => if let Some(res) = self.pending_context_result.take().filter(|r| r.id == id) {
                        let mut items: Vec<_> = options.into_iter().map(|o| ActionMenuItem::new(o.name, ActionMenuAction::LauncherContext { result_id: id, context_id: o.id })).collect();
                        let title = if res.window.is_some() { res.description } else { res.name.clone() };
                        if res.window.is_none() && let Some(a) = self.catalog.find_by_name(&res.name) { self.add_pin_items(&mut items, &a.id); }
                        if !items.is_empty() { return self.open_ctx(ActionMenu { title, items, selected: 0 }, last_tracked_cursor_pos()); }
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn pop_search_query_handles_single_char_utf8_and_word_delete() {
        assert_eq!(pop_search_query("", false), "");
        assert_eq!(pop_search_query("fire", false), "fir");
        assert_eq!(pop_search_query("café", false), "caf");
        assert_eq!(pop_search_query("hello world", true), "hello ");
        assert_eq!(pop_search_query("hello   ", true), "");
        assert_eq!(pop_search_query("foo/bar", true), "foo/");
        assert_eq!(pop_search_query("foo/", true), "");
        assert_eq!(pop_search_query("a/b/", true), "a/");
        assert_eq!(pop_search_query("/", true), "");
    }
}
