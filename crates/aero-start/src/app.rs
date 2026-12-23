// SPDX-License-Identifier: GPL-3.0-only

use std::any::TypeId;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use aero_common::config::load_follow_cosmic_accent;
use aero_common::context_menu::{context_menu_item, win7_context_menu};
use aero_common::dwm::system_accent_rgb;
use aero_common::panel::{
    AERO_START_CONFIG_ID, PanelMetrics, SMALL_PANEL_HEIGHT, STANDARD_PANEL_HEIGHT,
    panel_height_px, panel_size_subscription, set_small_icons_mode,
};
use aero_common::pins::{is_pinned_task, load_pinned_tasks, toggle_pinned_task};
use aero_common::tasks_config::{CombineMode, TasksConfig, load_tasks_config, save_tasks_config};
use cosmic::cctk::sctk::reexports::calloop;
use cosmic::applet::cosmic_panel_config::PanelAnchor;
use cosmic::cctk::sctk::reexports::protocols::xdg::shell::client::xdg_positioner::{
    Anchor, ConstraintAdjustment, Gravity,
};
use cosmic::cosmic_config::{self, CosmicConfigEntry};
use cosmic::desktop::fde;
use cosmic::iced::event::Status as EventStatus;
use cosmic::iced::futures::SinkExt;
use cosmic::iced::keyboard::{self, Key, key::Named};
use cosmic::iced::platform_specific::runtime::wayland::CornerRadius;
use cosmic::iced::platform_specific::shell::commands::activation::request_token;
use cosmic::iced::platform_specific::shell::commands::blur as wayland_blur;
use cosmic::iced::platform_specific::runtime::wayland::popup::{SctkPopupSettings, SctkPositioner};
use cosmic::iced::platform_specific::shell::commands::popup as wayland_popup;
use cosmic::iced::widget::operation;
use cosmic::iced::widget::scrollable::AbsoluteOffset;
use cosmic::iced::{Event, Limits, Point, Rectangle, Size, Subscription, mouse, stream, window};
use cosmic::surface;
use cosmic::widget::{self, mouse_area};
use cosmic::{Application, Element, Task, app};
use pop_launcher::{GpuPreference, Response, SearchResult};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::net::UnixListener;
use tokio::sync::mpsc;

