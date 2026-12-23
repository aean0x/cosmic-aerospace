// SPDX-License-Identifier: GPL-3.0-only

use std::collections::{HashMap, HashSet};
use std::f32::consts::PI;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use aero_common::color::fallback_rgb_for_app_id;
use aero_common::config::load_follow_cosmic_accent;
use aero_common::context_menu::{
    context_menu_item, segoe_ui, win7_context_menu, win7_light_menu_theme,
};
use aero_common::dwm::{flyout_glass_background, system_accent_rgb};
use aero_common::panel::{
    PanelMetrics, TASKBAR_POPUP_GAP_PX, panel_has_custom_center_or_trailing_left_applets,
    panel_height_px, panel_size_subscription, request_open_aero_settings,
};
use aero_common::peek::{send_peek_clear, send_peek_window};
use aero_common::pins::{load_pinned_tasks, save_pinned_tasks, toggle_pinned_task};
use aero_common::tasks_config::AERO_TASKS_CONFIG_ID;
use cosmic::cctk::sctk::reexports::calloop;
use cosmic::cctk::sctk::reexports::protocols::xdg::shell::client::xdg_positioner::{
    Anchor, Gravity,
};
use cosmic::cctk::toplevel_info::ToplevelInfo;
use cosmic::cctk::wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1;
use cosmic::cctk::wayland_protocols::ext::workspace::v1::client::ext_workspace_handle_v1::ExtWorkspaceHandleV1;
use cosmic::cosmic_config::{self, CosmicConfigEntry};
use cosmic::desktop::{DesktopAction, DesktopEntryData, fde};
use cosmic::iced::alignment::{Horizontal, Vertical};
use cosmic::iced::border::Radius;
use cosmic::iced::gradient::{ColorStop, Linear};
use cosmic::iced::widget::{image, stack};
use cosmic::iced::{
    Background, Border, Color, Event, Gradient, Length, Limits, Padding, Radians, Rectangle,
    Shadow, Subscription, Vector, keyboard, mouse, window,
};
use cosmic::surface;
use cosmic::theme::{Button as ButtonClass, Container as ContainerClass};
use cosmic::widget::button::Style as ButtonStyle;
use cosmic::widget::{self, column, container, mouse_area, row};
use cosmic::{Element, Task, app};
use cosmic_protocols::toplevel_info::v1::client::zcosmic_toplevel_handle_v1;

use crate::config::{
    LAUNCH_FLASH_DURATION_MS, LAUNCH_PENDING_TIMEOUT_MS, MIN_EXPANDED_BTN_W, PendingLaunches,
    TaskbarLayoutPlan, TasksConfig, available_taskbar_width_px, launch_flash_intensity,
    load_tasks_config, plan_taskbar_layout, urgent_flash_intensity, urgent_flash_is_animating,
};
use crate::reorder::{
    ReorderSnapAnim, SWAP_HYSTERESIS_PX, clamped_drag_left, compute_group_spans,
    reconcile_pinned_slots, resolve_drag_swaps, retarget_displaced_anims, spans_total_width,
    start_release_snap,
};
use crate::task_button::{ButtonSpec, TilePosition, view_task_button, wrap_shared_group_frame};
use crate::thumbnail::{
    PREVIEW_CLOSE_BTN_SIZE, PREVIEW_CLOSE_ICON_SIZE, PREVIEW_CLOSE_INSET_PX, PREVIEW_HEADER_H,
    PREVIEW_HEADER_SPACING, PreviewCardVisual, compute_preview_layout, preview_card_visual,
};
use crate::wayland::{WaylandRequest, WaylandUpdate};

/// Crisp 16x16 Win7-styled vector SVG icons for Jump List & Window Menu rows so every row label
/// aligns cleanly on one vertical column with the app launch row.
const JL_PIN_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none">
  <path d="M9.7 2.3l4 4-1.2 1.2-.8-.5-2.5 2.5.4 1.6-1 1-2.5-2.5-3.4 3.4-.7-.7 3.4-3.4L3 6.4l1-1 1.6.4 2.5-2.5-.5-.8 1.2-1.2z" fill="#46729c" stroke="#244463" stroke-width="0.9" stroke-linejoin="round"/>
</svg>"##;
const JL_UNPIN_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none">
  <path d="M9.7 2.3l4 4-1.2 1.2-.8-.5-2.5 2.5.4 1.6-1 1-2.5-2.5-3.4 3.4-.7-.7 3.4-3.4L3 6.4l1-1 1.6.4 2.5-2.5-.5-.8 1.2-1.2z" fill="#7a93ad" stroke="#42586e" stroke-width="0.9" stroke-linejoin="round"/>
  <path d="M2.5 2.5l11 11" stroke="#b5332a" stroke-width="1.5" stroke-linecap="round"/>
</svg>"##;
const JL_CLOSE_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none">
  <path d="M4.2 4.2l7.6 7.6M11.8 4.2l-7.6 7.6" stroke="#b8342a" stroke-width="1.75" stroke-linecap="round"/>
</svg>"##;
const JL_TASK_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none">
  <path d="M5.5 3.5L11 8l-5.5 4.5V3.5z" fill="#46729c" stroke="#244463" stroke-width="0.85" stroke-linejoin="round"/>
</svg>"##;
const WM_RESTORE_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none">
  <rect x="5" y="3" width="8" height="7" rx="0.6" stroke="#2a3f54" stroke-width="1.2"/>
  <rect x="3" y="6" width="8" height="7" rx="0.6" fill="#ffffff" stroke="#2a3f54" stroke-width="1.2"/>
  <line x1="3.5" y1="8" x2="10.5" y2="8" stroke="#2a3f54" stroke-width="1.2"/>
</svg>"##;
const WM_MINIMIZE_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none">
  <line x1="3.5" y1="11.5" x2="12.5" y2="11.5" stroke="#2a3f54" stroke-width="1.8" stroke-linecap="round"/>
</svg>"##;
const WM_MAXIMIZE_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none">
  <rect x="3" y="3.5" width="10" height="9" rx="0.8" stroke="#2a3f54" stroke-width="1.3"/>
  <line x1="3.5" y1="6" x2="12.5" y2="6" stroke="#2a3f54" stroke-width="1.5"/>
</svg>"##;
/// Crisp dead-center 7x7 inline vector SVG close glyph (~28% downsized from 9x9) for inset Aero thumbnail close buttons.
const PREVIEW_CLOSE_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="7" height="7" viewBox="0 0 7 7" fill="none">
  <path d="M1.4 1.4l4.2 4.2M5.6 1.4l-4.2 4.2" stroke="#ffffff" stroke-width="1.35" stroke-linecap="round"/>
</svg>"##;

static JUMP_LIST_AUTOSIZE_ID: LazyLock<cosmic::widget::Id> =
    LazyLock::new(|| cosmic::widget::Id::new("aero-tasks-jump-list-autosize"));
static WINDOW_MENU_AUTOSIZE_ID: LazyLock<cosmic::widget::Id> =
    LazyLock::new(|| cosmic::widget::Id::new("aero-tasks-window-menu-autosize"));

const HOVER_PREVIEW_DELAY_MS: u64 = 275;
const HOVER_CLOSE_GRACE_MS: u64 = 220;
const DRAG_THRESHOLD_PX: f32 = 6.0;
const GROUP_SPACING_PX: f32 = 2.0;

#[derive(Debug, Clone)]
pub struct TaskGroup {
    pub app_id: String,
    pub display_name: String,
    pub icon_name: String,
    pub dominant_rgb: [u8; 3],
    pub pinned: bool,
    pub desktop_entry: Option<DesktopEntryData>,
    pub windows: Vec<ToplevelInfo>,
    /// Index of the most-recently-active window in `windows` so collapsed labeled buttons in
    /// `CombineWhenFull` display the foremost window's title.
    pub last_active_idx: usize,
}

impl TaskGroup {
    pub fn window_is_active(w: &ToplevelInfo) -> bool {
        w.state
            .contains(&zcosmic_toplevel_handle_v1::State::Activated)
            && !w
                .state
                .contains(&zcosmic_toplevel_handle_v1::State::Minimized)
    }

    pub fn window_is_minimized(w: &ToplevelInfo) -> bool {
        w.state
            .contains(&zcosmic_toplevel_handle_v1::State::Minimized)
    }

    pub fn window_is_maximized(w: &ToplevelInfo) -> bool {
        w.state
            .contains(&zcosmic_toplevel_handle_v1::State::Maximized)
    }

    /// Returns windows belonging to the active workspace(s) (or sticky / untagged windows).
    /// When `active_workspaces` is empty (protocol not yet ready), all windows are returned.
    pub fn visible_windows<'a>(
        &'a self,
        active_workspaces: &HashSet<ExtWorkspaceHandleV1>,
    ) -> Vec<(usize, &'a ToplevelInfo)> {
        if active_workspaces.is_empty() {
            return self.windows.iter().enumerate().collect();
        }
        self.windows
            .iter()
            .enumerate()
            .filter(|(_, w)| {
                w.workspace.is_empty()
                    || w.state.contains(&zcosmic_toplevel_handle_v1::State::Sticky)
                    || w.workspace.iter().any(|ws| active_workspaces.contains(ws))
            })
            .collect()
    }

    pub fn is_active_on(&self, active_workspaces: &HashSet<ExtWorkspaceHandleV1>) -> bool {
        self.visible_windows(active_workspaces)
            .into_iter()
            .any(|(_, w)| Self::window_is_active(w))
    }

    /// Foremost (MRU) visible window for labeled collapsed grouping (`CombineWhenFull`).
    pub fn foremost_visible_window<'a>(
        &'a self,
        active_workspaces: &HashSet<ExtWorkspaceHandleV1>,
    ) -> Option<(usize, &'a ToplevelInfo)> {
        let vis = self.visible_windows(active_workspaces);
        if vis.is_empty() {
            return None;
        }
        if let Some(active) = vis.iter().copied().find(|(_, w)| Self::window_is_active(w)) {
            return Some(active);
        }
        if let Some(mru) = vis
            .iter()
            .copied()
            .find(|(i, _)| *i == self.last_active_idx)
        {
            return Some(mru);
        }
        vis.first().copied()
    }
}