use crate::avatar::{
    AVATAR_OVERHANG_PX, AvatarState, StampedAvatar, load_user_avatar_stamped,
    query_dbus_accounts_icon,
};
use crate::catalog::{AppItem, Catalog, CategoryEntry, CategoryId};
use crate::config::{
    MAX_POPUP_HEIGHT_PX, MAX_POPUP_WIDTH_PX, MIN_POPUP_HEIGHT_PX, MIN_POPUP_WIDTH_PX,
    MenuSizePreset, PlaceToggle, PowerRailAction, SearchPosition, StartConfig,
    compute_sidebar_resize, compute_top_right_resize, load_config, save_config,
};
use crate::hover_aim::{DWELL_MS, HoverAim, HoverDecision};
use crate::launch::{
    LaunchEnv, LaunchRequest, gpu_context_labels, init_launch_env, spawn_desktop_entry,
    spawn_detached, xdg_open,
};
use crate::launcher::{LauncherEvent, LauncherRequest};
use crate::nav::{
    CATEGORY_ROW_H, FocusColumn, NavCounts, NavState, PAGE_STEP, RESULT_ROW_H_COMPACT,
    RESULT_ROW_H_COMPACT_LIST, RESULT_ROW_H_DESC, compute_scroll_offset,
};
use crate::orb::{ORB_CLOSE_GRACE_MS, OrbState};
use crate::orb_bleed::{BleedAnchor, BleedGeometry, OrbBleedCommand, OrbBleedEvent};
use crate::places::{PlaceItem, load_places};
use crate::power::{PowerAction, trigger_power_action};
use crate::recent_files::{
    RecentFile, clear_recent_files, load_recent_files, show_in_file_manager,
};
use crate::theme::{CornerGlowSprites, load_corner_glow_sprites};
use crate::view::{view_context_menu_popup, view_start_menu};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivateMod {
    Normal,
    NonDefaultGpu,
    ContextMenu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyNavDir {
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Home,
    End,
    TabNext,
    TabPrev,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollPane {
    Sidebar,
    Categories,
    Results,
}

#[derive(Debug, Clone, Copy)]
enum DragMode {
    PopupTopRight {
        right_inset: f32,
        top_inset: f32,
    },
    SidebarDivider {
        start_x: f32,
        start_sidebar_w: u32,
    },
}

#[derive(Debug, Clone)]
pub enum ActionMenuAction {
    LaunchCatalog {
        id: String,
        gpu: GpuPreference,
        action: Option<String>,
    },
    LauncherContext {
        result_id: u32,
        context_id: u32,
    },
    ToggleFavorite(String),
    MoveFavorite(usize, isize),
    ToggleTaskbarPin(String),
    OpenPlace(PathBuf),
    OpenRecentFile(String),
    OpenRecentFileFolder(String),
    ClearRecentFiles,
}

#[derive(Debug, Clone)]
pub struct ActionMenuItem {
    pub label: String,
    pub action: ActionMenuAction,
}

#[derive(Debug, Clone)]
pub struct ActionMenu {
    pub title: String,
    pub items: Vec<ActionMenuItem>,
    pub selected: usize,
}

#[derive(Debug, Clone)]
pub struct BackgroundRefreshSnapshot {
    pub catalog: Catalog,
    pub known_app_ids: HashSet<String>,
    pub categories: Vec<CategoryEntry>,
    pub places: Vec<PlaceItem>,
    pub recent_files: Vec<RecentFile>,
    pub taskbar_pins: Vec<String>,
    pub tasks_config: TasksConfig,
    pub panel_height: u32,
    pub follow_cosmic_accent: bool,
}

#[derive(Debug, Clone)]
pub enum Message {
    Noop,
    ToggleMenu,
    ToggleMenuFromIpc,
    OrbHover(bool),
    OrbHoverTick,
    OrbBleedEvent(OrbBleedEvent),
    WindowEvent(window::Id, bool),
    PopupFocused(window::Id),
    PopupResized(window::Id, Size),
    PopupClosed(window::Id),
    OrbCloseGraceExpired(u64),
    SearchChanged(String),
    ClearSearch,
    SelectAllSearch,
    KeyNav(KeyNavDir),
    KeyActivate(ActivateMod),
    QuickLaunch(usize),
    KeyCharFallback(String),
    CursorMoved(window::Id, Point),
    StartPopupResize,
    StartSidebarResize,
    EndResizeDrag,
    DividerHover(bool),
    CornerGripHover(bool),
    TogglePowerOverflow,
    ClosePowerOverflow,
    CategoryHovered(CategoryId),
    CategorySelected(CategoryId),
    HoverAimDwell(u64),
    ScrollChanged(ScrollPane, f32, f32),
    LaunchCatalogApp {
        id: String,
        gpu: GpuPreference,
        action: Option<String>,
    },
    OpenPlace(PathBuf),
    OpenRecentFile(String),
    ClearRecentFiles,
    ActivateSearchResult(usize),
    OpenAppContext(String),
    OpenFavoriteContext(usize, String),
    OpenPlaceContext(PathBuf),
    OpenRecentFileContext(String),
    RequestSearchContext(usize),
    ExecuteActionMenuItem(usize),
    CloseActionMenu,
    OpenUserSettings,
    RemoteOpenSettings(u64),
    OpenSettingsMenu,
    OpenSettingsMenuNow,
    LaunchCosmicSettings,
    Power(PowerAction),
    ToggleCustomizer,
    SetSmallIcons(bool),
    SetCombineMode(CombineMode),
    SetSizePreset(MenuSizePreset),
    SetSearchPosition(SearchPosition),
    ToggleCategoryHover,
    ToggleShowDescriptions,
    ToggleShowRecentFiles,
    ToggleAvatarOverhang,
    ToggleCompactRightList,
    TogglePlace(PlaceToggle),
    ResetStartDefaults,
    PanelHeightChanged(u32),
    AvatarLoaded(Option<StampedAvatar>),
    BackgroundRefreshDone(Box<BackgroundRefreshSnapshot>),
    LaunchEnvReady(LaunchEnv),
    LaunchWithToken {
        req: LaunchRequest,
        token: Option<String>,
    },
    LauncherEvent(LauncherEvent),
    Surface(surface::Action<Message>),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct StartSettingsTriggerWatch {
    nonce: u64,
}

impl CosmicConfigEntry for StartSettingsTriggerWatch {
    const VERSION: u64 = 1;
    fn write_entry(&self, _config: &cosmic_config::Config) -> Result<(), cosmic_config::Error> {
        Ok(())
    }
    fn get_entry(
        config: &cosmic_config::Config,
    ) -> Result<Self, (Vec<cosmic_config::Error>, Self)> {
        use cosmic_config::ConfigGet;
        let nonce = config.get::<u64>("open_settings_nonce").unwrap_or(0);
        Ok(Self { nonce })
    }
    fn update_keys<T: AsRef<str>>(
        &mut self,
        config: &cosmic_config::Config,
        keys: &[T],
    ) -> (Vec<cosmic_config::Error>, Vec<&'static str>) {
        use cosmic_config::ConfigGet;
        if keys.iter().any(|k| k.as_ref() == "open_settings_nonce") {
            self.nonce = config.get::<u64>("open_settings_nonce").unwrap_or(0);
            (Vec::new(), vec!["open_settings_nonce"])
        } else {
            (Vec::new(), Vec::new())
        }
    }
}

struct ToggleIpcSubId;

fn toggle_ipc_subscription() -> Subscription<Message> {
    Subscription::run_with(TypeId::of::<ToggleIpcSubId>(), |_| {
        stream::channel(
            4,
            |mut output: cosmic::iced::futures::channel::mpsc::Sender<Message>| async move {
                let Some(sock_path) = crate::toggle_socket_path() else {
                    return;
                };
                let _ = std::fs::remove_file(&sock_path);
                let listener = match UnixListener::bind(&sock_path) {
                    Ok(l) => l,
                    Err(err) => {
                        tracing::warn!(path = %sock_path.display(), %err, "Failed to bind aero-start --toggle IPC socket");
                        return;
                    }
                };
                loop {
                    match listener.accept().await {
                        Ok((stream, _)) => {
                            let mut reader = BufReader::new(stream);
                            let mut line = String::new();
                            let read_res = tokio::time::timeout(
                                Duration::from_millis(50),
                                reader.read_line(&mut line),
                            )
                            .await;
                            if let Ok(Ok(_)) = read_res
                                && line.trim() == "toggle"
                                && output.send(Message::ToggleMenuFromIpc).await.is_err()
                            {
                                break;
                            }
                        }
                        Err(err) => {
                            tracing::warn!(%err, "aero-start IPC accept error");
                            tokio::time::sleep(Duration::from_millis(100)).await;
                        }
                    }
                }
            },
        )
    })
}

pub struct AeroStart {
    core: cosmic::app::Core,
    locales: Arc<[String]>,
    known_app_ids: HashSet<String>,
    user_name: String,
    pub catalog: Catalog,
    pub categories: Vec<CategoryEntry>,
    pub active_category: CategoryId,
    pub places: Vec<PlaceItem>,
    pub recent_files: Vec<RecentFile>,
    pub config: StartConfig,
    pub taskbar_pins: Vec<String>,
    pub orb: OrbState,
    orb_bleed_tx: Option<calloop::channel::Sender<OrbBleedCommand>>,
    pub avatar: AvatarState,
    pub corner_glow: CornerGlowSprites,
    pub popup: Option<window::Id>,
    pub context_popup: Option<window::Id>,
    surface_width: u32,
    surface_total_h: u32,
    last_cursor_pos: Point,
    drag_mode: Option<DragMode>,
    pub divider_hovered: bool,
    pub corner_grip_hovered: bool,
    pub power_overflow_open: bool,
    pub power_overflow_selected: usize,
    pub search_query: String,
    pub search_input_id: cosmic::widget::Id,
    pub sidebar_scroll_id: cosmic::widget::Id,
    pub categories_scroll_id: cosmic::widget::Id,
    pub results_scroll_id: cosmic::widget::Id,
    sidebar_scroll_y: f32,
    sidebar_viewport_h: f32,
    categories_scroll_y: f32,
    categories_viewport_h: f32,
    results_scroll_y: f32,
    results_viewport_h: f32,
    pub nav: NavState,
    hover_aim: HoverAim,
    launcher_tx: Option<mpsc::UnboundedSender<LauncherRequest>>,
    pub launcher_unavailable: bool,
    pub search_pending: bool,
    search_seq: u64,
    search_focused_once: bool,
    last_resize_sent: Option<Instant>,
    last_refresh_at: Option<Instant>,
    refresh_in_flight: bool,
    pub search_results: Vec<SearchResult>,
    pub search_icons: Vec<Option<widget::icon::Handle>>,
    pub search_category_icons: Vec<Option<widget::icon::Handle>>,
    pending_context_result: Option<SearchResult>,
    pub action_menu: Option<ActionMenu>,
    launch_env: LaunchEnv,
    pub customizer_open: bool,
    pub panel_height: u32,
    pub tasks_config: TasksConfig,
    pub is_dark: bool,
    pub system_accent_rgb: [f32; 3],
    pub follow_cosmic_accent: bool,
    last_settings_nonce: u64,
}

impl AeroStart {
    pub fn search_active(&self) -> bool {
        !self.search_query.trim().is_empty()
    }

    pub fn user_display_name(&self) -> &str {
        &self.user_name
    }

    pub fn bleed_anchor(&self) -> BleedAnchor {
        match self.core.applet.anchor {
            PanelAnchor::Bottom => BleedAnchor::Bottom,
            PanelAnchor::Top => BleedAnchor::Top,
            PanelAnchor::Left | PanelAnchor::Right => BleedAnchor::None,
        }
    }

    fn sync_orb_bleed_config(&mut self) {
        let pm = PanelMetrics::for_height(self.panel_height);
        let anchor = self.bleed_anchor();
        let sprites = self.orb.ensure_slices(&pm, anchor);
        let geometry = BleedGeometry {
            bar_h: pm.bar_h.round() as u32,
            slot_w: pm.start_slot_w.round() as u32,
            bleed_h: pm.orb_bleed_px().round() as u32,
            anchor,
        };
        if let Some(tx) = &self.orb_bleed_tx {
            let _ = tx.send(OrbBleedCommand::Configure { geometry, sprites });
            let _ = tx.send(OrbBleedCommand::Render {
                popup_open: self.popup.is_some(),
                hover_progress: self.orb.hover_progress,
            });
        }
    }

    fn sync_orb_bleed_render(&self) {
        if let Some(tx) = &self.orb_bleed_tx {
            let _ = tx.send(OrbBleedCommand::Render {
                popup_open: self.popup.is_some(),
                hover_progress: self.orb.hover_progress,
            });
        }
    }

    pub fn is_dragging_popup(&self) -> bool {
        matches!(self.drag_mode, Some(DragMode::PopupTopRight { .. }))
    }

    pub fn is_dragging_sidebar(&self) -> bool {
        matches!(self.drag_mode, Some(DragMode::SidebarDivider { .. }))
    }

    pub fn gpus_slice(&self) -> &[cosmic_launch::gpu::Descriptor] {
        self.launch_env.gpus.as_deref().unwrap_or_default()
    }

    pub fn is_pinned_to_taskbar(&self, app_id: &str) -> bool {
        is_pinned_task(&self.taskbar_pins, app_id)
    }

    pub fn result_row_height(&self) -> f32 {
        if self.config.compact_right_list {
            RESULT_ROW_H_COMPACT_LIST
        } else if self.config.show_descriptions {
            RESULT_ROW_H_DESC
        } else {
            RESULT_ROW_H_COMPACT
        }
    }

    pub fn resolved_favorites(&self) -> Vec<(usize, &AppItem)> {
        let mut out = Vec::new();
        for (idx, fav_id) in self.config.favorite_apps.iter().enumerate() {
            if let Some(found) = self.catalog.find_by_id(fav_id)
                && !out
                    .iter()
                    .any(|(_, existing): &(usize, &AppItem)| existing.id == found.id)
            {
                out.push((idx, found));
            }
        }
        out
    }

    pub fn visible_browse_apps(&self) -> Vec<&AppItem> {
        self.catalog
            .apps_for_category(self.active_category, &self.config.recent_ids)
    }

    pub fn visible_local_search_apps(&self) -> Vec<&AppItem> {
        self.catalog.search_local(&self.search_query)
    }

    fn nav_counts(&self) -> NavCounts {
        let sidebar = self.places.len() + self.resolved_favorites().len();
        let categories = if self.search_active() {
            0
        } else {
            self.categories.len()
        };
        let results = if self.search_active() {
            if !self.launcher_unavailable {
                self.search_results.len()
            } else {
                self.visible_local_search_apps().len()
            }
        } else if self.active_category == CategoryId::RecentFiles {
            if self.recent_files.is_empty() {
                0
            } else {
                self.recent_files.len() + 1
            }
        } else {
            self.visible_browse_apps().len()
        };
        NavCounts {
            sidebar,
            categories,
            results,
            power_rail: self.config.power_rail_layout().focus_slot_count(),
        }
    }

    fn send_launcher(&self, req: LauncherRequest) {
        if let Some(tx) = &self.launcher_tx {
            let _ = tx.send(req);
        }
    }

    fn refresh_browse_data(&mut self, mark_new: bool) {
        self.catalog = Catalog::scan(&self.locales, &mut self.known_app_ids, mark_new);
        self.categories = self.catalog.categories(self.config.show_recent_files);
        if !self.categories.iter().any(|c| c.id == self.active_category) {
            self.active_category = CategoryId::All;
        }
        self.places = load_places(&self.config.places);
        self.recent_files = if self.config.show_recent_files {
            load_recent_files()
        } else {
            Vec::new()
        };
        self.nav.clamp(self.nav_counts());
    }

    fn refresh_avatar_task(&mut self) -> app::Task<Message> {
        self.avatar.refresh_sync();
        let Some(user) = std::env::var("USER").ok() else {
            return Task::none();
        };
        let prev_stamp = self.avatar.stamp.clone();
        Task::perform(
            async move {
                let dbus_icon = query_dbus_accounts_icon(user).await;
                load_user_avatar_stamped(dbus_icon, prev_stamp.as_ref())
            },
            |res| cosmic::Action::App(Message::AvatarLoaded(res)),
        )
    }

    fn focus_search_task(&self) -> app::Task<Message> {
        let id = self.search_input_id.clone();
        Task::batch([
            widget::text_input::focus(id.clone()),
            widget::text_input::move_cursor_to_end(id),
        ])
    }

    fn scroll_reset_all_task(&mut self) -> app::Task<Message> {
        self.sidebar_scroll_y = 0.0;
        self.categories_scroll_y = 0.0;
        self.results_scroll_y = 0.0;
        let zero = AbsoluteOffset {
            x: None,
            y: Some(0.0),
        };
        Task::batch([
            operation::scroll_to(self.sidebar_scroll_id.clone(), zero),
            operation::scroll_to(self.categories_scroll_id.clone(), zero),
            operation::scroll_to(self.results_scroll_id.clone(), zero),
        ])
    }

    fn scroll_results_to_top(&mut self) -> app::Task<Message> {
        self.results_scroll_y = 0.0;
        operation::scroll_to(
            self.results_scroll_id.clone(),
            AbsoluteOffset {
                x: None,
                y: Some(0.0),
            },
        )
    }

    fn scroll_active_into_view(&mut self) -> app::Task<Message> {
        let geom = self.config.geometry();
        let counts = self.nav_counts();
        match self.nav.column {
            FocusColumn::Sidebar => {
                let item_h = self.config.sidebar_metrics().row_height_px + 2.0;
                let item_top = self.nav.sidebar_idx as f32 * item_h + 2.0;
                let content_h = counts.sidebar as f32 * item_h + 16.0;
                let vp_h = if self.sidebar_viewport_h > 10.0 {
                    self.sidebar_viewport_h
                } else {
                    (geom.main_glass_h as f32 - 120.0).max(160.0)
                };
                if let Some(target_y) =
                    compute_scroll_offset(self.sidebar_scroll_y, vp_h, item_top, item_h, content_h)
                {
                    self.sidebar_scroll_y = target_y;
                    return operation::scroll_to(
                        self.sidebar_scroll_id.clone(),
                        AbsoluteOffset {
                            x: None,
                            y: Some(target_y),
                        },
                    );
                }
            }
            FocusColumn::Categories => {
                let item_h = CATEGORY_ROW_H + 1.0;
                let item_top = self.nav.category_idx as f32 * item_h + 5.0;
                let content_h = counts.categories as f32 * item_h + 24.0;
                let vp_h = if self.categories_viewport_h > 10.0 {
                    self.categories_viewport_h
                } else {
                    geom.list_viewport_h
                };
                if let Some(target_y) = compute_scroll_offset(
                    self.categories_scroll_y,
                    vp_h,
                    item_top,
                    item_h,
                    content_h,
                ) {
                    self.categories_scroll_y = target_y;
                    return operation::scroll_to(
                        self.categories_scroll_id.clone(),
                        AbsoluteOffset {
                            x: None,
                            y: Some(target_y),
                        },
                    );
                }
            }
            FocusColumn::Results => {
                let item_h = self.result_row_height() + 1.0;
                let item_top = self.nav.result_idx as f32 * item_h + 5.0;
                let content_h = counts.results as f32 * item_h + 10.0;
                let vp_h = if self.results_viewport_h > 10.0 {
                    self.results_viewport_h
                } else {
                    geom.list_viewport_h
                };
                if let Some(target_y) =
                    compute_scroll_offset(self.results_scroll_y, vp_h, item_top, item_h, content_h)
                {
                    self.results_scroll_y = target_y;
                    return operation::scroll_to(
                        self.results_scroll_id.clone(),
                        AbsoluteOffset {
                            x: None,
                            y: Some(target_y),
                        },
                    );
                }
            }
            FocusColumn::PowerRail => {}
        }
        Task::none()
    }

    fn select_category(&mut self, cat: CategoryId) -> app::Task<Message> {
        self.active_category = cat;
        if let Some(pos) = self.categories.iter().position(|e| e.id == cat) {
            self.nav.category_idx = pos;
        }
        self.nav.result_idx = 0;
        self.action_menu = None;
        self.power_overflow_open = false;
        self.scroll_results_to_top()
    }

    fn trigger_power_rail_action(&mut self, action: PowerRailAction) -> app::Task<Message> {
        self.power_overflow_open = false;
        match action {
            PowerRailAction::Lock => self.update(Message::Power(PowerAction::Lock)),
            PowerRailAction::Suspend => self.update(Message::Power(PowerAction::Suspend)),
            PowerRailAction::Reboot => self.update(Message::Power(PowerAction::Reboot)),
            PowerRailAction::LogOff => self.update(Message::Power(PowerAction::LogOff)),
            PowerRailAction::PowerOff => self.update(Message::Power(PowerAction::PowerOff)),
            PowerRailAction::Settings => self.update(Message::ToggleCustomizer),
        }
    }

    fn launch_desktop_entry_task(
        &mut self,
        entry: cosmic::desktop::DesktopEntryData,
        gpu_preference: GpuPreference,
        action_name: Option<String>,
    ) -> app::Task<Message> {
        let app_id = entry.id.clone();
        self.config.record_recent(&app_id);
        let _ = save_config(&self.config);
        self.catalog.mark_launched(&app_id, &mut self.known_app_ids);

        let popup_id = self.popup;
        let req = LaunchRequest {
            entry: Arc::new(entry),
            action_name,
            gpu_preference,
        };
        let token_task =
            request_token(Some(String::from(Self::APP_ID)), popup_id).map(move |token| {
                cosmic::Action::App(Message::LaunchWithToken {
                    req: req.clone(),
                    token,
                })
            });
        let close_task = self.close_popup();
        Task::batch([token_task, close_task])
    }

    fn build_app_action_menu(&self, item: &AppItem, fav_idx: Option<usize>) -> ActionMenu {
        let mut items = vec![ActionMenuItem {
            label: "Open".to_string(),
            action: ActionMenuAction::LaunchCatalog {
                id: item.id.clone(),
                gpu: GpuPreference::Default,
                action: None,
            },
        }];
        for (gpu_idx, gpu_label) in gpu_context_labels(self.gpus_slice(), item.entry.prefers_dgpu) {
            items.push(ActionMenuItem {
                label: gpu_label,
                action: ActionMenuAction::LaunchCatalog {
                    id: item.id.clone(),
                    gpu: GpuPreference::SpecificIdx(gpu_idx as u32),
                    action: None,
                },
            });
        }
        for act in &item.entry.desktop_actions {
            items.push(ActionMenuItem {
                label: act.name.clone(),
                action: ActionMenuAction::LaunchCatalog {
                    id: item.id.clone(),
                    gpu: GpuPreference::Default,
                    action: Some(act.name.clone()),
                },
            });
        }
        if let Some(idx) = fav_idx {
            if idx > 0 {
                items.push(ActionMenuItem {
                    label: "Move Up".to_string(),
                    action: ActionMenuAction::MoveFavorite(idx, -1),
                });
            }
            if idx + 1 < self.config.favorite_apps.len() {
                items.push(ActionMenuItem {
                    label: "Move Down".to_string(),
                    action: ActionMenuAction::MoveFavorite(idx, 1),
                });
            }
        }
        let is_fav = self.config.is_favorite(&item.id);
        items.push(ActionMenuItem {
            label: if is_fav {
                "Remove from Start Favorites".to_string()
            } else {
                "Pin to Start Favorites".to_string()
            },
            action: ActionMenuAction::ToggleFavorite(item.id.clone()),
        });
        let task_pinned = self.is_pinned_to_taskbar(&item.id);
        items.push(ActionMenuItem {
            label: if task_pinned {
                "Unpin from Taskbar".to_string()
            } else {
                "Pin to Taskbar".to_string()
            },
            action: ActionMenuAction::ToggleTaskbarPin(item.id.clone()),
        });
        ActionMenu {
            title: item.name.clone(),
            items,
            selected: 0,
        }
    }

    fn close_context_popup(&mut self) -> app::Task<Message> {
        self.action_menu = None;
        if let Some(ctx_id) = self.context_popup.take() {
            surface::surface_task(surface::action::destroy_popup(ctx_id))
        } else {
            Task::none()
        }
    }

    /// Opens a native Wayland `xdg_popup` context menu anchored at the exact window-local
    /// click origin `origin` (unaffected by `scrollable` offset and free to extend past the
    /// Start menu bounds with automatic Wayland edge flip/slide).
    fn open_context_menu_popup(&mut self, menu: ActionMenu, origin: Point) -> app::Task<Message> {
        let close_prev = self.close_context_popup();
        let Some(parent_id) = self.popup else {
            self.action_menu = Some(menu);
            return close_prev;
        };

        let has_title = !menu.title.is_empty();
        let est_h = (8
            + if has_title { 28 } else { 0 }
            + (menu.items.len() as u32) * 29)
            .clamp(36, 480);
        let est_w: u32 = 232;
        self.action_menu = Some(menu);
        let ctx_id = window::Id::unique();
        self.context_popup = Some(ctx_id);

        let anchor_x = origin.x.round().max(0.0) as i32;
        let anchor_y = origin.y.round().max(0.0) as i32;
        let constraints = (ConstraintAdjustment::FlipX
            | ConstraintAdjustment::FlipY
            | ConstraintAdjustment::SlideX
            | ConstraintAdjustment::SlideY)
            .bits();

        let open_ctx = surface::surface_task(surface::action::app_popup(
            |_| surface::action::LiveSettings {
                corners: Some(CornerRadius {
                    top_left: 6,
                    top_right: 6,
                    bottom_right: 6,
                    bottom_left: 6,
                }),
                ..Default::default()
            },
            move |app: &mut Self| {
                app.context_popup = Some(ctx_id);
                SctkPopupSettings {
                    parent: parent_id,
                    id: ctx_id,
                    positioner: SctkPositioner {
                        size: Some((est_w, est_h)),
                        size_limits: Limits::NONE
                            .min_width(est_w as f32)
                            .max_width(est_w as f32)
                            .min_height(est_h as f32)
                            .max_height(est_h as f32),
                        anchor_rect: Rectangle {
                            x: anchor_x,
                            y: anchor_y,
                            width: 1,
                            height: 1,
                        },
                        anchor: Anchor::None,
                        gravity: Gravity::BottomRight,
                        constraint_adjustment: constraints,
                        offset: (0, 0),
                        reactive: true,
                    },
                    parent_size: None,
                    grab: true,
                    close_with_children: false,
                    input_zone: None,
                }
            },
            Some(Box::new(|app: &Self| {
                Element::from(view_context_menu_popup(app)).map(cosmic::Action::App)
            })),
        ));

        Task::batch([close_prev, open_ctx])
    }

    fn background_refresh_task(&mut self, mark_new: bool) -> app::Task<Message> {
        if self.refresh_in_flight {
            return Task::none();
        }
        self.refresh_in_flight = true;
        let locales = Arc::clone(&self.locales);
        let mut known_ids = self.known_app_ids.clone();
        let places_cfg = self.config.places;
        let show_recent = self.config.show_recent_files;
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    let catalog = Catalog::scan(&locales, &mut known_ids, mark_new);
                    let categories = catalog.categories(show_recent);
                    let places = load_places(&places_cfg);
                    let recent_files = if show_recent {
                        load_recent_files()
                    } else {
                        Vec::new()
                    };
                    let taskbar_pins = load_pinned_tasks();
                    let tasks_config = load_tasks_config();
                    let panel_height = panel_height_px();
                    let follow_cosmic_accent = load_follow_cosmic_accent();
                    Box::new(BackgroundRefreshSnapshot {
                        catalog,
                        known_app_ids: known_ids,
                        categories,
                        places,
                        recent_files,
                        taskbar_pins,
                        tasks_config,
                        panel_height,
                        follow_cosmic_accent,
                    })
                })
                .await
                .ok()
            },
            |snap| match snap {
                Some(s) => cosmic::Action::App(Message::BackgroundRefreshDone(s)),
                None => cosmic::Action::App(Message::Noop),
            },
        )
    }

    /// Resizes an open Wayland `xdg_popup` live via `xdg_popup::reposition` while keeping
    /// the bottom-left taskbar anchor and compositor backdrop blur region perfectly synced.
    fn resize_live_popup_task(&self, id: window::Id) -> app::Task<Message> {
        let geom = self.config.geometry();
        let blur_rect = Rectangle::new(
            Point::new(0.0, geom.overhang_px as f32),
            Size::new(geom.width as f32, geom.main_glass_h as f32),
        );
        Task::batch([
            wayland_popup::set_size(id, geom.width, geom.total_h),
            wayland_blur::blur(id, Some(vec![blur_rect])).discard(),
        ])
    }

    fn open_popup_task_with_grab(&mut self, grab: bool) -> app::Task<Message> {
        let geom = self.config.geometry();
        self.surface_width = geom.width;
        self.surface_total_h = geom.total_h;
        let search_id = self.search_input_id.clone();
        let focus_search = !self.customizer_open;
        let new_id = window::Id::unique();
        self.popup = Some(new_id);
        let blur_rect = Rectangle::new(
            Point::new(0.0, geom.overhang_px as f32),
            Size::new(geom.width as f32, geom.main_glass_h as f32),
        );
        let open_task = surface::surface_task(surface::action::app_popup(
            |_| surface::action::LiveSettings {
                // Disable default full-surface blur; apply exact rect below so optional top overhang stays clear.
                blur: Some(false),
                corners: Some(CornerRadius {
                    top_left: 8,
                    top_right: 8,
                    bottom_right: 0,
                    bottom_left: 0,
                }),
                padding: None,
            },
            move |app: &mut Self| {
                app.popup = Some(new_id);
                let mut settings = app.core.applet.get_popup_settings(
                    app.core.main_window_id().unwrap(),
                    new_id,
                    Some((geom.width, geom.total_h)),
                    None,
                    None,
                );
                settings.grab = grab;
                // Keep size limits spanning full interactive resize bounds so `wayland_popup::set_size`
                // can grow/shrink the popup live without recreating the surface.
                settings.positioner.size_limits = Limits::NONE
                    .min_width(MIN_POPUP_WIDTH_PX as f32)
                    .max_width(MAX_POPUP_WIDTH_PX as f32)
                    .min_height(MIN_POPUP_HEIGHT_PX as f32)
                    .max_height((MAX_POPUP_HEIGHT_PX + AVATAR_OVERHANG_PX) as f32);
                settings.positioner.offset = (0, 0);
                if matches!(app.core.applet.anchor, PanelAnchor::Top) {
                    settings.positioner.anchor = Anchor::BottomLeft;
                    settings.positioner.gravity = Gravity::BottomRight;
                } else {
                    settings.positioner.anchor = Anchor::TopLeft;
                    settings.positioner.gravity = Gravity::TopRight;
                }
                let pm = PanelMetrics::for_height(app.panel_height);
                settings.positioner.anchor_rect = Rectangle {
                    x: 0,
                    y: 0,
                    width: pm.start_slot_w.round() as i32,
                    height: pm.bar_h.round() as i32,
                };
                settings
            },
            Some(Box::new(|app: &Self| {
                Element::from(view_start_menu(app)).map(cosmic::Action::App)
            })),
        ));
        let inset_blur = wayland_blur::blur(new_id, Some(vec![blur_rect])).discard();
        let open_with_blur = open_task.chain(inset_blur);
        if focus_search {
            open_with_blur.chain(widget::text_input::focus(search_id))
        } else {
            open_with_blur
        }
    }

    fn reset_popup_state(&mut self) {
        if self.drag_mode.take().is_some() {
            let _ = save_config(&self.config);
        }
        self.divider_hovered = false;
        self.corner_grip_hovered = false;
        self.power_overflow_open = false;
        self.power_overflow_selected = 0;
        self.customizer_open = false;
        self.search_query.clear();
        self.search_results.clear();
        self.search_icons.clear();
        self.search_category_icons.clear();
        self.search_pending = false;
        self.search_seq = self.search_seq.wrapping_add(1);
        self.search_focused_once = false;
        self.last_resize_sent = None;
        self.pending_context_result = None;
        self.action_menu = None;
        self.active_category = CategoryId::All;
        self.nav.reset_for_open();
        self.hover_aim.reset();
        self.send_launcher(LauncherRequest::Interrupt);
    }

    fn close_popup(&mut self) -> app::Task<Message> {
        self.orb.on_popup_close_reset();
        let close_ctx = self.close_context_popup();
        self.reset_popup_state();
        let reset_scroll = self.scroll_reset_all_task();
        if let Some(id) = self.popup.take() {
            self.sync_orb_bleed_render();
            Task::batch([
                close_ctx,
                reset_scroll,
                surface::surface_task(surface::action::destroy_popup(id)),
            ])
        } else {
            Task::batch([close_ctx, reset_scroll])
        }
    }

    /// Opens the Start menu instantaneously from pre-warmed in-memory state (zero synchronous
    /// disk I/O or catalog scanning on the UI thread), then schedules a non-blocking background
    /// refresh if the cached snapshot is older than 10 seconds.
    fn open_menu_fresh(&mut self, grab: bool) -> app::Task<Message> {
        self.orb.on_popup_open();
        let close_ctx = self.close_context_popup();
        self.sync_orb_bleed_config();
        self.reset_popup_state();
        let reset_scroll = self.scroll_reset_all_task();
        let open_task = self.open_popup_task_with_grab(grab);
        self.sync_orb_bleed_render();
        let stale = self
            .last_refresh_at
            .is_none_or(|t| t.elapsed() >= Duration::from_secs(10));
        if stale {
            let bg_refresh = self.background_refresh_task(true);
            let avatar_task = self.refresh_avatar_task();
            Task::batch([close_ctx, reset_scroll, open_task, bg_refresh, avatar_task])
        } else {
            Task::batch([close_ctx, reset_scroll, open_task])
        }
    }

    fn execute_action_menu_item(&mut self, idx: usize) -> app::Task<Message> {
        let menu = self.action_menu.take();
        let close_ctx = if let Some(ctx_id) = self.context_popup.take() {
            surface::surface_task(surface::action::destroy_popup(ctx_id))
        } else {
            Task::none()
        };
        let Some(menu) = menu else {
            return close_ctx;
        };
        let Some(item) = menu.items.into_iter().nth(idx) else {
            return self.focus_search_task();
        };
        match item.action {
            ActionMenuAction::LaunchCatalog { id, gpu, action } => {
                if let Some(app_item) = self.catalog.find_by_id(&id).cloned() {
                    return Task::batch([close_ctx, self.launch_desktop_entry_task(app_item.entry, gpu, action)]);
                }
            }
            ActionMenuAction::LauncherContext {
                result_id,
                context_id,
            } => {
                self.send_launcher(LauncherRequest::ActivateContext(result_id, context_id));
            }
            ActionMenuAction::ToggleFavorite(id) => {
                self.config.toggle_favorite(&id);
                let _ = save_config(&self.config);
                self.nav.clamp(self.nav_counts());
            }
            ActionMenuAction::MoveFavorite(fav_idx, delta) => {
                if self.config.move_favorite(fav_idx, delta) {
                    let _ = save_config(&self.config);
                }
            }
            ActionMenuAction::ToggleTaskbarPin(id) => {
                if let Ok((updated, _)) = toggle_pinned_task(&id) {
                    self.taskbar_pins = updated;
                }
            }
            ActionMenuAction::OpenPlace(path) => {
                xdg_open(path.to_string_lossy().into_owned());
                return Task::batch([close_ctx, self.close_popup()]);
            }
            ActionMenuAction::OpenRecentFile(uri) => {
                xdg_open(uri);
                return self.close_popup();
            }
            ActionMenuAction::OpenRecentFileFolder(uri) => {
                show_in_file_manager(uri);
                return self.close_popup();
            }
            ActionMenuAction::ClearRecentFiles => {
                if clear_recent_files().is_ok() {
                    self.recent_files.clear();
                    self.nav.clamp(self.nav_counts());
                }
            }
        }
        Task::batch([close_ctx, self.focus_search_task()])
    }
}

impl cosmic::Application for AeroStart {
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = "com.aerospace.AeroStart";

    fn core(&self) -> &cosmic::app::Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut cosmic::app::Core {
        &mut self.core
    }

    fn init(core: cosmic::app::Core, _flags: ()) -> (Self, app::Task<Message>) {
        let locales_vec = fde::get_languages_from_env();
        let config = load_config();
        let initial_geom = config.geometry();
        let mut known_app_ids = HashSet::new();
        let catalog = Catalog::scan(&locales_vec, &mut known_app_ids, false);
        let categories = catalog.categories(config.show_recent_files);
        let places = load_places(&config.places);
        let recent_files = if config.show_recent_files {
            load_recent_files()
        } else {
            Vec::new()
        };
        let taskbar_pins = load_pinned_tasks();
        let orb = OrbState::load();
        let avatar = AvatarState::load();
        let corner_glow = load_corner_glow_sprites();
        let sys_theme = cosmic::theme::system_preference();
        let is_dark = sys_theme.cosmic().is_dark;
        let system_accent = system_accent_rgb(sys_theme.cosmic());
        let user_name = std::env::var("USER").unwrap_or_else(|_| "User".to_string());

        let mut app = Self {
            core,
            locales: Arc::from(locales_vec),
            known_app_ids,
            user_name,
            catalog,
            categories,
            active_category: CategoryId::All,
            places,
            recent_files,
            config,
            taskbar_pins,
            orb,
            orb_bleed_tx: None,
            avatar,
            corner_glow,
            popup: None,
            context_popup: None,
            surface_width: initial_geom.width,
            surface_total_h: initial_geom.total_h,
            last_cursor_pos: Point::ORIGIN,
            drag_mode: None,
            divider_hovered: false,
            corner_grip_hovered: false,
            power_overflow_open: false,
            power_overflow_selected: 0,
            search_query: String::new(),
            search_input_id: cosmic::widget::Id::new("aero-start-search"),
            sidebar_scroll_id: cosmic::widget::Id::new("aero-start-sidebar-scroll"),
            categories_scroll_id: cosmic::widget::Id::new("aero-start-categories-scroll"),
            results_scroll_id: cosmic::widget::Id::new("aero-start-results-scroll"),
            sidebar_scroll_y: 0.0,
            sidebar_viewport_h: 0.0,
            categories_scroll_y: 0.0,
            categories_viewport_h: 0.0,
            results_scroll_y: 0.0,
            results_viewport_h: 0.0,
            nav: NavState::default(),
            hover_aim: HoverAim::default(),
            launcher_tx: None,
            launcher_unavailable: false,
            search_pending: false,
            search_seq: 0,
            search_focused_once: false,
            last_resize_sent: None,
            last_refresh_at: Some(Instant::now()),
            refresh_in_flight: false,
            search_results: Vec::new(),
            search_icons: Vec::new(),
            search_category_icons: Vec::new(),
            pending_context_result: None,
            action_menu: None,
            launch_env: LaunchEnv::default(),
            customizer_open: false,
            panel_height: panel_height_px(),
            tasks_config: load_tasks_config(),
            is_dark,
            system_accent_rgb: system_accent,
            follow_cosmic_accent: load_follow_cosmic_accent(),
            last_settings_nonce: cosmic_config::Config::new(AERO_START_CONFIG_ID, 1)
                .ok()
                .and_then(|c| cosmic_config::ConfigGet::get::<u64>(&c, "open_settings_nonce").ok())
                .unwrap_or(0),
        };
        app.sync_orb_bleed_config();
        let avatar_task = app.refresh_avatar_task();
        let launch_env_task = Task::perform(init_launch_env(), |env| {
            cosmic::Action::App(Message::LaunchEnvReady(env))
        });
        (
            app,
            Task::batch([
                cosmic::command::set_theme(sys_theme),
                avatar_task,
                launch_env_task,
            ]),
        )
    }