#[derive(Debug, Clone)]
struct PreviewPopup {
    id: window::Id,
    group_idx: usize,
    app_id: String,
    anchor_x: i32,
    btn_w: i32,
    window_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PopupMenuMode {
    JumpList,
    WindowMenu,
}

#[derive(Debug, Clone)]
struct JumpListPopup {
    id: window::Id,
    group_idx: usize,
    win_idx: Option<usize>,
    mode: PopupMenuMode,
}

#[derive(Debug, Clone)]
struct DragState {
    app_key: String,
    group_idx: usize,
    win_idx: Option<usize>,
    anchor_x: i32,
    btn_w: i32,
    press_x: f32,
    grab_offset_x: f32,
    caught_anim: bool,
    current_x: f32,
    dragging: bool,
}

#[derive(Debug, Clone)]
pub enum Message {
    Wayland(Box<WaylandUpdate>),
    HoverEnter {
        slot_idx: usize,
        group_idx: usize,
        win_idx: Option<usize>,
        anchor_x: i32,
        btn_w: i32,
    },
    HoverExit(usize),
    HoverMove {
        slot_idx: usize,
        group_idx: usize,
        win_idx: Option<usize>,
        anchor_x: i32,
        btn_w: i32,
        x_norm: f32,
        local_x: f32,
    },
    PreviewDelayElapsed {
        group_idx: usize,
        win_idx: Option<usize>,
        anchor_x: i32,
        btn_w: i32,
        token: u64,
    },
    ClosePreviewIfUnhovered(u64),
    PointerSurfaceEvent {
        id: window::Id,
        entered: bool,
    },
    PointerMoved {
        id: window::Id,
        x: f32,
    },
    LeftMouseReleased,
    ModifiersChanged(keyboard::Modifiers),
    ButtonPress {
        group_idx: usize,
        win_idx: Option<usize>,
        anchor_x: i32,
        btn_w: i32,
    },
    ScrollGroup {
        group_idx: usize,
        delta: mouse::ScrollDelta,
    },
    LaunchNewInstance(usize),
    LaunchDesktopAction(String),
    ActivateWindow(ExtForeignToplevelHandleV1),
    RestoreWindow(ExtForeignToplevelHandleV1),
    MinimizeWindow(ExtForeignToplevelHandleV1),
    MaximizeWindow(ExtForeignToplevelHandleV1),
    CloseWindow(ExtForeignToplevelHandleV1),
    CloseGroupWindows(usize, Option<usize>),
    PeekCardEnter {
        handle: ExtForeignToplevelHandleV1,
        identifier: String,
        app_id: String,
        title: String,
    },
    PeekCardExit(ExtForeignToplevelHandleV1),
    OpenJumpList {
        group_idx: usize,
        win_idx: Option<usize>,
        anchor_x: i32,
        btn_w: i32,
    },
    TogglePinApp(String),
    TasksConfigUpdated,
    CaptureTick,
    FlashTick,
    LaunchTimeout {
        app_key: String,
        token: u64,
    },
    ReorderAnimTick,
    PopupClosed(window::Id),
    PinsUpdated,
    PanelHeightChanged(u32),
    OpenPanelSettings,
    OpenAeroSettings,
    OpenAppearanceSettings,
    Surface(surface::Action<Message>),
}

#[derive(Debug, Clone, Default, PartialEq)]
struct AppListFavorites {
    favorites: Vec<String>,
}

impl CosmicConfigEntry for AppListFavorites {
    const VERSION: u64 = 1;
    fn write_entry(&self, _config: &cosmic_config::Config) -> Result<(), cosmic_config::Error> {
        Ok(())
    }
    fn get_entry(
        config: &cosmic_config::Config,
    ) -> Result<Self, (Vec<cosmic_config::Error>, Self)> {
        use cosmic_config::ConfigGet;
        match config.get::<Vec<String>>("favorites") {
            Ok(favorites) => Ok(Self { favorites }),
            Err(e) => Err((vec![e], Self::default())),
        }
    }
    fn update_keys<T: AsRef<str>>(
        &mut self,
        config: &cosmic_config::Config,
        keys: &[T],
    ) -> (Vec<cosmic_config::Error>, Vec<&'static str>) {
        use cosmic_config::ConfigGet;
        let mut errs = Vec::new();
        let mut changed = Vec::new();
        if keys.iter().any(|k| k.as_ref() == "favorites") {
            match config.get::<Vec<String>>("favorites") {
                Ok(f) => {
                    self.favorites = f;
                    changed.push("favorites");
                }
                Err(e) => errs.push(e),
            }
        }
        (errs, changed)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct TasksConfigWatch {
    combine_mode: String,
}

impl CosmicConfigEntry for TasksConfigWatch {
    const VERSION: u64 = 1;
    fn write_entry(&self, _config: &cosmic_config::Config) -> Result<(), cosmic_config::Error> {
        Ok(())
    }
    fn get_entry(
        _config: &cosmic_config::Config,
    ) -> Result<Self, (Vec<cosmic_config::Error>, Self)> {
        Ok(Self {
            combine_mode: format!("{:?}", load_tasks_config().combine_mode),
        })
    }
    fn update_keys<T: AsRef<str>>(
        &mut self,
        _config: &cosmic_config::Config,
        keys: &[T],
    ) -> (Vec<cosmic_config::Error>, Vec<&'static str>) {
        if keys.iter().any(|k| k.as_ref() == "combine_mode") {
            self.combine_mode = format!("{:?}", load_tasks_config().combine_mode);
            (Vec::new(), vec!["combine_mode"])
        } else {
            (Vec::new(), Vec::new())
        }
    }
}

pub struct AeroTasks {
    core: cosmic::app::Core,
    locales: Arc<[String]>,
    tx: Option<calloop::channel::Sender<WaylandRequest>>,
    config: TasksConfig,
    groups: Vec<TaskGroup>,
    active_workspaces: HashSet<ExtWorkspaceHandleV1>,
    urgent_workspaces: HashSet<ExtWorkspaceHandleV1>,
    hovered: Option<(usize, f32)>,
    hover_gen: u64,
    pending_preview_gen: Option<u64>,
    preview_popup: Option<PreviewPopup>,
    hovered_preview_win: Option<ExtForeignToplevelHandleV1>,
    popup_hovered: bool,
    peek_active: bool,
    jump_list: Option<JumpListPopup>,
    launch_flashes: HashMap<String, Instant>,
    /// Pinned taskbar icons waiting for their newly launched window to appear.
    pending_launches: PendingLaunches,
    /// Bounded Win7 orange attention/urgent state keyed by lowercased `app_id`.
    urgent_flashes: HashMap<String, Instant>,
    thumbnails: HashMap<ExtForeignToplevelHandleV1, image::Handle>,
    panel_height: u32,
    output_width: Option<u32>,
    modifiers: keyboard::Modifiers,
    last_pointer_x: Option<f32>,
    drag_state: Option<DragState>,
    reorder_anims: HashMap<String, ReorderSnapAnim>,
    settling_key: Option<String>,
    last_scroll_at: Option<Instant>,
    system_accent_rgb: [f32; 3],
    follow_cosmic_accent: bool,
}

fn win7_icon_override(app_id: &str) -> Option<&'static str> {
    let lower = app_id.to_lowercase();
    if lower.contains("cosmicfiles")
        || lower.contains("files")
        || lower.contains("dolphin")
        || lower.contains("nautilus")
    {
        Some("system-file-manager")
    } else if lower.contains("cosmicterm")
        || lower.contains("foot")
        || lower.contains("konsole")
        || lower.contains("term")
        || lower.contains("alacritty")
        || lower.contains("kitty")
        || lower.contains("wezterm")
    {
        Some("utilities-terminal")
    } else {
        None
    }
}

fn jump_list_item_style(selected: bool, disabled: bool) -> ButtonClass {
    let make = move |hovered: bool, pressed: bool| -> ButtonStyle {
        if disabled {
            return ButtonStyle {
                background: Some(Background::Color(Color::TRANSPARENT)),
                text_color: Some(Color::from_rgb8(138, 146, 156)),
                icon_color: Some(Color::from_rgb8(148, 156, 166)),
                border_radius: Radius::from(3.0),
                border_width: 0.0,
                border_color: Color::TRANSPARENT,
                ..Default::default()
            };
        }
        let (bg, border_color) = if pressed {
            (
                Some(Background::Color(Color::from_rgb8(181, 216, 250))),
                Color::from_rgb8(86, 157, 229),
            )
        } else if hovered || selected {
            (
                Some(Background::Gradient(Gradient::Linear(
                    Linear::new(Radians(PI)).add_stops([
                        ColorStop {
                            offset: 0.0,
                            color: Color::from_rgb8(232, 244, 255),
                        },
                        ColorStop {
                            offset: 1.0,
                            color: Color::from_rgb8(204, 228, 252),
                        },
                    ]),
                ))),
                Color::from_rgb8(126, 180, 234),
            )
        } else {
            (
                Some(Background::Color(Color::TRANSPARENT)),
                Color::TRANSPARENT,
            )
        };
        ButtonStyle {
            background: bg,
            text_color: Some(Color::from_rgb8(16, 28, 42)),
            icon_color: Some(Color::from_rgb8(16, 28, 42)),
            border_radius: Radius::from(3.0),
            border_width: if hovered || pressed || selected {
                1.0
            } else {
                0.0
            },
            border_color,
            ..Default::default()
        }
    };
    ButtonClass::Custom {
        active: Box::new(move |_, _| make(false, false)),
        disabled: Box::new(move |_| make(false, false)),
        hovered: Box::new(move |_, _| make(true, false)),
        pressed: Box::new(move |_, _| make(false, true)),
    }
}

fn sanitize_desktop_exec(exec: &str) -> String {
    exec.split_whitespace()
        .filter(|tok| {
            !matches!(
                *tok,
                "%f" | "%F"
                    | "%u"
                    | "%U"
                    | "%d"
                    | "%D"
                    | "%n"
                    | "%N"
                    | "%i"
                    | "%c"
                    | "%k"
                    | "%v"
                    | "%m"
            )
        })
        .collect::<Vec<_>>()
        .join(" ")
}

impl AeroTasks {
    fn resolve_desktop_entry(locales: &[String], app_id: &str) -> Option<DesktopEntryData> {
        let lower = app_id.to_lowercase();
        for path in fde::Iter::new(fde::default_paths()) {
            let Ok(de) = fde::DesktopEntry::from_path(path.clone(), Some(locales)) else {
                continue;
            };
            if de.appid.to_lowercase() == lower
                || de
                    .startup_wm_class()
                    .is_some_and(|wm| wm.to_lowercase() == lower)
            {
                let name = de
                    .name(locales)
                    .map(|c| c.into_owned())
                    .unwrap_or_else(|| de.appid.clone());
                let icon = de
                    .icon()
                    .map(fde::IconSource::from_unknown)
                    .unwrap_or_else(|| fde::IconSource::Name(app_id.to_string()));
                let desktop_actions = de
                    .actions()
                    .map(|actions| {
                        actions
                            .into_iter()
                            .filter_map(|action| {
                                let name = de.action_entry_localized(action, "Name", locales)?;
                                let exec = de.action_entry(action, "Exec")?;
                                Some(DesktopAction {
                                    name: name.to_string(),
                                    exec: exec.to_string(),
                                })
                            })
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                return Some(DesktopEntryData {
                    id: de.appid.clone(),
                    name,
                    wm_class: de.startup_wm_class().map(str::to_string),
                    exec: de.exec().map(str::to_string),
                    icon,
                    path: Some(path),
                    categories: Vec::new(),
                    desktop_actions,
                    mime_types: Vec::new(),
                    prefers_dgpu: de.prefers_non_default_gpu(),
                    working_directory: de.path().map(str::to_string),
                    terminal: de.terminal(),
                });
            }
        }
        None
    }

    fn compute_layout(&self, pm: &PanelMetrics) -> TaskbarLayoutPlan {
        let counts: Vec<usize> = self
            .groups
            .iter()
            .map(|g| g.visible_windows(&self.active_workspaces).len())
            .collect();
        let available_w = available_taskbar_width_px(self.output_width, pm);
        plan_taskbar_layout(
            self.config.combine_mode,
            &counts,
            pm.task_compact_w,
            pm.task_expanded_w,
            MIN_EXPANDED_BTN_W,
            GROUP_SPACING_PX,
            available_w,
        )
    }

    fn group_widths(&self, pm: &PanelMetrics, layout: &TaskbarLayoutPlan) -> Vec<f32> {
        let mut widths = Vec::with_capacity(self.groups.len());
        for (i, group) in self.groups.iter().enumerate() {
            let vis_count = group.visible_windows(&self.active_workspaces).len();
            let collapsed = layout.collapsed_groups.get(i).copied().unwrap_or(true);
            let w = if vis_count == 0 || !layout.labeled {
                pm.task_compact_w
            } else if collapsed {
                layout.button_width
            } else {
                layout.button_width * (vis_count as f32)
            };
            widths.push(w);
        }
        widths
    }

    fn group_x_spans(&self, pm: &PanelMetrics, layout: &TaskbarLayoutPlan) -> Vec<(f32, f32)> {
        compute_group_spans(&self.group_widths(pm, layout), GROUP_SPACING_PX)
    }

    fn upsert_window(&mut self, info: ToplevelInfo) {
        let norm_id = if info.app_id.is_empty() {
            "unknown".to_string()
        } else {
            info.app_id.clone()
        };
        let norm_lower = norm_id.to_lowercase();
        let is_active = TaskGroup::window_is_active(&info);
        if is_active {
            // Activating a window clears any orange urgent/attention glow on its group.
            self.urgent_flashes.remove(&norm_lower);
        } else if info
            .workspace
            .iter()
            .any(|ws| self.urgent_workspaces.contains(ws))
        {
            self.urgent_flashes
                .entry(norm_lower.clone())
                .or_insert_with(Instant::now);
        }

        if let Some(group) = self
            .groups
            .iter_mut()
            .find(|g| g.app_id.eq_ignore_ascii_case(&norm_id))
        {
            if let Some(idx) = group
                .windows
                .iter()
                .position(|w| w.foreign_toplevel == info.foreign_toplevel)
            {
                group.windows[idx] = info;
                if is_active {
                    group.last_active_idx = idx;
                }
            } else {
                let new_idx = group.windows.len();
                group.windows.push(info);
                if is_active {
                    group.last_active_idx = new_idx;
                }
                self.pending_launches.clear_on_window_open(&norm_id);
            }
            return;
        }

        self.pending_launches.clear_on_window_open(&norm_id);
        let entry = Self::resolve_desktop_entry(&self.locales, &norm_id);
        if let Some(ref e) = entry {
            self.pending_launches.clear_on_window_open(&e.id);
        }
        let icon_name = win7_icon_override(&norm_id)
            .map(str::to_string)
            .unwrap_or_else(|| match entry.as_ref().map(|e| &e.icon) {
                Some(fde::IconSource::Name(n)) if !n.is_empty() => n.clone(),
                _ => norm_id.clone(),
            });
        let display_name = entry
            .as_ref()
            .map(|e| e.name.clone())
            .unwrap_or_else(|| info.title.clone());
        let dominant_rgb = fallback_rgb_for_app_id(&norm_id);

        self.groups.push(TaskGroup {
            app_id: norm_id,
            display_name,
            icon_name,
            dominant_rgb,
            pinned: false,
            desktop_entry: entry,
            windows: vec![info],
            last_active_idx: 0,
        });
    }

    fn remove_window(&mut self, handle: &ExtForeignToplevelHandleV1) {
        self.thumbnails.remove(handle);
        if self.hovered_preview_win.as_ref() == Some(handle) {
            self.hovered_preview_win = None;
            self.clear_peek_if_active();
        }
        for g in &mut self.groups {
            if let Some(pos) = g.windows.iter().position(|w| &w.foreign_toplevel == handle) {
                g.windows.remove(pos);
                if g.windows.is_empty() {
                    g.last_active_idx = 0;
                    self.urgent_flashes.remove(&g.app_id.to_lowercase());
                } else if g.last_active_idx >= g.windows.len() {
                    g.last_active_idx = g.windows.len() - 1;
                }
            }
        }
        self.groups.retain(|g| g.pinned || !g.windows.is_empty());
        if let Some(drag) = self.drag_state.as_mut() {
            if let Some(idx) = self
                .groups
                .iter()
                .position(|g| g.app_id.eq_ignore_ascii_case(&drag.app_key))
            {
                drag.group_idx = idx;
            } else {
                self.drag_state = None;
            }
        }
    }

    fn sync_pins(&mut self, pins: Vec<String>) {
        let had_anims = !self.reorder_anims.is_empty();
        let (pm_before, keys_before, spans_before) = if had_anims {
            let pm = PanelMetrics::for_height(self.panel_height);
            let layout = self.compute_layout(&pm);
            let spans = self.group_x_spans(&pm, &layout);
            let keys: Vec<String> = self
                .groups
                .iter()
                .map(|g| g.app_id.to_lowercase())
                .collect();
            (Some(pm), keys, spans)
        } else {
            (None, Vec::new(), Vec::new())
        };

        for g in &mut self.groups {
            g.pinned = pins.iter().any(|p| p.eq_ignore_ascii_case(&g.app_id));
        }
        self.groups.retain(|g| g.pinned || !g.windows.is_empty());
        for pin in &pins {
            if !self
                .groups
                .iter()
                .any(|g| g.app_id.eq_ignore_ascii_case(pin))
            {
                let entry = Self::resolve_desktop_entry(&self.locales, pin);
                let icon_name = win7_icon_override(pin)
                    .map(str::to_string)
                    .unwrap_or_else(|| match entry.as_ref().map(|e| &e.icon) {
                        Some(fde::IconSource::Name(n)) if !n.is_empty() => n.clone(),
                        _ => pin.clone(),
                    });
                let display_name = entry
                    .as_ref()
                    .map(|e| e.name.clone())
                    .unwrap_or_else(|| pin.clone());
                let insert_at = self
                    .groups
                    .iter()
                    .rposition(|g| g.pinned)
                    .map(|idx| idx + 1)
                    .unwrap_or(0);
                self.groups.insert(
                    insert_at,
                    TaskGroup {
                        app_id: pin.clone(),
                        display_name,
                        icon_name,
                        dominant_rgb: fallback_rgb_for_app_id(pin),
                        pinned: true,
                        desktop_entry: entry,
                        windows: Vec::new(),
                        last_active_idx: 0,
                    },
                );
            }
        }
        reconcile_pinned_slots(&mut self.groups, &pins, |g| g.app_id.as_str(), |g| g.pinned);

        if let Some(pm) = pm_before {
            let keys_after: Vec<String> = self
                .groups
                .iter()
                .map(|g| g.app_id.to_lowercase())
                .collect();
            self.reorder_anims
                .retain(|k, _| keys_after.iter().any(|after| after == k));
            if let Some(sk) = &self.settling_key
                && !self.reorder_anims.contains_key(sk)
            {
                self.settling_key = None;
            }
            let layout_after = self.compute_layout(&pm);
            let spans_after = self.group_x_spans(&pm, &layout_after);
            retarget_displaced_anims(
                &mut self.reorder_anims,
                &keys_before,
                &spans_before,
                &keys_after,
                &spans_after,
                "",
                Instant::now(),
            );
        }
    }

    fn persist_reordered_pins(&self) {
        let pinned_order: Vec<String> = self
            .groups
            .iter()
            .filter(|g| g.pinned)
            .map(|g| g.app_id.clone())
            .collect();
        let existing = load_pinned_tasks();
        let unchanged = existing.len() == pinned_order.len()
            && existing
                .iter()
                .zip(pinned_order.iter())
                .all(|(a, b)| a.eq_ignore_ascii_case(b));
        if !unchanged {
            let _ = save_pinned_tasks(&pinned_order);
        }
    }

    fn trigger_launch_flash(&mut self, app_id: &str) {
        self.launch_flashes
            .insert(app_id.to_lowercase(), Instant::now());
    }

    fn flash_intensity_for(&self, app_id: &str) -> f32 {
        let Some(started) = self.launch_flashes.get(&app_id.to_lowercase()) else {
            return 0.0;
        };
        launch_flash_intensity(started.elapsed().as_millis() as u64)
    }

    fn urgent_intensity_for(&self, app_id: &str) -> f32 {
        let Some(started) = self.urgent_flashes.get(&app_id.to_lowercase()) else {
            return 0.0;
        };
        urgent_flash_intensity(started.elapsed().as_millis() as u64)
    }

    fn has_active_urgent_anim(&self) -> bool {
        self.urgent_flashes
            .values()
            .any(|started| urgent_flash_is_animating(started.elapsed().as_millis() as u64))
    }

    fn clear_peek_if_active(&mut self) {
        if self.peek_active {
            self.peek_active = false;
            send_peek_clear();
        }
    }

    fn close_preview_popup(&mut self) -> app::Task<Message> {
        self.clear_peek_if_active();
        self.hovered_preview_win = None;
        self.popup_hovered = false;
        self.pending_preview_gen = None;
        self.thumbnails.clear();
        if let Some(prev) = self.preview_popup.take() {
            surface::surface_task(surface::action::destroy_popup(prev.id))
        } else {
            Task::none()
        }
    }

    fn close_jump_list(&mut self) -> app::Task<Message> {
        if let Some(jl) = self.jump_list.take() {
            surface::surface_task(surface::action::destroy_popup(jl.id))
        } else {
            Task::none()
        }
    }

    fn open_preview_popup(
        &mut self,
        group_idx: usize,
        _win_idx: Option<usize>,
        anchor_x: i32,
        btn_w: i32,
    ) -> app::Task<Message> {
        let Some(group) = self.groups.get(group_idx) else {
            return Task::none();
        };
        let vis = group.visible_windows(&self.active_workspaces);
        if vis.is_empty() {
            return Task::none();
        }
        let app_id = group.app_id.clone();
        let layout = compute_preview_layout(vis.len(), self.output_width);
        let handles: Vec<ExtForeignToplevelHandleV1> = vis
            .into_iter()
            .take(layout.visible_count)
            .map(|(_, w)| w.foreign_toplevel.clone())
            .collect();
        if handles.is_empty() {
            return Task::none();
        }
        if let Some(tx) = &self.tx {
            let _ = tx.send(WaylandRequest::CaptureOnce(handles.clone()));
        }

        let count = handles.len();
        if let Some(prev) = self.preview_popup.as_mut()
            && prev.app_id.eq_ignore_ascii_case(&app_id)
            && prev.window_count == count
        {
            prev.group_idx = group_idx;
            return Task::none();
        }

        // Preserve cached thumbnails for any surviving windows when resizing an open group preview.
        let preserved_thumbs: HashMap<ExtForeignToplevelHandleV1, image::Handle> = handles
            .iter()
            .filter_map(|h| self.thumbnails.get(h).map(|img| (h.clone(), img.clone())))
            .collect();
        let was_popup_hovered = self.popup_hovered;
        let close_prev = self.close_preview_popup();
        self.thumbnails = preserved_thumbs;
        self.popup_hovered = was_popup_hovered;

        let popup_w = layout.popup_w.round() as u32;
        let popup_h = layout.popup_h.round() as u32;
        let bar_h = PanelMetrics::for_height(self.panel_height).bar_h.round() as i32;

        let open_task = surface::surface_task(surface::action::app_popup(
            |_| surface::action::LiveSettings {
                blur: Some(false),
                ..Default::default()
            },
            move |app: &mut Self| {
                let new_id = window::Id::unique();
                app.preview_popup = Some(PreviewPopup {
                    id: new_id,
                    group_idx,
                    app_id: app_id.clone(),
                    anchor_x,
                    btn_w,
                    window_count: count,
                });
                let mut settings = app.core.applet.get_popup_settings(
                    app.core.main_window_id().unwrap(),
                    new_id,
                    Some((popup_w, popup_h)),
                    None,
                    None,
                );
                settings.grab = false;
                settings.positioner.size_limits = Limits::NONE
                    .min_width(popup_w as f32)
                    .max_width(popup_w as f32)
                    .min_height(popup_h as f32)
                    .max_height(popup_h as f32);
                settings.positioner.anchor = Anchor::Top;
                settings.positioner.gravity = Gravity::Top;
                settings.positioner.offset = (0, TASKBAR_POPUP_GAP_PX);
                settings.positioner.anchor_rect = Rectangle {
                    x: anchor_x,
                    y: 0,
                    width: btn_w.max(30),
                    height: bar_h,
                };
                settings
            },
            None,
        ));
        Task::batch([close_prev, open_task])
    }

    /// Reconciles an open preview popup after windows open or close so closing a window from the
    /// preview resizes the shared glass container cleanly or dismisses it when the last window closes.
    fn sync_preview_popup_after_window_change(&mut self) -> app::Task<Message> {
        let Some(prev) = self.preview_popup.clone() else {
            return Task::none();
        };
        let Some((new_group_idx, vis_len)) = self
            .groups
            .iter()
            .enumerate()
            .find(|(_, g)| g.app_id.eq_ignore_ascii_case(&prev.app_id))
            .map(|(idx, g)| (idx, g.visible_windows(&self.active_workspaces).len()))
        else {
            return self.close_preview_popup();
        };
        if vis_len == 0 {
            return self.close_preview_popup();
        }
        let new_visible = compute_preview_layout(vis_len, self.output_width).visible_count;
        if new_visible != prev.window_count {
            return self.open_preview_popup(new_group_idx, None, prev.anchor_x, prev.btn_w);
        }
        if let Some(active_prev) = self.preview_popup.as_mut() {
            active_prev.group_idx = new_group_idx;
        }
        Task::none()
    }

    fn schedule_preview_delay(
        &mut self,
        group_idx: usize,
        win_idx: Option<usize>,
        anchor_x: i32,
        btn_w: i32,
    ) -> app::Task<Message> {
        let Some(group) = self.groups.get(group_idx) else {
            return Task::none();
        };
        if group.visible_windows(&self.active_workspaces).is_empty()
            || !should_allow_hover_preview(
                self.drag_state.is_some(),
                self.jump_list.is_some(),
                true,
            )
        {
            return Task::none();
        }
        // If a preview is already open for another button, switch immediately like Windows 7
        if self.preview_popup.is_some() {
            return self.open_preview_popup(group_idx, win_idx, anchor_x, btn_w);
        }
        self.hover_gen = self.hover_gen.wrapping_add(1);
        let token = self.hover_gen;
        self.pending_preview_gen = Some(token);
        Task::perform(
            async move {
                tokio::time::sleep(Duration::from_millis(HOVER_PREVIEW_DELAY_MS)).await;
            },
            move |_| {
                cosmic::Action::App(Message::PreviewDelayElapsed {
                    group_idx,
                    win_idx,
                    anchor_x,
                    btn_w,
                    token,
                })
            },
        )
    }

    fn schedule_close_grace(&mut self) -> app::Task<Message> {
        if self.preview_popup.is_none() || self.popup_hovered {
            return Task::none();
        }
        self.hover_gen = self.hover_gen.wrapping_add(1);
        let token = self.hover_gen;
        Task::perform(
            async move {
                tokio::time::sleep(Duration::from_millis(HOVER_CLOSE_GRACE_MS)).await;
            },
            move |_| cosmic::Action::App(Message::ClosePreviewIfUnhovered(token)),
        )
    }

    fn spawn_group_entry(&mut self, idx: usize) -> app::Task<Message> {
        let Some((app_id, pinned, entry)) = self
            .groups
            .get(idx)
            .map(|g| (g.app_id.clone(), g.pinned, g.desktop_entry.clone()))
        else {
            return Task::none();
        };
        self.trigger_launch_flash(&app_id);
        let timeout_task = if pinned {
            let token = self
                .pending_launches
                .mark_launching(&app_id, Instant::now());
            let app_key = app_id.to_lowercase();
            Task::perform(
                async move {
                    tokio::time::sleep(Duration::from_millis(LAUNCH_PENDING_TIMEOUT_MS)).await;
                },
                move |_| {
                    cosmic::Action::App(Message::LaunchTimeout {
                        app_key: app_key.clone(),
                        token,
                    })
                },
            )
        } else {
            Task::none()
        };
        let Some(entry) = entry else {
            return timeout_task;
        };
        tokio::spawn(async move {
            let Ok(conn) = zbus::Connection::session().await else {
                return;
            };
            let _ =
                cosmic_launch::spawn(&conn, &entry, None, &[], None, Vec::new(), &[] as &[String])
                    .await;
        });
        timeout_task
    }

    /// Cycles focus through the visible windows of `group_idx` (`forward = true` for next,
    /// `false` for previous). Used by `Ctrl+Click`, mouse-wheel scroll, and `Win+1..9`.
    fn cycle_group_window(&mut self, group_idx: usize, forward: bool) {
        let Some(group) = self.groups.get_mut(group_idx) else {
            return;
        };
        let vis = group.visible_windows(&self.active_workspaces);
        if vis.is_empty() {
            return;
        }
        let cur_pos = vis
            .iter()
            .position(|(_, w)| TaskGroup::window_is_active(w))
            .or_else(|| vis.iter().position(|(i, _)| *i == group.last_active_idx));
        let next_pos = match cur_pos {
            Some(pos) => {
                if forward {
                    (pos + 1) % vis.len()
                } else {
                    (pos + vis.len() - 1) % vis.len()
                }
            }
            None => 0,
        };
        let (next_win_idx, next_win) = vis[next_pos];
        let handle = next_win.foreign_toplevel.clone();
        group.last_active_idx = next_win_idx;
        if let Some(tx) = &self.tx {
            let _ = tx.send(WaylandRequest::Activate(handle));
        }
    }

    fn execute_slot_click(
        &mut self,
        group_idx: usize,
        win_idx: Option<usize>,
        anchor_x: i32,
        btn_w: i32,
    ) -> app::Task<Message> {
        self.hover_gen = self.hover_gen.wrapping_add(1);
        self.pending_preview_gen = None;
        let close_jl = self.close_jump_list();

        // Shift+Click: launch a new instance of that app (Windows 7 convention).
        if self.modifiers.shift() {
            let close_prev = self.close_preview_popup();
            let launch_task = self.spawn_group_entry(group_idx);
            return Task::batch([close_jl, close_prev, launch_task]);
        }

        let vis_len = self
            .groups
            .get(group_idx)
            .map(|g| g.visible_windows(&self.active_workspaces).len())
            .unwrap_or(0);

        // Ctrl+Click on a running group: cycle focus through windows in that group.
        if self.modifiers.control() && vis_len > 0 {
            let close_prev = self.close_preview_popup();
            self.cycle_group_window(group_idx, true);
            return Task::batch([close_jl, close_prev]);
        }

        // Clicking a collapsed multi-window group opens/toggles its thumbnail preview strip
        // instead of jumping straight to window 0 (Windows 7 convention).
        if win_idx.is_none() && vis_len >= 2 {
            let same_open = self
                .preview_popup
                .as_ref()
                .is_some_and(|p| p.group_idx == group_idx);
            if same_open {
                let close_prev = self.close_preview_popup();
                return Task::batch([close_jl, close_prev]);
            }
            let open_prev = self.open_preview_popup(group_idx, None, anchor_x, btn_w);
            return Task::batch([close_jl, open_prev]);
        }

        let close_prev = self.close_preview_popup();
        let action = self.groups.get(group_idx).map(|group| {
            let vis = group.visible_windows(&self.active_workspaces);
            if vis.is_empty() {
                None
            } else if let Some(wi) = win_idx {
                group
                    .windows
                    .get(wi)
                    .map(|w| (w.foreign_toplevel.clone(), TaskGroup::window_is_active(w)))
            } else {
                vis.first()
                    .map(|(_, w)| (w.foreign_toplevel.clone(), TaskGroup::window_is_active(w)))
            }
        });

        let launch_task = match action {
            Some(None) => self.spawn_group_entry(group_idx),
            Some(Some((handle, is_active))) => {
                if let Some(tx) = &self.tx {
                    if is_active {
                        let _ = tx.send(WaylandRequest::Minimize(handle));
                    } else {
                        let _ = tx.send(WaylandRequest::Activate(handle));
                    }
                }
                Task::none()
            }
            None => Task::none(),
        };
        Task::batch([close_jl, close_prev, launch_task])
    }

    fn activate_numbered_slot(&mut self, slot_1based: usize) -> app::Task<Message> {
        let Some(idx) = slot_1based.checked_sub(1) else {
            return Task::none();
        };
        let Some(group) = self.groups.get(idx) else {
            return Task::none();
        };
        let vis = group.visible_windows(&self.active_workspaces);
        if vis.is_empty() {
            return self.spawn_group_entry(idx);
        } else if vis.len() == 1 {
            let (_, w) = vis[0];
            let handle = w.foreign_toplevel.clone();
            let active = TaskGroup::window_is_active(w);
            if let Some(tx) = &self.tx {
                if active {
                    let _ = tx.send(WaylandRequest::Minimize(handle));
                } else {
                    let _ = tx.send(WaylandRequest::Activate(handle));
                }
            }
        } else {
            self.cycle_group_window(idx, true);
        }
        Task::none()
    }

    fn is_dragging(&self) -> bool {
        self.drag_state.as_ref().is_some_and(|d| d.dragging)
    }

    fn update_drag_position(&mut self, x: f32) -> app::Task<Message> {
        self.last_pointer_x = Some(x);
        let Some(drag) = self.drag_state.as_mut() else {
            return Task::none();
        };
        drag.current_x = x;
        let just_started =
            !drag.dragging && (drag.current_x - drag.press_x).abs() >= DRAG_THRESHOLD_PX;
        if just_started {
            drag.dragging = true;
        }
        if !drag.dragging {
            return Task::none();
        }

        let drag_app_key = drag.app_key.clone();
        let mut grab_offset_x = drag.grab_offset_x;
        let caught_anim = drag.caught_anim;
        let cur_x = drag.current_x;
        let Some(drag_idx) = self
            .groups
            .iter()
            .position(|g| g.app_id.eq_ignore_ascii_case(&drag_app_key))
        else {
            self.drag_state = None;
            return Task::none();
        };
        if let Some(d) = self.drag_state.as_mut() {
            d.group_idx = drag_idx;
        }

        let pm = PanelMetrics::for_height(self.panel_height);
        let layout_before = self.compute_layout(&pm);
        let widths_before = self.group_widths(&pm, &layout_before);
        let spans_before = compute_group_spans(&widths_before, GROUP_SPACING_PX);
        let taskbar_right = spans_total_width(&spans_before);
        let Some(&dragged_w) = widths_before.get(drag_idx) else {
            return Task::none();
        };

        if just_started {
            self.hovered = None;
            self.pending_preview_gen = None;
            self.settling_key = None;
            // If caught mid-flight (even if the animation expired before crossing the threshold)
            // or newly animated before drag start, re-anchor grab_offset_x to the button's live
            // visual_x so handoff has zero jump.
            let live_offset = self
                .reorder_anims
                .remove(&drag_app_key)
                .map(|a| a.current_offset(Instant::now()))
                .unwrap_or(0.0);
            if (caught_anim || live_offset.abs() >= 0.01)
                && let Some(&(slot_x, _)) = spans_before.get(drag_idx)
            {
                let max_left = (taskbar_right - dragged_w).max(0.0);
                let visual_x_now = (slot_x + live_offset).clamp(0.0, max_left);
                grab_offset_x = (cur_x - visual_x_now).clamp(0.0, dragged_w);
                if let Some(d) = self.drag_state.as_mut() {
                    d.grab_offset_x = grab_offset_x;
                }
            }
        }

        let drag_left = clamped_drag_left(cur_x, grab_offset_x, dragged_w, taskbar_right);
        let target_idx = resolve_drag_swaps(
            &widths_before,
            GROUP_SPACING_PX,
            drag_idx,
            drag_left,
            SWAP_HYSTERESIS_PX,
        );
        if target_idx != drag_idx && target_idx < self.groups.len() {
            let keys_before: Vec<String> = self
                .groups
                .iter()
                .map(|g| g.app_id.to_lowercase())
                .collect();
            let item = self.groups.remove(drag_idx);
            self.groups.insert(target_idx, item);

            let layout_after = self.compute_layout(&pm);
            let spans_after = self.group_x_spans(&pm, &layout_after);
            let keys_after: Vec<String> = self
                .groups
                .iter()
                .map(|g| g.app_id.to_lowercase())
                .collect();

            retarget_displaced_anims(
                &mut self.reorder_anims,
                &keys_before,
                &spans_before,
                &keys_after,
                &spans_after,
                &drag_app_key,
                Instant::now(),
            );
            if let Some(d) = self.drag_state.as_mut() {
                d.group_idx = target_idx;
            }
        }

        if just_started {
            let t1 = self.close_preview_popup();
            let t2 = self.close_jump_list();
            return Task::batch([t1, t2]);
        }
        Task::none()
    }

    fn finish_drag(&mut self, drag: DragState) {
        let now = Instant::now();
        let pm = PanelMetrics::for_height(self.panel_height);
        let layout = self.compute_layout(&pm);
        let spans = self.group_x_spans(&pm, &layout);
        let taskbar_right = spans_total_width(&spans);
        if let Some(idx) = self
            .groups
            .iter()
            .position(|g| g.app_id.eq_ignore_ascii_case(&drag.app_key))
            && let Some(&(final_slot_x, final_slot_x1)) = spans.get(idx)
        {
            let dragged_w = final_slot_x1 - final_slot_x;
            let drag_visual_x =
                clamped_drag_left(drag.current_x, drag.grab_offset_x, dragged_w, taskbar_right);
            if start_release_snap(
                &mut self.reorder_anims,
                &drag.app_key,
                drag_visual_x,
                final_slot_x,
                now,
            ) {
                self.settling_key = Some(drag.app_key);
            } else {
                self.settling_key = None;
            }
        }
        self.persist_reordered_pins();
    }

    fn view_preview_popup(&self, prev: &PreviewPopup) -> Element<'_, Message> {
        let Some(group) = self
            .groups
            .get(prev.group_idx)
            .filter(|g| g.app_id.eq_ignore_ascii_case(&prev.app_id))
            .or_else(|| {
                self.groups
                    .iter()
                    .find(|g| g.app_id.eq_ignore_ascii_case(&prev.app_id))
            })
        else {
            return widget::space::horizontal().into();
        };

        // Crisp Win7 Aero glossy red close button (~28% smaller, inset top-right of thumbnail).
        let close_btn_style = || -> ButtonClass {
            let make = |hovered: bool, pressed: bool| -> ButtonStyle {
                if pressed {
                    ButtonStyle {
                        background: Some(Background::Gradient(Gradient::Linear(
                            Linear::new(Radians(PI)).add_stops([
                                ColorStop {
                                    offset: 0.0,
                                    color: Color::from_rgb8(204, 72, 46),
                                },
                                ColorStop {
                                    offset: 0.48,
                                    color: Color::from_rgb8(168, 36, 18),
                                },
                                ColorStop {
                                    offset: 1.0,
                                    color: Color::from_rgb8(186, 48, 24),
                                },
                            ]),
                        ))),
                        text_color: Some(Color::WHITE),
                        icon_color: Some(Color::WHITE),
                        border_radius: Radius::from(2.5),
                        border_width: 1.0,
                        border_color: Color::from_rgb8(102, 22, 12),
                        shadow_offset: Vector::new(0.0, 0.0),
                        ..Default::default()
                    }
                } else if hovered {
                    ButtonStyle {
                        background: Some(Background::Gradient(Gradient::Linear(
                            Linear::new(Radians(PI)).add_stops([
                                ColorStop {
                                    offset: 0.0,
                                    color: Color::from_rgb8(251, 157, 139),
                                },
                                ColorStop {
                                    offset: 0.46,
                                    color: Color::from_rgb8(238, 109, 86),
                                },
                                ColorStop {
                                    offset: 0.50,
                                    color: Color::from_rgb8(212, 40, 9),
                                },
                                ColorStop {
                                    offset: 1.0,
                                    color: Color::from_rgb8(232, 72, 34),
                                },
                            ]),
                        ))),
                        text_color: Some(Color::WHITE),
                        icon_color: Some(Color::WHITE),
                        border_radius: Radius::from(2.5),
                        border_width: 1.0,
                        border_color: Color::from_rgba(1.0, 0.86, 0.78, 0.92),
                        shadow_offset: Vector::new(0.0, 0.0),
                        ..Default::default()
                    }
                } else {
                    ButtonStyle {
                        background: Some(Background::Gradient(Gradient::Linear(
                            Linear::new(Radians(PI)).add_stops([
                                ColorStop {
                                    offset: 0.0,
                                    color: Color::from_rgba(0.88, 0.54, 0.48, 0.82),
                                },
                                ColorStop {
                                    offset: 0.48,
                                    color: Color::from_rgba(0.81, 0.34, 0.25, 0.86),
                                },
                                ColorStop {
                                    offset: 1.0,
                                    color: Color::from_rgba(0.76, 0.24, 0.16, 0.84),
                                },
                            ]),
                        ))),
                        text_color: Some(Color::WHITE),
                        icon_color: Some(Color::WHITE),
                        border_radius: Radius::from(2.5),
                        border_width: 1.0,
                        border_color: Color::from_rgba(0.32, 0.06, 0.04, 0.72),
                        shadow_offset: Vector::new(0.0, 0.0),
                        ..Default::default()
                    }
                }
            };
            ButtonClass::Custom {
                active: Box::new(move |_, _| make(false, false)),
                disabled: Box::new(move |_| make(false, false)),
                hovered: Box::new(move |_, _| make(true, false)),
                pressed: Box::new(move |_, _| make(false, true)),
            }
        };

        let vis = group.visible_windows(&self.active_workspaces);
        if vis.is_empty() {
            return widget::space::horizontal().into();
        }
        let layout = compute_preview_layout(vis.len(), self.output_width);
        let fallback_icon_sz = if layout.thumb_w < 140.0 { 36 } else { 48 };

        let mut cards: Vec<Element<'_, Message>> = Vec::with_capacity(layout.visible_count);
        for (_, win) in vis.into_iter().take(layout.visible_count) {
            let title = if win.title.is_empty() {
                group.display_name.clone()
            } else {
                win.title.clone()
            };
            let handle = win.foreign_toplevel.clone();
            let enter_handle = win.foreign_toplevel.clone();
            let exit_handle = win.foreign_toplevel.clone();
            let close_handle = win.foreign_toplevel.clone();
            let middle_close_handle = win.foreign_toplevel.clone();
            let peek_id = win.identifier.clone();
            let peek_app_id = win.app_id.clone();
            let peek_title = win.title.clone();

            let is_active = TaskGroup::window_is_active(win);
            let is_hovered = self.hovered_preview_win.as_ref() == Some(&win.foreign_toplevel);
            let visual = preview_card_visual(is_active, is_hovered);

            let title_shadow = container(
                widget::text::text(title.clone())
                    .size(11.5)
                    .font(segoe_ui())
                    .wrapping(cosmic::iced::core::text::Wrapping::None)
                    .ellipsize(cosmic::iced::core::text::Ellipsize::End(
                        cosmic::iced::core::text::EllipsizeHeightLimit::Lines(1),
                    ))
                    .class(cosmic::theme::Text::Color(Color::from_rgba(
                        0.0, 0.0, 0.0, 0.65,
                    )))
                    .width(Length::Fill),
            )
            .padding(Padding::new(0.0).top(1.0).left(1.0))
            .width(Length::Fill);
            let title_fg = widget::text::text(title)
                .size(11.5)
                .font(segoe_ui())
                .wrapping(cosmic::iced::core::text::Wrapping::None)
                .ellipsize(cosmic::iced::core::text::Ellipsize::End(
                    cosmic::iced::core::text::EllipsizeHeightLimit::Lines(1),
                ))
                .class(cosmic::theme::Text::Color(Color::WHITE))
                .width(Length::Fill);
            let title_stack = stack(vec![title_shadow.into(), title_fg.into()]).width(Length::Fill);

            // Keep app icon & full-width title above each thumbnail (close X sits inset inside thumbnail).
            let header = container(
                row::with_children(vec![
                    widget::icon::from_name(group.icon_name.as_str())
                        .size(16)
                        .icon()
                        .into(),
                    title_stack.into(),
                ])
                .spacing(5)
                .align_y(Vertical::Center),
            )
            .width(Length::Fill)
            .height(Length::Fixed(PREVIEW_HEADER_H))
            .align_y(Vertical::Center);

            let thumb_media: Element<'_, Message> =
                if let Some(img_handle) = self.thumbnails.get(&win.foreign_toplevel) {
                    image(img_handle.clone())
                        .width(Length::Fixed(layout.thumb_w))
                        .height(Length::Fixed(layout.thumb_h))
                        .into()
                } else {
                    container(
                        widget::icon::from_name(group.icon_name.as_str())
                            .size(fallback_icon_sz)
                            .icon(),
                    )
                    .width(Length::Fixed(layout.thumb_w))
                    .height(Length::Fixed(layout.thumb_h))
                    .align_x(Horizontal::Center)
                    .align_y(Vertical::Center)
                    .into()
                };

            let close_btn = widget::button::custom(
                container(
                    widget::icon::icon(
                        widget::icon::from_svg_bytes(PREVIEW_CLOSE_SVG).symbolic(false),
                    )
                    .size(PREVIEW_CLOSE_ICON_SIZE),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Horizontal::Center)
                .align_y(Vertical::Center),
            )
            .width(Length::Fixed(PREVIEW_CLOSE_BTN_SIZE))
            .height(Length::Fixed(PREVIEW_CLOSE_BTN_SIZE))
            .padding(0)
            .class(close_btn_style())
            .on_press(Message::CloseWindow(close_handle));

            let close_overlay = container(close_btn)
                .width(Length::Fixed(layout.thumb_w))
                .height(Length::Fixed(layout.thumb_h))
                .padding(
                    Padding::new(0.0)
                        .top(PREVIEW_CLOSE_INSET_PX)
                        .right(PREVIEW_CLOSE_INSET_PX),
                )
                .align_x(Horizontal::Right)
                .align_y(Vertical::Top);

            let thumb_stack = stack(vec![thumb_media, close_overlay.into()])
                .width(Length::Fixed(layout.thumb_w))
                .height(Length::Fixed(layout.thumb_h));

            let thumb_border_color = match visual {
                PreviewCardVisual::ActiveHovered => Color::from_rgba(0.76, 0.91, 1.0, 0.84),
                PreviewCardVisual::Active => Color::from_rgba(0.66, 0.86, 1.0, 0.72),
                PreviewCardVisual::Hovered => Color::from_rgba(0.88, 0.90, 0.92, 0.66),
                PreviewCardVisual::Normal => Color::from_rgba(1.0, 1.0, 1.0, 0.36),
            };
            let thumb_frame = container(thumb_stack)
                .padding(1)
                .class(ContainerClass::custom(move |_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(0.03, 0.08, 0.14, 0.45))),
                    border: Border {
                        color: thumb_border_color,
                        width: 1.0,
                        radius: Radius::from(2.0),
                    },
                    ..Default::default()
                }));

            let (card_bg, card_border) = match visual {
                PreviewCardVisual::ActiveHovered => (
                    Some(Background::Gradient(Gradient::Linear(
                        Linear::new(Radians(PI)).add_stops([
                            ColorStop {
                                offset: 0.0,
                                color: Color::from_rgba(0.96, 0.99, 1.0, 0.42),
                            },
                            ColorStop {
                                offset: 0.48,
                                color: Color::from_rgba(0.68, 0.86, 1.0, 0.25),
                            },
                            ColorStop {
                                offset: 1.0,
                                color: Color::from_rgba(0.58, 0.81, 0.98, 0.33),
                            },
                        ]),
                    ))),
                    Border {
                        color: Color::from_rgba(0.74, 0.90, 1.0, 0.95),
                        width: 1.0,
                        radius: Radius::from(4.0),
                    },
                ),
                PreviewCardVisual::Active => (
                    Some(Background::Gradient(Gradient::Linear(
                        Linear::new(Radians(PI)).add_stops([
                            ColorStop {
                                offset: 0.0,
                                color: Color::from_rgba(0.90, 0.96, 1.0, 0.34),
                            },
                            ColorStop {
                                offset: 0.48,
                                color: Color::from_rgba(0.55, 0.80, 1.0, 0.18),
                            },
                            ColorStop {
                                offset: 1.0,
                                color: Color::from_rgba(0.45, 0.74, 0.98, 0.26),
                            },
                        ]),
                    ))),
                    Border {
                        color: Color::from_rgba(0.56, 0.80, 1.0, 0.86),
                        width: 1.0,
                        radius: Radius::from(4.0),
                    },
                ),
                PreviewCardVisual::Hovered => (
                    Some(Background::Gradient(Gradient::Linear(
                        Linear::new(Radians(PI)).add_stops([
                            ColorStop {
                                offset: 0.0,
                                color: Color::from_rgba(0.94, 0.95, 0.96, 0.28),
                            },
                            ColorStop {
                                offset: 0.48,
                                color: Color::from_rgba(0.75, 0.78, 0.81, 0.17),
                            },
                            ColorStop {
                                offset: 1.0,
                                color: Color::from_rgba(0.66, 0.69, 0.73, 0.23),
                            },
                        ]),
                    ))),
                    Border {
                        color: Color::from_rgba(0.84, 0.86, 0.89, 0.82),
                        width: 1.0,
                        radius: Radius::from(4.0),
                    },
                ),
                PreviewCardVisual::Normal => (
                    Some(Background::Gradient(Gradient::Linear(
                        Linear::new(Radians(PI)).add_stops([
                            ColorStop {
                                offset: 0.0,
                                color: Color::from_rgba(1.0, 1.0, 1.0, 0.07),
                            },
                            ColorStop {
                                offset: 1.0,
                                color: Color::from_rgba(0.88, 0.94, 1.0, 0.03),
                            },
                        ]),
                    ))),
                    Border {
                        color: Color::from_rgba(1.0, 1.0, 1.0, 0.16),
                        width: 1.0,
                        radius: Radius::from(4.0),
                    },
                ),
            };