    fn system_theme_update(
        &mut self,
        _keys: &[&'static str],
        new_theme: &cosmic::cosmic_theme::Theme,
    ) -> app::Task<Message> {
        self.is_dark = new_theme.is_dark;
        self.system_accent_rgb = system_accent_rgb(new_theme);
        self.follow_cosmic_accent = load_follow_cosmic_accent();
        cosmic::command::set_theme(cosmic::theme::system_preference())
    }

    fn system_theme_mode_update(
        &mut self,
        _keys: &[&'static str],
        _new_theme: &cosmic::cosmic_theme::ThemeMode,
    ) -> app::Task<Message> {
        let sys = cosmic::theme::system_preference();
        self.is_dark = sys.cosmic().is_dark;
        self.system_accent_rgb = system_accent_rgb(sys.cosmic());
        self.follow_cosmic_accent = load_follow_cosmic_accent();
        cosmic::command::set_theme(sys)
    }

    fn on_close_requested(&self, id: window::Id) -> Option<Message> {
        Some(Message::PopupClosed(id))
    }

    /// 3-stage Escape:
    /// 1. Close action menu, power overflow popover, or inline Settings subview (restoring search focus).
    /// 2. If search query is non-empty, clear search and return to browse mode (restoring focus).
    /// 3. Close popup and reset all state.
    fn on_escape(&mut self) -> app::Task<Message> {
        if self.action_menu.is_some() || self.context_popup.is_some() {
            let close_ctx = self.close_context_popup();
            return Task::batch([close_ctx, self.focus_search_task()]);
        }
        if self.power_overflow_open {
            self.power_overflow_open = false;
            return self.focus_search_task();
        }
        if self.customizer_open {
            self.customizer_open = false;
            return self.focus_search_task();
        }
        if !self.search_query.is_empty() {
            return self.update(Message::ClearSearch);
        }
        if self.popup.is_some() {
            self.close_popup()
        } else {
            Task::none()
        }
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> {
        Some(cosmic::applet::style())
    }

    fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            panel_size_subscription().map(Message::PanelHeightChanged),
            cosmic_config::config_subscription::<_, StartSettingsTriggerWatch>(
                TypeId::of::<StartSettingsTriggerWatch>(),
                std::borrow::Cow::Borrowed(AERO_START_CONFIG_ID),
                1,
            )
            .filter_map(|u| {
                (u.config.nonce > 0).then_some(Message::RemoteOpenSettings(u.config.nonce))
            }),
            toggle_ipc_subscription(),
            crate::launcher::subscription().map(Message::LauncherEvent),
            crate::orb_bleed::subscription().map(Message::OrbBleedEvent),
            cosmic::iced::event::listen_with(|event, _status, id| match event {
                Event::Mouse(mouse::Event::CursorEntered) => {
                    Some(Message::WindowEvent(id, true))
                }
                Event::Mouse(mouse::Event::CursorLeft) => Some(Message::WindowEvent(id, false)),
                Event::Window(window::Event::Opened { .. } | window::Event::Focused) => {
                    Some(Message::PopupFocused(id))
                }
                _ => None,
            }),
        ];

        if self.orb.is_animating(self.popup.is_some()) {
            subs.push(
                cosmic::iced::time::every(Duration::from_millis(16)).map(|_| Message::OrbHoverTick),
            );
        }

        // Pointer/resize events active whenever popup is open (including Settings view).
        if self.popup.is_some() {
            subs.push(cosmic::iced::event::listen_raw(
                |event, _status, id| match event {
                    Event::Mouse(mouse::Event::CursorMoved { position }) => {
                        Some(Message::CursorMoved(id, position))
                    }
                    Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                        Some(Message::EndResizeDrag)
                    }
                    Event::Window(window::Event::Resized(size)) => {
                        Some(Message::PopupResized(id, size))
                    }
                    _ => None,
                },
            ));
        }

        if self.popup.is_some() && !self.customizer_open {
            subs.push(cosmic::iced::event::listen_raw(
                |event, status, _id| match event {
                    Event::Keyboard(keyboard::Event::KeyPressed {
                        key,
                        modifiers,
                        text,
                        ..
                    }) => {
                        let any_mod = modifiers.control()
                            || modifiers.alt()
                            || modifiers.logo()
                            || modifiers.shift();
                        match key {
                            Key::Character(c)
                                if modifiers.control()
                                    && !modifiers.alt()
                                    && !modifiers.logo() =>
                            {
                                match c.as_str() {
                                    "a" | "A" => Some(Message::SelectAllSearch),
                                    "p" | "k" => Some(Message::KeyNav(KeyNavDir::Up)),
                                    "n" | "j" => Some(Message::KeyNav(KeyNavDir::Down)),
                                    "1" => Some(Message::QuickLaunch(0)),
                                    "2" => Some(Message::QuickLaunch(1)),
                                    "3" => Some(Message::QuickLaunch(2)),
                                    "4" => Some(Message::QuickLaunch(3)),
                                    "5" => Some(Message::QuickLaunch(4)),
                                    "6" => Some(Message::QuickLaunch(5)),
                                    "7" => Some(Message::QuickLaunch(6)),
                                    "8" => Some(Message::QuickLaunch(7)),
                                    "9" => Some(Message::QuickLaunch(8)),
                                    _ => None,
                                }
                            }
                            Key::Named(Named::ArrowUp) if !any_mod => {
                                Some(Message::KeyNav(KeyNavDir::Up))
                            }
                            Key::Named(Named::ArrowDown) if !any_mod => {
                                Some(Message::KeyNav(KeyNavDir::Down))
                            }
                            Key::Named(Named::ArrowLeft)
                                if !any_mod && status == EventStatus::Ignored =>
                            {
                                Some(Message::KeyNav(KeyNavDir::Left))
                            }
                            Key::Named(Named::ArrowRight)
                                if !any_mod && status == EventStatus::Ignored =>
                            {
                                Some(Message::KeyNav(KeyNavDir::Right))
                            }
                            Key::Named(Named::PageUp) if !any_mod => {
                                Some(Message::KeyNav(KeyNavDir::PageUp))
                            }
                            Key::Named(Named::PageDown) if !any_mod => {
                                Some(Message::KeyNav(KeyNavDir::PageDown))
                            }
                            Key::Named(Named::Home)
                                if !any_mod && status == EventStatus::Ignored =>
                            {
                                Some(Message::KeyNav(KeyNavDir::Home))
                            }
                            Key::Named(Named::End)
                                if !any_mod && status == EventStatus::Ignored =>
                            {
                                Some(Message::KeyNav(KeyNavDir::End))
                            }
                            Key::Named(Named::Tab)
                                if modifiers.shift()
                                    && !modifiers.control()
                                    && !modifiers.alt()
                                    && !modifiers.logo() =>
                            {
                                Some(Message::KeyNav(KeyNavDir::TabPrev))
                            }
                            Key::Named(Named::Tab) if !any_mod => {
                                Some(Message::KeyNav(KeyNavDir::TabNext))
                            }
                            Key::Named(Named::Enter)
                                if modifiers.control()
                                    && !modifiers.alt()
                                    && !modifiers.logo() =>
                            {
                                Some(Message::KeyActivate(ActivateMod::ContextMenu))
                            }
                            Key::Named(Named::Enter)
                                if modifiers.shift()
                                    && !modifiers.control()
                                    && !modifiers.alt()
                                    && !modifiers.logo() =>
                            {
                                Some(Message::KeyActivate(ActivateMod::NonDefaultGpu))
                            }
                            Key::Named(Named::Enter) if !any_mod => {
                                Some(Message::KeyActivate(ActivateMod::Normal))
                            }
                            Key::Named(Named::ContextMenu) if !any_mod => {
                                Some(Message::KeyActivate(ActivateMod::ContextMenu))
                            }
                            _ if status == EventStatus::Ignored
                                && !modifiers.control()
                                && !modifiers.alt()
                                && !modifiers.logo() =>
                            {
                                let s = text.map(|t| t.to_string()).unwrap_or_default();
                                let printable: String =
                                    s.chars().filter(|c| !c.is_control()).collect();
                                (!printable.is_empty())
                                    .then_some(Message::KeyCharFallback(printable))
                            }
                            _ => None,
                        }
                    }
                    _ => None,
                },
            ));
        }

        Subscription::batch(subs)
    }