            let card = mouse_area(
                container(
                    column::with_children(vec![header.into(), thumb_frame.into()])
                        .spacing(PREVIEW_HEADER_SPACING),
                )
                .width(Length::Fixed(layout.card_w))
                .height(Length::Fixed(layout.card_h))
                .padding([5, 5, 5, 5])
                .class(ContainerClass::custom(move |_| container::Style {
                    background: card_bg,
                    border: card_border,
                    shadow: Shadow::default(),
                    ..Default::default()
                })),
            )
            .on_enter(Message::PeekCardEnter {
                handle: enter_handle,
                identifier: peek_id,
                app_id: peek_app_id,
                title: peek_title,
            })
            .on_exit(Message::PeekCardExit(exit_handle))
            .on_press(Message::ActivateWindow(handle))
            .on_middle_press(Message::CloseWindow(middle_close_handle));

            cards.push(card.into());
        }

        let flyout_accent = self.follow_cosmic_accent.then_some(self.system_accent_rgb);
        let inner_glass = container(row::with_children(cards).spacing(layout.card_gap))
            .padding(Padding {
                top: layout.inner_pad_v,
                right: layout.inner_pad_h,
                bottom: layout.inner_pad_v,
                left: layout.inner_pad_h,
            })
            .class(ContainerClass::custom(move |_| container::Style {
                background: Some(flyout_glass_background(flyout_accent)),
                border: Border {
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.58),
                    width: 1.0,
                    radius: Radius::from(6.0),
                },
                shadow: Shadow::default(),
                ..Default::default()
            }));
        container(inner_glass)
            .width(Length::Fixed(layout.popup_w))
            .height(Length::Fixed(layout.popup_h))
            .padding(1)
            .class(ContainerClass::custom(|_| container::Style {
                border: Border {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.62),
                    width: 1.0,
                    radius: Radius::from(7.0),
                },
                shadow: Shadow::default(),
                ..Default::default()
            }))
            .into()
    }

    fn view_window_menu_popup(&self, jl: &JumpListPopup) -> Element<'_, Message> {
        let Some(group) = self.groups.get(jl.group_idx) else {
            return widget::space::horizontal().into();
        };
        let target_win = jl.win_idx.and_then(|wi| group.windows.get(wi)).or_else(|| {
            group
                .foremost_visible_window(&self.active_workspaces)
                .map(|(_, w)| w)
        });
        let Some(win) = target_win else {
            return widget::space::horizontal().into();
        };

        let is_min = TaskGroup::window_is_minimized(win);
        let is_max = TaskGroup::window_is_maximized(win);
        let can_restore = is_min || is_max;
        let can_minimize = !is_min;
        let can_maximize = !is_max;

        let make_row = |svg: &'static [u8],
                        label: &'static str,
                        enabled: bool,
                        msg: Message|
         -> Element<'_, Message> {
            let btn = widget::button::custom(
                row::with_children(vec![
                    widget::icon::icon(widget::icon::from_svg_bytes(svg).symbolic(false))
                        .size(16)
                        .into(),
                    widget::text::text(label).size(11.5).font(segoe_ui()).into(),
                ])
                .spacing(8)
                .align_y(Vertical::Center),
            )
            .width(Length::Fill)
            .padding([5, 10])
            .class(jump_list_item_style(false, !enabled));
            if enabled {
                btn.on_press(msg).into()
            } else {
                btn.into()
            }
        };

        let divider = container(widget::space::horizontal().width(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fixed(1.0))
            .class(ContainerClass::custom(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb8(214, 229, 245))),
                ..Default::default()
            }));

        let rows: Vec<Element<'_, Message>> = vec![
            make_row(
                WM_RESTORE_SVG,
                "Restore",
                can_restore,
                Message::RestoreWindow(win.foreign_toplevel.clone()),
            ),
            make_row(
                WM_MINIMIZE_SVG,
                "Minimize",
                can_minimize,
                Message::MinimizeWindow(win.foreign_toplevel.clone()),
            ),
            make_row(
                WM_MAXIMIZE_SVG,
                "Maximize",
                can_maximize,
                Message::MaximizeWindow(win.foreign_toplevel.clone()),
            ),
            divider.into(),
            make_row(
                JL_CLOSE_SVG,
                "Close",
                true,
                Message::CloseWindow(win.foreign_toplevel.clone()),
            ),
        ];

        let white_card = container(column::with_children(rows).spacing(2).width(Length::Fill))
            .width(Length::Fill)
            .padding([5, 5, 5, 5])
            .class(ContainerClass::custom(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb8(245, 247, 250))),
                border: Border {
                    color: Color::from_rgb8(151, 151, 151),
                    width: 1.0,
                    radius: Radius::from(2.0),
                },
                ..Default::default()
            }));

        widget::autosize::autosize(
            container(white_card)
                .width(Length::Fixed(178.0))
                .height(Length::Shrink),
            WINDOW_MENU_AUTOSIZE_ID.clone(),
        )
        .limits(
            Limits::NONE
                .min_width(178.0)
                .max_width(178.0)
                .min_height(1.0)
                .max_height(320.0),
        )
        .into()
    }

    fn view_jump_list_popup(&self, jl: &JumpListPopup) -> Element<'_, Message> {
        if jl.mode == PopupMenuMode::WindowMenu {
            return self.view_window_menu_popup(jl);
        }
        let Some(group) = self.groups.get(jl.group_idx) else {
            return widget::space::horizontal().into();
        };

        let divider = || -> Element<'_, Message> {
            container(widget::space::horizontal().width(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fixed(1.0))
                .class(ContainerClass::custom(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgb8(214, 229, 245))),
                    ..Default::default()
                }))
                .into()
        };

        let mut rows: Vec<Element<'_, Message>> = Vec::new();

        // 1. Desktop Actions ([Desktop Action ...]) if present
        if let Some(entry) = &group.desktop_entry
            && !entry.desktop_actions.is_empty()
        {
            rows.push(
                container(
                    widget::text::text("Tasks")
                        .size(11.0)
                        .font(segoe_ui())
                        .class(cosmic::theme::Text::Color(Color::from_rgb8(11, 79, 138))),
                )
                .padding([2, 8])
                .into(),
            );
            for act in entry.desktop_actions.iter().take(6) {
                rows.push(
                    widget::button::custom(
                        row::with_children(vec![
                            widget::icon::icon(
                                widget::icon::from_svg_bytes(JL_TASK_SVG).symbolic(false),
                            )
                            .size(16)
                            .into(),
                            widget::text::text(act.name.clone())
                                .size(11.5)
                                .font(segoe_ui())
                                .wrapping(cosmic::iced::core::text::Wrapping::None)
                                .ellipsize(cosmic::iced::core::text::Ellipsize::End(
                                    cosmic::iced::core::text::EllipsizeHeightLimit::Lines(1),
                                ))
                                .into(),
                        ])
                        .spacing(8)
                        .align_y(Vertical::Center),
                    )
                    .width(Length::Fill)
                    .padding([5, 10])
                    .class(jump_list_item_style(false, false))
                    .on_press(Message::LaunchDesktopAction(act.exec.clone()))
                    .into(),
                );
            }
            rows.push(divider());
        }

        // 2. App name (launch new window)
        rows.push(
            widget::button::custom(
                row::with_children(vec![
                    widget::icon::from_name(group.icon_name.as_str())
                        .size(16)
                        .icon()
                        .into(),
                    widget::text::text(group.display_name.clone())
                        .size(11.5)
                        .font(segoe_ui())
                        .wrapping(cosmic::iced::core::text::Wrapping::None)
                        .ellipsize(cosmic::iced::core::text::Ellipsize::End(
                            cosmic::iced::core::text::EllipsizeHeightLimit::Lines(1),
                        ))
                        .into(),
                ])
                .spacing(8)
                .align_y(Vertical::Center),
            )
            .width(Length::Fill)
            .padding([5, 10])
            .class(jump_list_item_style(false, false))
            .on_press(Message::LaunchNewInstance(jl.group_idx))
            .into(),
        );

        // 3. Pin to taskbar / Unpin from taskbar (16x16 SVG pushpin aligns label with app row)
        let (pin_svg, pin_label) = if group.pinned {
            (JL_UNPIN_SVG, "Unpin this program from taskbar")
        } else {
            (JL_PIN_SVG, "Pin this program to taskbar")
        };
        rows.push(
            widget::button::custom(
                row::with_children(vec![
                    widget::icon::icon(widget::icon::from_svg_bytes(pin_svg).symbolic(false))
                        .size(16)
                        .into(),
                    widget::text::text(pin_label)
                        .size(11.5)
                        .font(segoe_ui())
                        .into(),
                ])
                .spacing(8)
                .align_y(Vertical::Center),
            )
            .width(Length::Fill)
            .padding([5, 10])
            .class(jump_list_item_style(false, false))
            .on_press(Message::TogglePinApp(group.app_id.clone()))
            .into(),
        );

        // 4. Close window / Close all windows (16x16 SVG × aligns label with app row)
        let vis_count = group.visible_windows(&self.active_workspaces).len();
        if vis_count > 0 {
            let close_label = if jl.win_idx.is_some() || vis_count == 1 {
                "Close window"
            } else {
                "Close all windows"
            };
            rows.push(
                widget::button::custom(
                    row::with_children(vec![
                        widget::icon::icon(
                            widget::icon::from_svg_bytes(JL_CLOSE_SVG).symbolic(false),
                        )
                        .size(16)
                        .into(),
                        widget::text::text(close_label)
                            .size(11.5)
                            .font(segoe_ui())
                            .into(),
                    ])
                    .spacing(8)
                    .align_y(Vertical::Center),
                )
                .width(Length::Fill)
                .padding([5, 10])
                .class(jump_list_item_style(false, false))
                .on_press(Message::CloseGroupWindows(jl.group_idx, jl.win_idx))
                .into(),
            );
        }

        let white_card = container(column::with_children(rows).spacing(3).width(Length::Fill))
            .width(Length::Fill)
            .padding([6, 6, 6, 6])
            .class(ContainerClass::custom(|_| container::Style {
                background: Some(Background::Color(Color::WHITE)),
                border: Border {
                    color: Color::from_rgb8(75, 100, 120),
                    width: 1.0,
                    radius: Radius::from(4.0),
                },
                ..Default::default()
            }));

        let flyout_accent = self.follow_cosmic_accent.then_some(self.system_accent_rgb);
        let inner_glass =
            container(white_card)
                .width(Length::Fill)
                .padding(6)
                .class(ContainerClass::custom(move |_| container::Style {
                    background: Some(flyout_glass_background(flyout_accent)),
                    border: Border {
                        color: Color::from_rgba(1.0, 1.0, 1.0, 0.58),
                        width: 1.0,
                        radius: Radius::from(6.0),
                    },
                    ..Default::default()
                }));
        let card = container(inner_glass)
            .width(Length::Fixed(242.0))
            .height(Length::Shrink)
            .padding(1)
            .class(ContainerClass::custom(|_| container::Style {
                border: Border {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.62),
                    width: 1.0,
                    radius: Radius::from(7.0),
                },
                shadow: Shadow::default(),
                ..Default::default()
            }));

        widget::autosize::autosize(card, JUMP_LIST_AUTOSIZE_ID.clone())
            .limits(
                Limits::NONE
                    .min_width(242.0)
                    .max_width(242.0)
                    .min_height(1.0)
                    .max_height(600.0),
            )
            .into()
    }
}