    fn update(&mut self, message: Message) -> app::Task<Message> {
        match message {
            Message::Noop => {}
            Message::OrbHover(entered) => {
                self.orb.on_hover(entered, self.popup.is_some());
                self.sync_orb_bleed_render();
            }
            Message::OrbHoverTick => {
                self.orb.on_tick(self.popup.is_some());
                self.sync_orb_bleed_render();
            }
            Message::OrbBleedEvent(ev) => match ev {
                OrbBleedEvent::Ready(tx) => {
                    self.orb_bleed_tx = Some(tx);
                    self.sync_orb_bleed_config();
                }
                OrbBleedEvent::Hover(entered) => {
                    self.orb.on_bleed_hover(entered, self.popup.is_some());
                    self.sync_orb_bleed_render();
                }
                OrbBleedEvent::LeftClick => {
                    return self.update(Message::ToggleMenu);
                }
                OrbBleedEvent::RightClick => {
                    return self.update(Message::OpenSettingsMenu);
                }
            },
            Message::WindowEvent(id, entered) => {
                self.orb.on_window_hover(
                    self.core.main_window_id() == Some(id),
                    self.popup.is_some(),
                    entered,
                );
                self.sync_orb_bleed_render();
            }
            Message::PopupFocused(id) => {
                if self.popup == Some(id)
                    && !self.search_focused_once
                    && !self.customizer_open
                    && self.action_menu.is_none()
                    && !self.power_overflow_open
                {
                    self.search_focused_once = true;
                    return widget::text_input::focus(self.search_input_id.clone());
                }
            }
            Message::PopupResized(id, size) => {
                if self.popup == Some(id) {
                    let w = size.width.round().max(1.0) as u32;
                    let h = size.height.round().max(1.0) as u32;
                    self.surface_width = w;
                    self.surface_total_h = h;
                }
            }
            Message::PopupClosed(id) => {
                if self.context_popup == Some(id) {
                    self.context_popup = None;
                    self.action_menu = None;
                } else if self.popup == Some(id) {
                    let close_ctx = self.close_context_popup();
                    self.popup = None;
                    self.orb.on_popup_close_reset();
                    self.reset_popup_state();
                    self.sync_orb_bleed_render();
                    return close_ctx;
                }
            }
            Message::OrbCloseGraceExpired(seq) => {
                self.orb.on_close_grace_expired(seq);
                self.sync_orb_bleed_render();
            }
            Message::ToggleMenu => {
                if self.popup.is_some() {
                    let close = self.close_popup();
                    let seq = self.orb.on_click_close();
                    self.sync_orb_bleed_render();
                    let grace = Task::perform(
                        async {
                            tokio::time::sleep(Duration::from_millis(ORB_CLOSE_GRACE_MS)).await;
                        },
                        move |_| cosmic::Action::App(Message::OrbCloseGraceExpired(seq)),
                    );
                    return Task::batch([close, grace]);
                }
                return self.open_menu_fresh(true);
            }
            Message::ToggleMenuFromIpc => {
                if self.popup.is_some() {
                    return self.close_popup();
                }
                return self.open_menu_fresh(false);
            }
            Message::RemoteOpenSettings(nonce) => {
                if nonce <= self.last_settings_nonce {
                    return Task::none();
                }
                self.last_settings_nonce = nonce;
                return Task::perform(
                    async {
                        tokio::time::sleep(Duration::from_millis(80)).await;
                    },
                    |_| cosmic::Action::App(Message::OpenSettingsMenuNow),
                );
            }
            Message::OpenSettingsMenu => {
                return Task::perform(
                    async {
                        tokio::time::sleep(Duration::from_millis(80)).await;
                    },
                    |_| cosmic::Action::App(Message::OpenSettingsMenuNow),
                );
            }
            Message::OpenSettingsMenuNow => {
                self.orb.on_popup_open();
                self.action_menu = None;
                self.power_overflow_open = false;
                self.tasks_config = load_tasks_config();
                self.panel_height = panel_height_px();
                self.follow_cosmic_accent = load_follow_cosmic_accent();
                if self.popup.is_some() {
                    self.customizer_open = true;
                    return Task::none();
                }
                self.config = load_config();
                self.taskbar_pins = load_pinned_tasks();
                self.refresh_browse_data(true);
                self.customizer_open = true;
                let avatar_task = self.refresh_avatar_task();
                let open_task = self.open_popup_task_with_grab(false);
                return Task::batch([avatar_task, open_task]);
            }
            Message::LaunchCosmicSettings => {
                spawn_detached("cosmic-settings", &[]);
                if self.popup.is_some() {
                    return self.close_popup();
                }
            }
            Message::OpenUserSettings => {
                spawn_detached("cosmic-settings", &["system"]);
                return self.close_popup();
            }
            Message::StartPopupResize => {
                let geom = self.config.geometry();
                let cur_w = if self.surface_width > 0 { self.surface_width } else { geom.width } as f32;
                let right_inset = (cur_w - self.last_cursor_pos.x).clamp(0.0, 24.0);
                let top_inset = self
                    .last_cursor_pos
                    .y
                    .clamp(0.0, geom.overhang_px as f32 + 24.0);
                self.action_menu = None;
                self.power_overflow_open = false;
                self.drag_mode = Some(DragMode::PopupTopRight {
                    right_inset,
                    top_inset,
                });
            }
            Message::StartSidebarResize => {
                self.action_menu = None;
                self.power_overflow_open = false;
                self.drag_mode = Some(DragMode::SidebarDivider {
                    start_x: self.last_cursor_pos.x,
                    start_sidebar_w: self.config.clamped_sidebar_width(),
                });
            }
            Message::EndResizeDrag => {
                let was_popup_drag = matches!(self.drag_mode, Some(DragMode::PopupTopRight { .. }));
                if self.drag_mode.take().is_some() {
                    self.last_resize_sent = None;
                    let _ = save_config(&self.config);
                    if was_popup_drag && let Some(id) = self.popup {
                        return self.resize_live_popup_task(id);
                    }
                }
            }
            Message::DividerHover(h) => {
                self.divider_hovered = h;
            }
            Message::CornerGripHover(h) => {
                self.corner_grip_hovered = h;
            }
            Message::TogglePowerOverflow => {
                self.action_menu = None;
                let has_overflow = self.config.power_rail_layout().has_overflow();
                self.power_overflow_open = has_overflow && !self.power_overflow_open;
                self.power_overflow_selected = 0;
            }
            Message::ClosePowerOverflow => {
                self.power_overflow_open = false;
                return self.focus_search_task();
            }
            Message::SearchChanged(q) => {
                let close_ctx = self.close_context_popup();
                self.power_overflow_open = false;
                self.pending_context_result = None;
                self.hover_aim.reset();
                self.search_query = q;
                self.search_seq = self.search_seq.wrapping_add(1);
                let seq = self.search_seq;
                if self.search_query.trim().is_empty() {
                    self.search_results.clear();
                    self.search_icons.clear();
                    self.search_category_icons.clear();
                    self.search_pending = false;
                    self.send_launcher(LauncherRequest::Interrupt);
                    self.nav.reset_for_search();
                    let scroll = if self.results_scroll_y > 0.0 {
                        self.scroll_results_to_top()
                    } else {
                        Task::none()
                    };
                    return Task::batch([close_ctx, scroll]);
                }
                self.nav.reset_for_search();
                if !self.launcher_unavailable {
                    self.search_pending = true;
                    self.send_launcher(LauncherRequest::Search {
                        seq,
                        query: self.search_query.clone(),
                    });
                }
                let scroll = if self.results_scroll_y > 0.0 {
                    self.scroll_results_to_top()
                } else {
                    Task::none()
                };
                return Task::batch([close_ctx, scroll]);
            }
            Message::SelectAllSearch => {
                if self.popup.is_some() && !self.customizer_open && !self.search_query.is_empty() {
                    let id = self.search_input_id.clone();
                    return Task::batch([
                        widget::text_input::focus(id.clone()),
                        widget::text_input::select_all(id),
                    ]);
                }
            }
            Message::ClearSearch => {
                self.action_menu = None;
                self.power_overflow_open = false;
                self.pending_context_result = None;
                self.hover_aim.reset();
                self.search_query.clear();
                self.search_results.clear();
                self.search_icons.clear();
                self.search_category_icons.clear();
                self.search_pending = false;
                self.send_launcher(LauncherRequest::Interrupt);
                self.nav.reset_for_search();
                let scroll = self.scroll_results_to_top();
                let focus = self.focus_search_task();
                return Task::batch([scroll, focus]);
            }
            Message::KeyCharFallback(ch) => {
                self.action_menu = None;
                self.power_overflow_open = false;
                let next = format!("{}{ch}", self.search_query);
                let search_task = self.update(Message::SearchChanged(next));
                return Task::batch([search_task, self.focus_search_task()]);
            }
            Message::CursorMoved(id, pos) => {
                if self.popup != Some(id) {
                    return Task::none();
                }
                self.last_cursor_pos = pos;
                match self.drag_mode {
                    Some(DragMode::PopupTopRight {
                        right_inset,
                        top_inset,
                    }) => {
                        let geom = self.config.geometry();
                        let ref_total_h = if self.surface_total_h > 0 { self.surface_total_h } else { geom.total_h };
                        let (new_w, new_h) = compute_top_right_resize(
                            pos,
                            ref_total_h,
                            right_inset,
                            top_inset,
                            geom.overhang_px,
                            self.config.clamped_sidebar_width(),
                        );
                        if new_w != self.config.popup_width || new_h != self.config.popup_height {
                            self.config.popup_width = new_w;
                            self.config.popup_height = new_h;
                            let now = Instant::now();
                            let due = self
                                .last_resize_sent
                                .is_none_or(|t| now.duration_since(t) >= Duration::from_millis(16));
                            if due {
                                self.last_resize_sent = Some(now);
                                return self.resize_live_popup_task(id);
                            }
                        }
                    }
                    Some(DragMode::SidebarDivider {
                        start_x,
                        start_sidebar_w,
                    }) => {
                        let new_sw = compute_sidebar_resize(
                            start_sidebar_w,
                            start_x,
                            pos.x,
                            self.config.geometry().width,
                        );
                        if new_sw != self.config.sidebar_width {
                            self.config.sidebar_width = new_sw;
                            if !self.config.power_rail_layout().has_overflow() {
                                self.power_overflow_open = false;
                            }
                            self.nav.clamp(self.nav_counts());
                        }
                    }
                    None => {
                        if !self.customizer_open
                            && !self.search_active()
                            && self.config.category_hover
                            && self.action_menu.is_none()
                            && !self.power_overflow_open
                        {
                            let cat_rect = self.config.geometry().categories_rect;
                            self.hover_aim.on_cursor_moved(pos, cat_rect);
                        }
                    }
                }
            }
            Message::CategoryHovered(cat) => {
                if self.drag_mode.is_none()
                    && !self.search_active()
                    && self.config.category_hover
                    && self.action_menu.is_none()
                    && !self.power_overflow_open
                {
                    match self.hover_aim.on_category_entered(cat, self.active_category) {
                        HoverDecision::SwitchNow(next_cat) => {
                            return self.select_category(next_cat);
                        }
                        HoverDecision::Defer { seq, .. } => {
                            return Task::perform(
                                async {
                                    tokio::time::sleep(Duration::from_millis(DWELL_MS)).await;
                                },
                                move |_| cosmic::Action::App(Message::HoverAimDwell(seq)),
                            );
                        }
                        HoverDecision::Ignore => {}
                    }
                }
            }
            Message::HoverAimDwell(seq) => {
                if self.popup.is_some()
                    && self.drag_mode.is_none()
                    && !self.search_active()
                    && self.config.category_hover
                    && let Some(cat) = self.hover_aim.on_dwell_expired(seq)
                {
                    return self.select_category(cat);
                }
            }
            Message::CategorySelected(cat) => {
                if !self.search_active() {
                    self.hover_aim.reset();
                    return self.select_category(cat);
                }
            }
            Message::ScrollChanged(pane, y, vp_h) => match pane {
                ScrollPane::Sidebar => {
                    self.sidebar_scroll_y = y;
                    self.sidebar_viewport_h = vp_h;
                }
                ScrollPane::Categories => {
                    self.categories_scroll_y = y;
                    self.categories_viewport_h = vp_h;
                }
                ScrollPane::Results => {
                    self.results_scroll_y = y;
                    self.results_viewport_h = vp_h;
                }
            },
            Message::KeyNav(dir) => {
                if let Some(menu) = &mut self.action_menu {
                    let len = menu.items.len();
                    match dir {
                        KeyNavDir::Up if len > 0 => {
                            menu.selected = (menu.selected + len - 1) % len;
                            return Task::none();
                        }
                        KeyNavDir::Down if len > 0 => {
                            menu.selected = (menu.selected + 1) % len;
                            return Task::none();
                        }
                        KeyNavDir::PageUp => {
                            menu.selected = 0;
                            return Task::none();
                        }
                        KeyNavDir::PageDown if len > 0 => {
                            menu.selected = len - 1;
                            return Task::none();
                        }
                        KeyNavDir::Left
                        | KeyNavDir::Right
                        | KeyNavDir::TabNext
                        | KeyNavDir::TabPrev => {
                            self.action_menu = None;
                        }
                        _ => return Task::none(),
                    }
                }

                if self.power_overflow_open {
                    let len = self.config.power_rail_layout().overflow.len();
                    match dir {
                        KeyNavDir::Up if len > 0 => {
                            self.power_overflow_selected =
                                (self.power_overflow_selected + len - 1) % len;
                            return Task::none();
                        }
                        KeyNavDir::Down if len > 0 => {
                            self.power_overflow_selected = (self.power_overflow_selected + 1) % len;
                            return Task::none();
                        }
                        KeyNavDir::Left
                        | KeyNavDir::Right
                        | KeyNavDir::TabNext
                        | KeyNavDir::TabPrev => {
                            self.power_overflow_open = false;
                        }
                        _ => return Task::none(),
                    }
                }

                let search_active = self.search_active();
                let counts = self.nav_counts();

                match dir {
                    KeyNavDir::TabNext if search_active => {
                        if !self.launcher_unavailable
                            && let Some(item) = self.search_results.get(self.nav.result_idx)
                        {
                            self.send_launcher(LauncherRequest::Complete(item.id));
                        }
                        return Task::none();
                    }
                    KeyNavDir::TabPrev if search_active => {
                        return Task::none();
                    }
                    KeyNavDir::Left | KeyNavDir::Right | KeyNavDir::Home | KeyNavDir::End
                        if search_active =>
                    {
                        return Task::none();
                    }
                    KeyNavDir::Up => {
                        self.nav.move_vertical(-1, true, counts);
                    }
                    KeyNavDir::Down => {
                        self.nav.move_vertical(1, true, counts);
                    }
                    KeyNavDir::PageUp => {
                        self.nav.move_vertical(-PAGE_STEP, false, counts);
                    }
                    KeyNavDir::PageDown => {
                        self.nav.move_vertical(PAGE_STEP, false, counts);
                    }
                    KeyNavDir::Home => {
                        self.nav.move_home(counts);
                    }
                    KeyNavDir::End => {
                        self.nav.move_end(counts);
                    }
                    KeyNavDir::Right | KeyNavDir::TabNext => {
                        self.nav.move_horizontal(1, counts, search_active);
                    }
                    KeyNavDir::Left | KeyNavDir::TabPrev => {
                        self.nav.move_horizontal(-1, counts, search_active);
                    }
                }

                let mut tasks = Vec::new();
                if !search_active
                    && self.nav.column == FocusColumn::Categories
                    && let Some(entry) = self.categories.get(self.nav.category_idx)
                    && entry.id != self.active_category
                {
                    let next_cat = entry.id;
                    self.active_category = next_cat;
                    self.nav.result_idx = 0;
                    tasks.push(self.scroll_results_to_top());
                }
                tasks.push(self.scroll_active_into_view());
                return Task::batch(tasks);
            }
            Message::QuickLaunch(idx) => {
                if self.search_active() {
                    return self.update(Message::ActivateSearchResult(idx));
                }
            }
            Message::KeyActivate(mode) => {
                if let Some(menu) = &self.action_menu {
                    let selected = menu.selected;
                    return self.execute_action_menu_item(selected);
                }

                if self.power_overflow_open {
                    let overflow = self.config.power_rail_layout().overflow;
                    if let Some(&action) = overflow.get(self.power_overflow_selected) {
                        return self.trigger_power_rail_action(action);
                    }
                    self.power_overflow_open = false;
                    return Task::none();
                }

                let gpu_pref = if mode == ActivateMod::NonDefaultGpu {
                    GpuPreference::NonDefault
                } else {
                    GpuPreference::Default
                };

                if self.search_active() {
                    let idx = self.nav.result_idx;
                    if !self.launcher_unavailable {
                        let Some(item) = self.search_results.get(idx).cloned() else {
                            return Task::none();
                        };
                        match mode {
                            ActivateMod::ContextMenu => {
                                return self.update(Message::RequestSearchContext(idx));
                            }
                            ActivateMod::NonDefaultGpu => {
                                if item.window.is_none()
                                    && let Some(cat_app) =
                                        self.catalog.find_by_name(&item.name).cloned()
                                {
                                    return self.launch_desktop_entry_task(
                                        cat_app.entry,
                                        GpuPreference::NonDefault,
                                        None,
                                    );
                                }
                                self.send_launcher(LauncherRequest::Activate(item.id));
                                return Task::none();
                            }
                            ActivateMod::Normal => {
                                self.send_launcher(LauncherRequest::Activate(item.id));
                                return Task::none();
                            }
                        }
                    } else {
                        let Some(item) = self.visible_local_search_apps().get(idx).copied().cloned()
                        else {
                            return Task::none();
                        };
                        if mode == ActivateMod::ContextMenu {
                            let menu = self.build_app_action_menu(&item, None);
                            return self.open_context_menu_popup(menu, self.last_cursor_pos);
                        }
                        return self.launch_desktop_entry_task(item.entry, gpu_pref, None);
                    }
                }

                match self.nav.column {
                    FocusColumn::Sidebar => {
                        let places_len = self.places.len();
                        if self.nav.sidebar_idx < places_len {
                            if let Some(place) = self.places.get(self.nav.sidebar_idx).cloned() {
                                xdg_open(place.path.to_string_lossy().into_owned());
                                return self.close_popup();
                            }
                        } else if let Some((fav_cfg_idx, app_item)) = self
                            .resolved_favorites()
                            .get(self.nav.sidebar_idx - places_len)
                            .map(|(i, a)| (*i, (*a).clone()))
                        {
                            if mode == ActivateMod::ContextMenu {
                                let menu = self.build_app_action_menu(&app_item, Some(fav_cfg_idx));
                                return self.open_context_menu_popup(menu, self.last_cursor_pos);
                            }
                            return self.launch_desktop_entry_task(app_item.entry, gpu_pref, None);
                        }
                    }
                    FocusColumn::Categories => {
                        if let Some(entry) = self.categories.get(self.nav.category_idx) {
                            let cat = entry.id;
                            let scroll = self.select_category(cat);
                            if self.nav_counts().results > 0 {
                                self.nav.column = FocusColumn::Results;
                            }
                            return scroll;
                        }
                    }
                    FocusColumn::Results => {
                        if self.active_category == CategoryId::RecentFiles {
                            if self.nav.result_idx == self.recent_files.len()
                                && !self.recent_files.is_empty()
                            {
                                return self.update(Message::ClearRecentFiles);
                            }
                            if let Some(file) = self.recent_files.get(self.nav.result_idx).cloned()
                            {
                                if mode == ActivateMod::ContextMenu {
                                    self.action_menu = Some(ActionMenu {
                                        title: file.name,
                                        items: vec![
                                            ActionMenuItem {
                                                label: "Open".to_string(),
                                                action: ActionMenuAction::OpenRecentFile(
                                                    file.uri.clone(),
                                                ),
                                            },
                                            ActionMenuItem {
                                                label: "Open Containing Folder".to_string(),
                                                action: ActionMenuAction::OpenRecentFileFolder(
                                                    file.uri,
                                                ),
                                            },
                                            ActionMenuItem {
                                                label: "Clear Recent Files".to_string(),
                                                action: ActionMenuAction::ClearRecentFiles,
                                            },
                                        ],
                                        selected: 0,
                                    });
                                    return Task::none();
                                }
                                xdg_open(file.uri);
                                return self.close_popup();
                            }
                        } else if let Some(item) = self
                            .visible_browse_apps()
                            .get(self.nav.result_idx)
                            .copied()
                            .cloned()
                        {
                            if mode == ActivateMod::ContextMenu {
                                let menu = self.build_app_action_menu(&item, None);
                                return self.open_context_menu_popup(menu, self.last_cursor_pos);
                            }
                            return self.launch_desktop_entry_task(item.entry, gpu_pref, None);
                        }
                    }
                    FocusColumn::PowerRail => {
                        let layout = self.config.power_rail_layout();
                        let idx = self.nav.power_idx;
                        if let Some(&action) = layout.inline_secondary.get(idx) {
                            return self.trigger_power_rail_action(action);
                        } else if idx == layout.inline_secondary.len() {
                            return self.trigger_power_rail_action(PowerRailAction::PowerOff);
                        } else if layout.has_overflow() {
                            return self.update(Message::TogglePowerOverflow);
                        }
                    }
                }
            }
            Message::LaunchCatalogApp { id, gpu, action } => {
                if let Some(item) = self.catalog.find_by_id(&id).cloned() {
                    return self.launch_desktop_entry_task(item.entry, gpu, action);
                }
            }
            Message::OpenPlace(path) => {
                xdg_open(path.to_string_lossy().into_owned());
                return self.close_popup();
            }
            Message::OpenRecentFile(uri) => {
                xdg_open(uri);
                return self.close_popup();
            }
            Message::ClearRecentFiles => {
                if clear_recent_files().is_ok() {
                    self.recent_files.clear();
                    self.nav.clamp(self.nav_counts());
                }
                return self.focus_search_task();
            }
            Message::ActivateSearchResult(idx) => {
                if !self.launcher_unavailable {
                    if let Some(item) = self.search_results.get(idx) {
                        self.send_launcher(LauncherRequest::Activate(item.id));
                    }
                } else if let Some(item) =
                    self.visible_local_search_apps().get(idx).copied().cloned()
                {
                    return self.launch_desktop_entry_task(item.entry, GpuPreference::Default, None);
                }
            }
            Message::OpenAppContext(id) => {
                if let Some(app_item) = self.catalog.find_by_id(&id).cloned() {
                    let menu = self.build_app_action_menu(&app_item, None);
                    return self.open_context_menu_popup(menu, self.last_cursor_pos);
                }
            }
            Message::OpenFavoriteContext(fav_cfg_idx, id) => {
                if let Some(app_item) = self.catalog.find_by_id(&id).cloned() {
                    let menu = self.build_app_action_menu(&app_item, Some(fav_cfg_idx));
                    return self.open_context_menu_popup(menu, self.last_cursor_pos);
                }
            }
            Message::OpenPlaceContext(path) => {
                let title = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("Folder")
                    .to_string();
                let menu = ActionMenu {
                    title,
                    items: vec![ActionMenuItem {
                        label: "Open".to_string(),
                        action: ActionMenuAction::OpenPlace(path),
                    }],
                    selected: 0,
                };
                return self.open_context_menu_popup(menu, self.last_cursor_pos);
            }
            Message::OpenRecentFileContext(uri) => {
                let title = self
                    .recent_files
                    .iter()
                    .find(|f| f.uri == uri)
                    .map(|f| f.name.clone())
                    .unwrap_or_else(|| "Recent File".to_string());
                let menu = ActionMenu {
                    title,
                    items: vec![
                        ActionMenuItem {
                            label: "Open".to_string(),
                            action: ActionMenuAction::OpenRecentFile(uri.clone()),
                        },
                        ActionMenuItem {
                            label: "Open Containing Folder".to_string(),
                            action: ActionMenuAction::OpenRecentFileFolder(uri),
                        },
                        ActionMenuItem {
                            label: "Clear Recent Files".to_string(),
                            action: ActionMenuAction::ClearRecentFiles,
                        },
                    ],
                    selected: 0,
                };
                return self.open_context_menu_popup(menu, self.last_cursor_pos);
            }
            Message::RequestSearchContext(idx) => {
                if let Some(item) = self.search_results.get(idx).cloned() {
                    if item.window.is_none()
                        && let Some(app_item) = self.catalog.find_by_name(&item.name).cloned()
                    {
                        let menu = self.build_app_action_menu(&app_item, None);
                        return self.open_context_menu_popup(menu, self.last_cursor_pos);
                    }
                    self.pending_context_result = Some(item.clone());
                    self.send_launcher(LauncherRequest::Context(item.id));
                }
            }
            Message::ExecuteActionMenuItem(idx) => {
                return self.execute_action_menu_item(idx);
            }
            Message::CloseActionMenu => {
                let close_ctx = self.close_context_popup();
                return Task::batch([close_ctx, self.focus_search_task()]);
            }
            Message::Power(action) => {
                trigger_power_action(action);
                return self.close_popup();
            }
            Message::ToggleCustomizer => {
                self.action_menu = None;
                self.power_overflow_open = false;
                self.customizer_open = !self.customizer_open;
                if self.customizer_open {
                    self.tasks_config = load_tasks_config();
                    self.panel_height = panel_height_px();
                } else {
                    return self.focus_search_task();
                }
            }
            Message::SetSmallIcons(small) => {
                self.panel_height = if small {
                    SMALL_PANEL_HEIGHT
                } else {
                    STANDARD_PANEL_HEIGHT
                };
                let _ = set_small_icons_mode(small);
            }
            Message::SetCombineMode(mode) => {
                self.tasks_config.combine_mode = mode;
                let _ = save_tasks_config(&self.tasks_config);
            }
            Message::SetSizePreset(preset) => {
                let (w, h) = preset.dimensions();
                if self.config.popup_width != w || self.config.popup_height != h {
                    self.config.popup_width = w;
                    self.config.popup_height = h;
                    self.config.sidebar_width = self.config.clamped_sidebar_width();
                    let _ = save_config(&self.config);
                    if let Some(id) = self.popup {
                        return self.resize_live_popup_task(id);
                    }
                }
            }
            Message::SetSearchPosition(pos) => {
                if self.config.search_position != pos {
                    self.config.search_position = pos;
                    let _ = save_config(&self.config);
                }
            }
            Message::ToggleCategoryHover => {
                self.config.category_hover = !self.config.category_hover;
                self.hover_aim.reset();
                let _ = save_config(&self.config);
            }
            Message::ToggleShowDescriptions => {
                self.config.show_descriptions = !self.config.show_descriptions;
                let _ = save_config(&self.config);
            }
            Message::ToggleShowRecentFiles => {
                self.config.show_recent_files = !self.config.show_recent_files;
                let _ = save_config(&self.config);
                self.categories = self.catalog.categories(self.config.show_recent_files);
                self.recent_files = if self.config.show_recent_files {
                    load_recent_files()
                } else {
                    Vec::new()
                };
                if !self.config.show_recent_files
                    && self.active_category == CategoryId::RecentFiles
                {
                    self.active_category = CategoryId::All;
                }
                self.nav.clamp(self.nav_counts());
            }
            Message::ToggleAvatarOverhang => {
                self.config.avatar_overhang = !self.config.avatar_overhang;
                let _ = save_config(&self.config);
                if let Some(id) = self.popup {
                    return self.resize_live_popup_task(id);
                }
            }
            Message::ToggleCompactRightList => {
                self.config.compact_right_list = !self.config.compact_right_list;
                let _ = save_config(&self.config);
            }
            Message::TogglePlace(toggle) => {
                self.config.places.toggle(toggle);
                let _ = save_config(&self.config);
                self.places = load_places(&self.config.places);
                self.nav.clamp(self.nav_counts());
            }
            Message::ResetStartDefaults => {
                let prev_w = self.config.popup_width;
                let prev_h = self.config.popup_height;
                let prev_overhang = self.config.avatar_overhang;
                let keep_recent = std::mem::take(&mut self.config.recent_ids);
                self.config = StartConfig {
                    recent_ids: keep_recent,
                    ..StartConfig::default()
                };
                let _ = save_config(&self.config);
                self.places = load_places(&self.config.places);
                self.categories = self.catalog.categories(self.config.show_recent_files);
                self.recent_files = if self.config.show_recent_files {
                    load_recent_files()
                } else {
                    Vec::new()
                };
                self.power_overflow_open = false;
                self.nav.clamp(self.nav_counts());
                if (self.config.popup_width != prev_w
                    || self.config.popup_height != prev_h
                    || self.config.avatar_overhang != prev_overhang)
                    && let Some(id) = self.popup
                {
                    return self.resize_live_popup_task(id);
                }
            }
            Message::PanelHeightChanged(h) => {
                self.panel_height = h;
                self.sync_orb_bleed_config();
            }
            Message::AvatarLoaded(loaded) => {
                self.avatar.apply_loaded(loaded);
            }
            Message::BackgroundRefreshDone(snap) => {
                self.refresh_in_flight = false;
                self.last_refresh_at = Some(Instant::now());
                self.catalog = snap.catalog;
                self.known_app_ids = snap.known_app_ids;
                self.categories = snap.categories;
                if !self.categories.iter().any(|c| c.id == self.active_category) {
                    self.active_category = CategoryId::All;
                }
                self.places = snap.places;
                self.recent_files = snap.recent_files;
                self.taskbar_pins = snap.taskbar_pins;
                self.tasks_config = snap.tasks_config;
                let panel_height_changed = self.panel_height != snap.panel_height;
                self.panel_height = snap.panel_height;
                self.follow_cosmic_accent = snap.follow_cosmic_accent;
                if panel_height_changed {
                    self.sync_orb_bleed_config();
                }
                self.nav.clamp(self.nav_counts());
            }
            Message::LaunchEnvReady(env) => {
                self.launch_env = env;
            }
            Message::LaunchWithToken { req, token } => {
                spawn_desktop_entry(
                    self.launch_env.session_bus.clone(),
                    self.launch_env.gpus.clone(),
                    req,
                    token,
                    Arc::clone(&self.locales),
                );
            }
            Message::LauncherEvent(ev) => match ev {
                LauncherEvent::Started(tx) => {
                    // Pre-warm pop-launcher asynchronously at startup so the very first keystroke
                    // has zero cold-start plugin loading stall.
                    let _ = tx.send(LauncherRequest::Warmup);
                    self.launcher_tx = Some(tx);
                    self.launcher_unavailable = false;
                }
                LauncherEvent::SearchResults {
                    seq,
                    results,
                    icons,
                    category_icons,
                } => {
                    if self.popup.is_none() || !self.search_active() || seq != self.search_seq {
                        return Task::none();
                    }
                    self.search_results = results;
                    self.search_icons = icons;
                    self.search_category_icons = category_icons;
                    self.search_pending = false;
                    self.nav.reset_for_search();
                    if self.results_scroll_y > 0.0 {
                        return self.scroll_results_to_top();
                    }
                }
                LauncherEvent::Unavailable => {
                    self.launcher_unavailable = true;
                    self.search_pending = false;
                }
                LauncherEvent::ServiceIsClosed => {
                    self.send_launcher(LauncherRequest::ServiceIsClosed);
                    self.search_pending = false;
                }
                LauncherEvent::Response(response) => match response {
                    Response::Close => {
                        return self.close_popup();
                    }
                    Response::Fill(text) => {
                        if self.popup.is_none() || !self.search_active() {
                            return Task::none();
                        }
                        self.search_query = text.clone();
                        self.search_seq = self.search_seq.wrapping_add(1);
                        self.search_pending = true;
                        self.send_launcher(LauncherRequest::Search {
                            seq: self.search_seq,
                            query: text,
                        });
                        return self.focus_search_task();
                    }
                    Response::Update(_) => {
                        // Handled off-thread via LauncherEvent::SearchResults.
                    }
                    Response::DesktopEntry {
                        path,
                        gpu_preference,
                        action_name,
                    } => {
                        let entry = cosmic::desktop::load_desktop_file(&self.locales, path.clone())
                            .or_else(|| {
                                self.catalog.find_by_path(&path).map(|a| a.entry.clone())
                            });
                        if let Some(entry) = entry {
                            return self.launch_desktop_entry_task(
                                entry,
                                gpu_preference,
                                action_name,
                            );
                        }
                        return self.close_popup();
                    }
                    Response::Context { id, options } => {
                        if self.popup.is_none() || !self.search_active() {
                            self.pending_context_result = None;
                            return Task::none();
                        }
                        let Some(res) = self.pending_context_result.take() else {
                            return Task::none();
                        };
                        if res.id != id {
                            return Task::none();
                        }

                        let mut items: Vec<ActionMenuItem> = options
                            .into_iter()
                            .map(|opt| ActionMenuItem {
                                label: opt.name,
                                action: ActionMenuAction::LauncherContext {
                                    result_id: id,
                                    context_id: opt.id,
                                },
                            })
                            .collect();

                        let title = if res.window.is_some() {
                            res.description.clone()
                        } else {
                            res.name.clone()
                        };
                        if res.window.is_none()
                            && let Some(app_item) = self.catalog.find_by_name(&res.name)
                        {
                            let is_fav = self.config.is_favorite(&app_item.id);
                            items.push(ActionMenuItem {
                                label: if is_fav {
                                    "Remove from Start Favorites".to_string()
                                } else {
                                    "Pin to Start Favorites".to_string()
                                },
                                action: ActionMenuAction::ToggleFavorite(app_item.id.clone()),
                            });
                            let task_pinned = self.is_pinned_to_taskbar(&app_item.id);
                            items.push(ActionMenuItem {
                                label: if task_pinned {
                                    "Unpin from Taskbar".to_string()
                                } else {
                                    "Pin to Taskbar".to_string()
                                },
                                action: ActionMenuAction::ToggleTaskbarPin(app_item.id.clone()),
                            });
                        }

                        if !items.is_empty() {
                            let menu = ActionMenu {
                                title,
                                items,
                                selected: 0,
                            };
                            return self.open_context_menu_popup(menu, self.last_cursor_pos);
                        }
                    }
                },
            },
            Message::Surface(action) => {
                return surface::surface_task(action);
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let pm = PanelMetrics::for_height(self.panel_height);
        let orb_elem = self.orb.view(self.popup.is_some(), &pm);
        let orb_interactive: Element<'_, Message> = mouse_area(orb_elem)
            .on_enter(Message::OrbHover(true))
            .on_exit(Message::OrbHover(false))
            .on_press(Message::ToggleMenu)
            .into();
        let orb_ctx = win7_context_menu(
            orb_interactive,
            vec![
                context_menu_item("Taskbar & Start Menu Settings", Message::OpenSettingsMenu),
                context_menu_item("COSMIC Settings", Message::LaunchCosmicSettings),
            ],
            self.core.main_window_id(),
            230,
            Message::Surface,
        );
        self.core.applet.autosize_window(orb_ctx).into()
    }

    fn view_window(&self, id: window::Id) -> Element<'_, Message> {
        if self.context_popup == Some(id) {
            view_context_menu_popup(self)
        } else {
            view_start_menu(self)
        }
    }
}