impl cosmic::Application for AeroTasks {
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = "com.aerospace.AeroTasks";

    fn core(&self) -> &cosmic::app::Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut cosmic::app::Core {
        &mut self.core
    }

    fn init(core: cosmic::app::Core, _flags: ()) -> (Self, app::Task<Message>) {
        let locales_vec = fde::get_languages_from_env();
        let initial_pins = load_pinned_tasks();
        let config = load_tasks_config();
        let mut groups = Vec::new();
        for pin in initial_pins {
            let entry = Self::resolve_desktop_entry(&locales_vec, &pin);
            let icon_name = win7_icon_override(&pin)
                .map(str::to_string)
                .unwrap_or_else(|| match entry.as_ref().map(|e| &e.icon) {
                    Some(fde::IconSource::Name(n)) if !n.is_empty() => n.clone(),
                    _ => pin.clone(),
                });
            let display_name = entry
                .as_ref()
                .map(|e| e.name.clone())
                .unwrap_or_else(|| pin.clone());
            groups.push(TaskGroup {
                app_id: pin.clone(),
                display_name,
                icon_name,
                dominant_rgb: fallback_rgb_for_app_id(&pin),
                pinned: true,
                desktop_entry: entry,
                windows: Vec::new(),
                last_active_idx: 0,
            });
        }
        let sys_theme = cosmic::theme::system_preference();
        let initial_accent_rgb = system_accent_rgb(sys_theme.cosmic());
        (
            Self {
                core,
                locales: Arc::from(locales_vec),
                tx: None,
                config,
                groups,
                active_workspaces: HashSet::new(),
                urgent_workspaces: HashSet::new(),
                hovered: None,
                hover_gen: 0,
                pending_preview_gen: None,
                preview_popup: None,
                hovered_preview_win: None,
                popup_hovered: false,
                peek_active: false,
                jump_list: None,
                launch_flashes: HashMap::new(),
                pending_launches: PendingLaunches::default(),
                urgent_flashes: HashMap::new(),
                thumbnails: HashMap::new(),
                panel_height: panel_height_px(),
                output_width: None,
                modifiers: keyboard::Modifiers::empty(),
                last_pointer_x: None,
                drag_state: None,
                reorder_anims: HashMap::new(),
                settling_key: None,
                last_scroll_at: None,
                system_accent_rgb: initial_accent_rgb,
                follow_cosmic_accent: load_follow_cosmic_accent(),
            },
            cosmic::command::set_theme(win7_light_menu_theme()),
        )
    }

    fn system_theme_update(
        &mut self,
        _keys: &[&'static str],
        new_theme: &cosmic::cosmic_theme::Theme,
    ) -> app::Task<Message> {
        self.system_accent_rgb = system_accent_rgb(new_theme);
        self.follow_cosmic_accent = load_follow_cosmic_accent();
        cosmic::command::set_theme(win7_light_menu_theme())
    }

    fn system_theme_mode_update(
        &mut self,
        _keys: &[&'static str],
        _new_theme: &cosmic::cosmic_theme::ThemeMode,
    ) -> app::Task<Message> {
        let sys = cosmic::theme::system_preference();
        self.system_accent_rgb = system_accent_rgb(sys.cosmic());
        self.follow_cosmic_accent = load_follow_cosmic_accent();
        cosmic::command::set_theme(win7_light_menu_theme())
    }

    fn on_close_requested(&self, id: window::Id) -> Option<Message> {
        Some(Message::PopupClosed(id))
    }

    fn on_escape(&mut self) -> app::Task<Message> {
        let t1 = self.close_jump_list();
        let t2 = self.close_preview_popup();
        Task::batch([t1, t2])
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> {
        Some(cosmic::applet::style())
    }

    fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            crate::wayland::subscription().map(|u| Message::Wayland(Box::new(u))),
            cosmic_config::config_subscription::<_, AppListFavorites>(
                std::any::TypeId::of::<AppListFavorites>(),
                std::borrow::Cow::Borrowed("com.system76.CosmicAppList"),
                1,
            )
            .map(|_| Message::PinsUpdated),
            panel_size_subscription().map(Message::PanelHeightChanged),
            cosmic_config::config_subscription::<_, TasksConfigWatch>(
                std::any::TypeId::of::<TasksConfigWatch>(),
                std::borrow::Cow::Borrowed(AERO_TASKS_CONFIG_ID),
                1,
            )
            .map(|_| Message::TasksConfigUpdated),
            cosmic::iced::event::listen_with(|event, _status, id| match event {
                Event::Mouse(mouse::Event::CursorLeft)
                | Event::Window(window::Event::Unfocused) => {
                    Some(Message::PointerSurfaceEvent { id, entered: false })
                }
                Event::Mouse(mouse::Event::CursorEntered) => {
                    Some(Message::PointerSurfaceEvent { id, entered: true })
                }
                Event::Mouse(mouse::Event::CursorMoved { position }) => {
                    Some(Message::PointerMoved { id, x: position.x })
                }
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                    Some(Message::LeftMouseReleased)
                }
                Event::Keyboard(keyboard::Event::ModifiersChanged(mods)) => {
                    Some(Message::ModifiersChanged(mods))
                }
                _ => None,
            }),
        ];
        // Hover-scoped 2 FPS capture ticker: strictly active ONLY while a preview popup is open.
        if self.preview_popup.is_some() && (self.hovered.is_some() || self.popup_hovered) {
            subs.push(
                cosmic::iced::time::every(Duration::from_millis(500)).map(|_| Message::CaptureTick),
            );
        }
        // Bounded launch flash (~650ms) & urgent flash (6 pulses ~4.8s -> steady glow):
        // stops completely once animations finish so idle CPU is strictly 0.00%.
        if !self.launch_flashes.is_empty() || self.has_active_urgent_anim() {
            subs.push(
                cosmic::iced::time::every(Duration::from_millis(33)).map(|_| Message::FlashTick),
            );
        }
        // Bounded ease-out drag-reorder animations & active drag ticker: 0.00% idle CPU at rest.
        if self.is_dragging() || !self.reorder_anims.is_empty() {
            subs.push(
                cosmic::iced::time::every(Duration::from_millis(16))
                    .map(|_| Message::ReorderAnimTick),
            );
        }
        Subscription::batch(subs)
    }

    fn update(&mut self, message: Message) -> app::Task<Message> {
        match message {
            Message::Wayland(upd) => match *upd {
                WaylandUpdate::Ready(tx) => {
                    self.tx = Some(tx);
                }
                WaylandUpdate::OutputWidth(w) => {
                    self.output_width = Some(w);
                }
                WaylandUpdate::Workspaces { active, urgent } => {
                    self.active_workspaces = active;
                    // Mark inactive windows residing on newly urgent workspaces.
                    let newly_urgent: HashSet<_> = urgent
                        .difference(&self.urgent_workspaces)
                        .cloned()
                        .collect();
                    self.urgent_workspaces = urgent;
                    if !newly_urgent.is_empty() {
                        let now = Instant::now();
                        for g in &self.groups {
                            let has_urgent_win = g.windows.iter().any(|w| {
                                !TaskGroup::window_is_active(w)
                                    && w.workspace.iter().any(|ws| newly_urgent.contains(ws))
                            });
                            if has_urgent_win {
                                self.urgent_flashes
                                    .entry(g.app_id.to_lowercase())
                                    .or_insert(now);
                            }
                        }
                    }
                }
                WaylandUpdate::Add(info) | WaylandUpdate::Update(info) => {
                    self.upsert_window(info);
                    return self.sync_preview_popup_after_window_change();
                }
                WaylandUpdate::Remove(handle) => {
                    self.remove_window(&handle);
                    return self.sync_preview_popup_after_window_change();
                }
                WaylandUpdate::Thumbnail {
                    handle,
                    width,
                    height,
                    rgba,
                } => {
                    if self.preview_popup.is_some() {
                        self.thumbnails.insert(
                            handle,
                            image::Handle::from_rgba(width, height, rgba.to_vec()),
                        );
                    }
                }
                WaylandUpdate::ActivateSlot(slot_1based) => {
                    return self.activate_numbered_slot(slot_1based);
                }
            },
            Message::ModifiersChanged(mods) => {
                self.modifiers = mods;
            }
            Message::PointerMoved { id, x } => {
                if self.core.main_window_id() == Some(id) {
                    return self.update_drag_position(x);
                }
            }
            Message::ButtonPress {
                group_idx,
                win_idx,
                anchor_x,
                btn_w,
            } => {
                if self.is_dragging() {
                    return Task::none();
                }
                // Cancel any armed hover preview timer immediately on mouse-down so
                // PreviewDelayElapsed can never open a popup mid-click and steal pointer focus.
                self.hover_gen = self.hover_gen.wrapping_add(1);
                self.pending_preview_gen = None;
                let Some(group) = self.groups.get(group_idx) else {
                    return Task::none();
                };
                let vis_len = group.visible_windows(&self.active_workspaces).len();
                let close_prev_on_press =
                    self.preview_popup.is_some() && (win_idx.is_some() || vis_len <= 1);
                let app_key = group.app_id.to_lowercase();
                let now = Instant::now();
                let pm = PanelMetrics::for_height(self.panel_height);
                let layout = self.compute_layout(&pm);
                let spans = self.group_x_spans(&pm, &layout);
                let taskbar_right = spans_total_width(&spans);
                let (slot_x, slot_x1) = spans
                    .get(group_idx)
                    .copied()
                    .unwrap_or((anchor_x as f32, anchor_x as f32 + btn_w as f32));
                let group_w = (slot_x1 - slot_x).max(1.0);
                let cur_offset = self
                    .reorder_anims
                    .get(&app_key)
                    .map(|a| a.current_offset(now))
                    .unwrap_or(0.0);
                let max_left = (taskbar_right - group_w).max(0.0);
                let visual_x0 = (slot_x + cur_offset).clamp(0.0, max_left);
                let start_x = self
                    .last_pointer_x
                    .unwrap_or(anchor_x as f32 + (btn_w as f32) * 0.5);
                let grab_offset_x = (start_x - visual_x0).clamp(0.0, group_w);
                self.drag_state = Some(DragState {
                    app_key,
                    group_idx,
                    win_idx,
                    anchor_x,
                    btn_w,
                    press_x: start_x,
                    grab_offset_x,
                    caught_anim: cur_offset.abs() >= 0.01,
                    current_x: start_x,
                    dragging: false,
                });
                if close_prev_on_press {
                    return self.close_preview_popup();
                }
            }
            Message::LeftMouseReleased => {
                if let Some(drag) = self.drag_state.take() {
                    if drag.dragging {
                        self.finish_drag(drag);
                    } else {
                        return self.execute_slot_click(
                            drag.group_idx,
                            drag.win_idx,
                            drag.anchor_x,
                            drag.btn_w,
                        );
                    }
                }
            }
            Message::ScrollGroup { group_idx, delta } => {
                let y = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => y,
                    mouse::ScrollDelta::Pixels { y, .. } => y,
                };
                if y.abs() > 0.01 {
                    let now = Instant::now();
                    let allow = self
                        .last_scroll_at
                        .is_none_or(|prev| now.duration_since(prev) >= Duration::from_millis(90));
                    if allow {
                        self.last_scroll_at = Some(now);
                        // Scroll down (y < 0) -> next window; scroll up (y > 0) -> previous window.
                        self.cycle_group_window(group_idx, y < 0.0);
                    }
                }
            }
            Message::HoverEnter {
                slot_idx,
                group_idx,
                win_idx,
                anchor_x,
                btn_w,
            } => {
                if self.drag_state.is_some() {
                    return Task::none();
                }
                self.hovered = Some((slot_idx, 0.5));
                return self.schedule_preview_delay(group_idx, win_idx, anchor_x, btn_w);
            }
            Message::HoverMove {
                slot_idx,
                group_idx,
                win_idx,
                anchor_x,
                btn_w,
                x_norm,
                local_x,
            } => {
                if self.drag_state.is_some() {
                    return Task::none();
                }
                if self.last_pointer_x.is_none() {
                    self.last_pointer_x = Some(anchor_x as f32 + local_x);
                }
                let q = (x_norm * 15.0).round() / 15.0;
                self.hovered = Some((slot_idx, q));
                if self.preview_popup.is_none()
                    && self.jump_list.is_none()
                    && self.pending_preview_gen.is_none()
                    && self
                        .groups
                        .get(group_idx)
                        .is_some_and(|g| !g.visible_windows(&self.active_workspaces).is_empty())
                {
                    return self.schedule_preview_delay(group_idx, win_idx, anchor_x, btn_w);
                }
            }
            Message::PreviewDelayElapsed {
                group_idx,
                win_idx,
                anchor_x,
                btn_w,
                token,
            } => {
                if self.pending_preview_gen == Some(token)
                    && self.hover_gen == token
                    && should_allow_hover_preview(
                        self.drag_state.is_some(),
                        self.jump_list.is_some(),
                        self.hovered.is_some(),
                    )
                {
                    self.pending_preview_gen = None;
                    return self.open_preview_popup(group_idx, win_idx, anchor_x, btn_w);
                }
            }
            Message::HoverExit(slot_idx) => {
                if self.is_dragging() {
                    return Task::none();
                }
                if self.hovered.is_some_and(|(s, _)| s == slot_idx) {
                    self.hovered = None;
                }
                self.pending_preview_gen = None;
                return self.schedule_close_grace();
            }
            Message::PointerSurfaceEvent { id, entered } => {
                if self.core.main_window_id() == Some(id) {
                    if !entered {
                        self.hovered = None;
                        self.pending_preview_gen = None;
                        if let Some(drag) = self.drag_state.take()
                            && drag.dragging
                        {
                            self.finish_drag(drag);
                        }
                        return self.schedule_close_grace();
                    }
                } else if self.preview_popup.as_ref().is_some_and(|p| p.id == id) {
                    self.popup_hovered = entered;
                    if entered {
                        self.hover_gen = self.hover_gen.wrapping_add(1);
                    } else {
                        self.hovered_preview_win = None;
                        self.clear_peek_if_active();
                        if self.hovered.is_none() {
                            return self.schedule_close_grace();
                        }
                    }
                }
            }
            Message::ClosePreviewIfUnhovered(token) => {
                if self.hover_gen == token && self.hovered.is_none() && !self.popup_hovered {
                    return self.close_preview_popup();
                }
            }
            Message::PeekCardEnter {
                handle,
                identifier,
                app_id,
                title,
            } => {
                self.hovered_preview_win = Some(handle);
                self.peek_active = true;
                send_peek_window(&identifier, &app_id, &title);
            }
            Message::PeekCardExit(handle) => {
                if self.hovered_preview_win.as_ref() == Some(&handle) {
                    self.hovered_preview_win = None;
                    self.clear_peek_if_active();
                }
            }
            Message::LaunchNewInstance(idx) => {
                let close_jl = self.close_jump_list();
                let close_prev = self.close_preview_popup();
                let launch_task = self.spawn_group_entry(idx);
                return Task::batch([close_jl, close_prev, launch_task]);
            }
            Message::LaunchDesktopAction(exec) => {
                let close_jl = self.close_jump_list();
                let cmd = sanitize_desktop_exec(&exec);
                if !cmd.is_empty() {
                    let _ = aero_common::process::spawn_and_reap(
                        std::process::Command::new("sh").arg("-c").arg(cmd),
                    );
                }
                return close_jl;
            }
            Message::ActivateWindow(handle) => {
                self.hover_gen = self.hover_gen.wrapping_add(1);
                self.clear_peek_if_active();
                if let Some(tx) = &self.tx {
                    let _ = tx.send(WaylandRequest::Activate(handle));
                }
                return self.close_preview_popup();
            }
            Message::RestoreWindow(handle) => {
                let close_jl = self.close_jump_list();
                if let Some(tx) = &self.tx {
                    let _ = tx.send(WaylandRequest::Restore(handle));
                }
                return close_jl;
            }
            Message::MinimizeWindow(handle) => {
                let close_jl = self.close_jump_list();
                if let Some(tx) = &self.tx {
                    let _ = tx.send(WaylandRequest::Minimize(handle));
                }
                return close_jl;
            }
            Message::MaximizeWindow(handle) => {
                let close_jl = self.close_jump_list();
                if let Some(tx) = &self.tx {
                    let _ = tx.send(WaylandRequest::Maximize(handle));
                }
                return close_jl;
            }
            Message::CloseWindow(handle) => {
                let close_jl = self.close_jump_list();
                if self.hovered_preview_win.as_ref() == Some(&handle) {
                    self.hovered_preview_win = None;
                    self.clear_peek_if_active();
                }
                if let Some(tx) = &self.tx {
                    let _ = tx.send(WaylandRequest::Close(handle));
                }
                return close_jl;
            }
            Message::CloseGroupWindows(group_idx, win_idx) => {
                let close_jl = self.close_jump_list();
                if let Some(group) = self.groups.get(group_idx)
                    && let Some(tx) = &self.tx
                {
                    match win_idx {
                        Some(wi) => {
                            if let Some(w) = group.windows.get(wi) {
                                let _ = tx.send(WaylandRequest::Close(w.foreign_toplevel.clone()));
                            }
                        }
                        None => {
                            for (_, w) in group.visible_windows(&self.active_workspaces) {
                                let _ = tx.send(WaylandRequest::Close(w.foreign_toplevel.clone()));
                            }
                        }
                    }
                }
                return close_jl;
            }
            Message::OpenJumpList {
                group_idx,
                win_idx,
                anchor_x,
                btn_w,
            } => {
                if self.is_dragging() {
                    return Task::none();
                }
                self.hover_gen = self.hover_gen.wrapping_add(1);
                let close_prev = self.close_preview_popup();
                let close_jl = self.close_jump_list();
                let Some(group) = self.groups.get(group_idx) else {
                    return Task::batch([close_prev, close_jl]);
                };
                let vis_count = group.visible_windows(&self.active_workspaces).len();
                let mode = if self.modifiers.shift() && vis_count > 0 {
                    PopupMenuMode::WindowMenu
                } else {
                    PopupMenuMode::JumpList
                };
                let (popup_w, est_h) = match mode {
                    PopupMenuMode::WindowMenu => (178u32, 134u32),
                    PopupMenuMode::JumpList => {
                        let action_rows = group
                            .desktop_entry
                            .as_ref()
                            .map(|e| e.desktop_actions.len().min(6))
                            .unwrap_or(0);
                        let close_rows = if vis_count == 0 { 0 } else { 1 };
                        let h = (116
                            + action_rows * 29
                            + if action_rows > 0 { 22 } else { 0 }
                            + close_rows * 29) as u32;
                        (242u32, h)
                    }
                };
                let bar_h = PanelMetrics::for_height(self.panel_height).bar_h.round() as i32;

                let open_jl = surface::surface_task(surface::action::app_popup(
                    |_| surface::action::LiveSettings {
                        blur: Some(false),
                        ..Default::default()
                    },
                    move |app: &mut Self| {
                        let new_id = window::Id::unique();
                        app.jump_list = Some(JumpListPopup {
                            id: new_id,
                            group_idx,
                            win_idx,
                            mode,
                        });
                        let mut settings = app.core.applet.get_popup_settings(
                            app.core.main_window_id().unwrap(),
                            new_id,
                            None,
                            None,
                            None,
                        );
                        settings.grab = true;
                        settings.positioner.size_limits = Limits::NONE
                            .min_width(popup_w as f32)
                            .max_width(popup_w as f32)
                            .min_height(1.0)
                            .max_height((est_h + 120) as f32);
                        settings.positioner.anchor = Anchor::Top;
                        settings.positioner.gravity = Gravity::Top;
                        settings.positioner.offset = (0, TASKBAR_POPUP_GAP_PX);
                        settings.positioner.anchor_rect = Rectangle {
                            x: anchor_x,
                            y: 0,
                            width: btn_w.max(30),
                            height: bar_h,
                        };
                        settings
                    },
                    None,
                ));
                return Task::batch([close_prev, close_jl, open_jl]);
            }
            Message::TogglePinApp(app_id) => {
                let close_jl = self.close_jump_list();
                if let Ok((updated, _)) = toggle_pinned_task(&app_id) {
                    self.sync_pins(updated);
                }
                return close_jl;
            }
            Message::TasksConfigUpdated => {
                self.config = load_tasks_config();
            }
            Message::PanelHeightChanged(h) => {
                self.panel_height = h;
            }
            Message::CaptureTick => {
                if let Some(prev) = &self.preview_popup
                    && let Some(group) = self
                        .groups
                        .get(prev.group_idx)
                        .filter(|g| g.app_id.eq_ignore_ascii_case(&prev.app_id))
                        .or_else(|| {
                            self.groups
                                .iter()
                                .find(|g| g.app_id.eq_ignore_ascii_case(&prev.app_id))
                        })
                    && let Some(tx) = &self.tx
                {
                    let vis = group.visible_windows(&self.active_workspaces);
                    let visible_count =
                        compute_preview_layout(vis.len(), self.output_width).visible_count;
                    let handles: Vec<ExtForeignToplevelHandleV1> = vis
                        .into_iter()
                        .take(visible_count)
                        .map(|(_, w)| w.foreign_toplevel.clone())
                        .collect();
                    if !handles.is_empty() {
                        let _ = tx.send(WaylandRequest::CaptureOnce(handles));
                    }
                }
            }
            Message::FlashTick => {
                self.launch_flashes.retain(|_, started| {
                    started.elapsed().as_millis() < u128::from(LAUNCH_FLASH_DURATION_MS)
                });
            }
            Message::LaunchTimeout { app_key, token } => {
                self.pending_launches
                    .clear_if_token_matches(&app_key, token);
                self.pending_launches.prune_expired(Instant::now());
            }
            Message::ReorderAnimTick => {
                let now = Instant::now();
                self.reorder_anims.retain(|_, anim| anim.is_active(now));
                if let Some(key) = &self.settling_key
                    && !self.reorder_anims.contains_key(key)
                {
                    self.settling_key = None;
                }
            }
            Message::PopupClosed(id) => {
                if self.preview_popup.as_ref().is_some_and(|p| p.id == id) {
                    self.clear_peek_if_active();
                    self.hovered_preview_win = None;
                    self.preview_popup = None;
                    self.popup_hovered = false;
                    self.pending_preview_gen = None;
                    self.thumbnails.clear();
                }
                if self.jump_list.as_ref().is_some_and(|j| j.id == id) {
                    self.jump_list = None;
                }
            }
            Message::PinsUpdated => {
                if self.drag_state.is_none() {
                    self.sync_pins(load_pinned_tasks());
                }
            }
            Message::OpenPanelSettings => {
                let _ = aero_common::process::spawn_and_reap(
                    std::process::Command::new("cosmic-settings").arg("panel"),
                );
            }
            Message::OpenAeroSettings => {
                let _ = request_open_aero_settings();
            }
            Message::OpenAppearanceSettings => {
                let _ = aero_common::process::spawn_and_reap(
                    std::process::Command::new("cosmic-settings").arg("appearance"),
                );
            }
            Message::Surface(action) => {
                return surface::surface_task(action);
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let pm = PanelMetrics::for_height(self.panel_height);
        let layout = self.compute_layout(&pm);
        let spans = self.group_x_spans(&pm, &layout);
        let groups_total_w = spans_total_width(&spans);
        let now = Instant::now();
        let active_drag = self.drag_state.as_ref().filter(|d| d.dragging);
        let has_active_anims = self.reorder_anims.values().any(|a| a.is_active(now));
        let layered_mode = active_drag.is_some() || has_active_anims;

        let mut slot_idx: usize = 0;
        let mut rendered_groups: Vec<(usize, String, f32, f32, Element<'_, Message>)> =
            Vec::with_capacity(self.groups.len());

        let view_now = Instant::now();
        for (group_idx, group) in self.groups.iter().enumerate() {
            let &(slot_x, slot_x1) = spans.get(group_idx).unwrap_or(&(0.0, pm.task_compact_w));
            let group_w = slot_x1 - slot_x;
            let group_key = group.app_id.to_lowercase();
            let vis = group.visible_windows(&self.active_workspaces);
            let collapsed = layout
                .collapsed_groups
                .get(group_idx)
                .copied()
                .unwrap_or(true);
            let flash = self.flash_intensity_for(&group.app_id);
            let launching = self.pending_launches.is_launching(&group.app_id, view_now);
            let urgent = self.urgent_intensity_for(&group.app_id);
            let is_dragging = active_drag.is_some_and(|d| d.group_idx == group_idx);
            let suppress_hover = active_drag.is_some();

            let group_elem: Element<'_, Message> = if vis.is_empty() {
                // Pinned, not running on active workspace -> compact icon button.
                let cx = (!suppress_hover)
                    .then(|| {
                        self.hovered
                            .and_then(|(h_slot, norm)| (h_slot == slot_idx).then_some(norm))
                    })
                    .flatten();
                let btn_w = pm.task_compact_w;
                let btn = view_task_button(
                    group,
                    ButtonSpec {
                        slot_idx,
                        group_idx,
                        win_idx: None,
                        tile_pos: TilePosition::Single,
                        anchor_x: slot_x.round() as i32,
                        btn_width: btn_w,
                        btn_height: pm.bar_h,
                        icon_size: pm.task_icon_size,
                        label_font_size: pm.task_label_font_size,
                        label: None,
                        running: false,
                        active: false,
                        left_neighbor_active: false,
                        right_neighbor_active: false,
                        grouped_sliver: false,
                        hovered_cursor_x: cx,
                        launching,
                        flash_intensity: flash,
                        urgent_intensity: urgent,
                        is_dragging,
                    },
                );
                slot_idx += 1;
                btn
            } else if collapsed || !layout.labeled {
                // Collapsed button:
                // - AlwaysCombine (`!layout.labeled`): compact icon-only button
                // - CombineWhenFull (`layout.labeled`): LABELED button showing MRU window's title!
                let cx = (!suppress_hover)
                    .then(|| {
                        self.hovered
                            .and_then(|(h_slot, norm)| (h_slot == slot_idx).then_some(norm))
                    })
                    .flatten();
                let btn_w = if layout.labeled {
                    layout.button_width
                } else {
                    pm.task_compact_w
                };
                let label = if layout.labeled {
                    let mru_title = group
                        .foremost_visible_window(&self.active_workspaces)
                        .map(|(_, w)| w.title.as_str())
                        .filter(|t| !t.is_empty())
                        .unwrap_or(group.display_name.as_str());
                    Some(mru_title.to_string())
                } else {
                    None
                };
                let btn = view_task_button(
                    group,
                    ButtonSpec {
                        slot_idx,
                        group_idx,
                        win_idx: None,
                        tile_pos: TilePosition::Single,
                        anchor_x: slot_x.round() as i32,
                        btn_width: btn_w,
                        btn_height: pm.bar_h,
                        icon_size: pm.task_icon_size,
                        label_font_size: pm.task_label_font_size,
                        label,
                        running: true,
                        active: group.is_active_on(&self.active_workspaces),
                        left_neighbor_active: false,
                        right_neighbor_active: false,
                        grouped_sliver: vis.len() >= 2,
                        hovered_cursor_x: cx,
                        launching,
                        flash_intensity: flash,
                        urgent_intensity: urgent,
                        is_dragging,
                    },
                );
                slot_idx += 1;
                btn
            } else if vis.len() == 1 {
                // Uncollapsed single window of this program -> single labeled rounded pill.
                let (wi, win) = vis[0];
                let cx = (!suppress_hover)
                    .then(|| {
                        self.hovered
                            .and_then(|(h_slot, norm)| (h_slot == slot_idx).then_some(norm))
                    })
                    .flatten();
                let title = if win.title.is_empty() {
                    group.display_name.clone()
                } else {
                    win.title.clone()
                };
                let btn_w = layout.button_width;
                let btn = view_task_button(
                    group,
                    ButtonSpec {
                        slot_idx,
                        group_idx,
                        win_idx: Some(wi),
                        tile_pos: TilePosition::Single,
                        anchor_x: slot_x.round() as i32,
                        btn_width: btn_w,
                        btn_height: pm.bar_h,
                        icon_size: pm.task_icon_size,
                        label_font_size: pm.task_label_font_size,
                        label: Some(title),
                        running: true,
                        active: TaskGroup::window_is_active(win),
                        left_neighbor_active: false,
                        right_neighbor_active: false,
                        grouped_sliver: false,
                        hovered_cursor_x: cx,
                        launching,
                        flash_intensity: flash,
                        urgent_intensity: urgent,
                        is_dragging,
                    },
                );
                slot_idx += 1;
                btn
            } else {
                // Uncollapsed multi-window same-program group: side-by-side inside ONE shared
                // outer rounded Aero glass frame (`0px` internal gap, `1px` vertical seam).
                let n = vis.len();
                let btn_w = layout.button_width;
                let total_w = btn_w * (n as f32);
                let mut tiles: Vec<Element<'_, Message>> = Vec::with_capacity(n);
                let mut any_active = false;
                let active_flags: Vec<bool> = vis
                    .iter()
                    .map(|(_, w)| TaskGroup::window_is_active(w))
                    .collect();
                let mut tile_x = slot_x;
                for (pos, (wi, win)) in vis.into_iter().enumerate() {
                    let tile_pos = if pos == 0 {
                        TilePosition::First
                    } else if pos + 1 == n {
                        TilePosition::Last
                    } else {
                        TilePosition::Middle
                    };
                    let cx = (!suppress_hover)
                        .then(|| {
                            self.hovered
                                .and_then(|(h_slot, norm)| (h_slot == slot_idx).then_some(norm))
                        })
                        .flatten();
                    let title = if win.title.is_empty() {
                        group.display_name.clone()
                    } else {
                        win.title.clone()
                    };
                    let win_active = active_flags[pos];
                    let left_neighbor_active = pos > 0 && active_flags[pos - 1];
                    let right_neighbor_active = pos + 1 < n && active_flags[pos + 1];
                    any_active |= win_active;
                    tiles.push(view_task_button(
                        group,
                        ButtonSpec {
                            slot_idx,
                            group_idx,
                            win_idx: Some(wi),
                            tile_pos,
                            anchor_x: tile_x.round() as i32,
                            btn_width: btn_w,
                            btn_height: pm.bar_h,
                            icon_size: pm.task_icon_size,
                            label_font_size: pm.task_label_font_size,
                            label: Some(title),
                            running: true,
                            active: win_active,
                            left_neighbor_active,
                            right_neighbor_active,
                            grouped_sliver: false,
                            hovered_cursor_x: cx,
                            launching,
                            flash_intensity: flash,
                            urgent_intensity: urgent,
                            is_dragging,
                        },
                    ));
                    tile_x += btn_w;
                    slot_idx += 1;
                }
                wrap_shared_group_frame(
                    tiles,
                    total_w,
                    pm.bar_h,
                    any_active,
                    urgent > 0.01,
                    is_dragging,
                )
            };

            rendered_groups.push((group_idx, group_key, slot_x, group_w, group_elem));
        }

        // Trailing transparent empty-taskbar right-click area.
        let trailing_start_x = if self.groups.is_empty() {
            0.0
        } else {
            groups_total_w + GROUP_SPACING_PX
        };
        let empty_w = if panel_has_custom_center_or_trailing_left_applets() {
            16.0
        } else {
            (available_taskbar_width_px(self.output_width, &pm) - trailing_start_x - 48.0).max(32.0)
        };
        let empty_area = container(widget::space::horizontal().width(Length::Fixed(empty_w)))
            .width(Length::Fixed(empty_w))
            .height(Length::Fixed(pm.bar_h));
        let empty_ctx = win7_context_menu(
            empty_area,
            vec![
                context_menu_item("Panel settings", Message::OpenPanelSettings),
                context_menu_item("Taskbar & Start Menu settings", Message::OpenAeroSettings),
                context_menu_item("Appearance settings", Message::OpenAppearanceSettings),
            ],
            self.core.main_window_id(),
            230,
            Message::Surface,
        );

        let content: Element<'_, Message> = if !layered_mode {
            let mut row_items: Vec<Element<'_, Message>> = rendered_groups
                .into_iter()
                .map(|(_, _, _, _, el)| el)
                .collect();
            row_items.push(empty_ctx);
            row::with_children(row_items)
                .spacing(GROUP_SPACING_PX)
                .align_y(Vertical::Center)
                .into()
        } else {
            // Stacked absolute-x layout during active drag or ease-out snap animations:
            // keeps total strip width constant (no autosize jitter) and paints the dragged
            // or settling button LAST so it always renders in the foreground over neighbours.
            let strip_w = trailing_start_x + empty_w;
            let base_layer: Element<'_, Message> = if self.groups.is_empty() {
                empty_ctx
            } else {
                row::with_children(vec![
                    widget::space::horizontal()
                        .width(Length::Fixed(groups_total_w))
                        .height(Length::Fixed(pm.bar_h))
                        .into(),
                    empty_ctx,
                ])
                .spacing(GROUP_SPACING_PX)
                .align_y(Vertical::Center)
                .into()
            };

            fn position_layer<'a>(
                el: Element<'a, Message>,
                x: f32,
                strip_w: f32,
                bar_h: f32,
            ) -> Element<'a, Message> {
                container(el)
                    .width(Length::Fixed(strip_w))
                    .height(Length::Fixed(bar_h))
                    .padding(Padding::new(0.0).left(x))
                    .align_x(Horizontal::Left)
                    .align_y(Vertical::Center)
                    .into()
            }

            let mut layers: Vec<Element<'_, Message>> =
                Vec::with_capacity(rendered_groups.len() + 1);
            layers.push(base_layer);
            let mut foreground_layer: Option<Element<'_, Message>> = None;

            for (group_idx, group_key, slot_x, group_w, group_elem) in rendered_groups {
                let max_x = (groups_total_w - group_w).max(0.0);
                if let Some(drag) = active_drag
                    && drag.group_idx == group_idx
                {
                    let drag_x = clamped_drag_left(
                        drag.current_x,
                        drag.grab_offset_x,
                        group_w,
                        groups_total_w,
                    );
                    foreground_layer = Some(position_layer(group_elem, drag_x, strip_w, pm.bar_h));
                } else {
                    let anim_offset = self
                        .reorder_anims
                        .get(&group_key)
                        .map(|a| a.current_offset(now))
                        .unwrap_or(0.0);
                    let visual_x = (slot_x + anim_offset).clamp(0.0, max_x);
                    let is_settling = active_drag.is_none()
                        && self.settling_key.as_deref() == Some(group_key.as_str())
                        && anim_offset.abs() >= 0.01;
                    let layer = position_layer(group_elem, visual_x, strip_w, pm.bar_h);
                    if is_settling {
                        foreground_layer = Some(layer);
                    } else {
                        layers.push(layer);
                    }
                }
            }

            if let Some(fg) = foreground_layer {
                layers.push(fg);
            }

            stack(layers)
                .width(Length::Fixed(strip_w))
                .height(Length::Fixed(pm.bar_h))
                .into()
        };
        self.core.applet.autosize_window(content).into()
    }

    fn view_window(&self, id: window::Id) -> Element<'_, Message> {
        if let Some(jl) = &self.jump_list
            && jl.id == id
        {
            return self.view_jump_list_popup(jl);
        }
        if let Some(prev) = &self.preview_popup
            && prev.id == id
        {
            return self.view_preview_popup(prev);
        }
        widget::space::horizontal().into()
    }
}

/// Returns `true` only when a taskbar hover preview is allowed to arm or open.
/// Suppresses hover previews whenever a mouse-down press/drag is active (`has_press_or_drag`),
/// a Jump List is open, or no taskbar slot is hovered — preventing `PreviewDelayElapsed`
/// from racing with a left-click and stealing pointer focus before release.
fn should_allow_hover_preview(
    has_press_or_drag: bool,
    has_jump_list: bool,
    has_hovered: bool,
) -> bool {
    !has_press_or_drag && !has_jump_list && has_hovered
}

#[cfg(test)]
mod click_preview_tests {
    use super::should_allow_hover_preview;

    #[test]
    fn hover_preview_is_blocked_while_mouse_button_is_pressed_before_drag_threshold() {
        assert!(should_allow_hover_preview(false, false, true));
        assert!(!should_allow_hover_preview(true, false, true));
        assert!(!should_allow_hover_preview(false, true, true));
        assert!(!should_allow_hover_preview(false, false, false));
    }
}
