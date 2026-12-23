// SPDX-License-Identifier: GPL-3.0-only

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use cosmic::iced::{Point, Rectangle};
use serde::{Deserialize, Serialize};

use crate::avatar::AVATAR_OVERHANG_PX;

/// Maximum number of most-recently-used app IDs persisted in `StartConfig::recent_ids`.
pub const MAX_RECENT_IDS: usize = 20;

/// Height of the bottom/top search well inside the right inner card.
pub const SEARCH_WELL_H: f32 = 44.0;

/// Width of the draggable vertical divider between Column 1 (sidebar) and Column 2 (categories).
pub const SIDEBAR_DIVIDER_W: f32 = 10.0;

/// Interactive popup width bounds (logical px).
pub const MIN_POPUP_WIDTH_PX: u32 = 480;
pub const MAX_POPUP_WIDTH_PX: u32 = 1100;
pub const DEFAULT_POPUP_WIDTH_PX: u32 = 700;

/// Interactive popup main-glass height bounds (logical px, excluding optional avatar overhang).
pub const MIN_POPUP_HEIGHT_PX: u32 = 420;
pub const MAX_POPUP_HEIGHT_PX: u32 = 920;
pub const DEFAULT_POPUP_HEIGHT_PX: u32 = 490;

/// Interactive left sidebar width bounds and icon-only snap threshold (logical px).
pub const SIDEBAR_MIN_W: u32 = 48;
pub const SIDEBAR_MAX_W: u32 = 182;
pub const SIDEBAR_DEFAULT_W: u32 = 182;
pub const SIDEBAR_ICON_ONLY_THRESHOLD: u32 = 76;

/// Minimum interior space reserved for Col 2 + Col 3 + chrome borders when clamping widths.
const MIN_CATEGORIES_W: u32 = 132;
const MIN_RESULTS_W: u32 = 184;
const HORIZONTAL_CHROME_W: u32 = 22;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuSizePreset {
    Compact,
    Standard,
    Large,
}

impl MenuSizePreset {
    pub const ALL: [Self; 3] = [Self::Compact, Self::Standard, Self::Large];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Compact => "Compact",
            Self::Standard => "Standard",
            Self::Large => "Large",
        }
    }

    pub const fn dimensions(self) -> (u32, u32) {
        match self {
            Self::Compact => (620, 430),
            Self::Standard => (DEFAULT_POPUP_WIDTH_PX, DEFAULT_POPUP_HEIGHT_PX),
            Self::Large => (780, 560),
        }
    }

    pub const fn matches(self, width: u32, height: u32) -> bool {
        let (w, h) = self.dimensions();
        w == width && h == height
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SearchPosition {
    #[default]
    Bottom,
    Top,
}

impl SearchPosition {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Bottom => "Bottom",
            Self::Top => "Top",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceToggle {
    Home,
    Desktop,
    Downloads,
    Documents,
    Music,
    Pictures,
    Videos,
    Bookmarks,
}

impl PlaceToggle {
    pub const ALL: [Self; 8] = [
        Self::Home,
        Self::Desktop,
        Self::Downloads,
        Self::Documents,
        Self::Music,
        Self::Pictures,
        Self::Videos,
        Self::Bookmarks,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Desktop => "Desktop",
            Self::Downloads => "Downloads",
            Self::Documents => "Documents",
            Self::Music => "Music",
            Self::Pictures => "Pictures",
            Self::Videos => "Videos",
            Self::Bookmarks => "Bookmarks",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlacesConfig {
    pub home: bool,
    pub desktop: bool,
    pub downloads: bool,
    pub documents: bool,
    pub music: bool,
    pub pictures: bool,
    pub videos: bool,
    pub bookmarks: bool,
}

impl Default for PlacesConfig {
    fn default() -> Self {
        Self {
            home: false,
            desktop: true,
            downloads: true,
            documents: true,
            music: false,
            pictures: false,
            videos: false,
            bookmarks: true,
        }
    }
}

impl PlacesConfig {
    pub const fn is_enabled(&self, toggle: PlaceToggle) -> bool {
        match toggle {
            PlaceToggle::Home => self.home,
            PlaceToggle::Desktop => self.desktop,
            PlaceToggle::Downloads => self.downloads,
            PlaceToggle::Documents => self.documents,
            PlaceToggle::Music => self.music,
            PlaceToggle::Pictures => self.pictures,
            PlaceToggle::Videos => self.videos,
            PlaceToggle::Bookmarks => self.bookmarks,
        }
    }

    pub fn toggle(&mut self, toggle: PlaceToggle) {
        match toggle {
            PlaceToggle::Home => self.home = !self.home,
            PlaceToggle::Desktop => self.desktop = !self.desktop,
            PlaceToggle::Downloads => self.downloads = !self.downloads,
            PlaceToggle::Documents => self.documents = !self.documents,
            PlaceToggle::Music => self.music = !self.music,
            PlaceToggle::Pictures => self.pictures = !self.pictures,
            PlaceToggle::Videos => self.videos = !self.videos,
            PlaceToggle::Bookmarks => self.bookmarks = !self.bookmarks,
        }
    }
}

/// Secondary and primary actions in the Column 1 Power/Session rail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerRailAction {
    Lock,
    Suspend,
    Reboot,
    LogOff,
    Settings,
    PowerOff,
}

impl PowerRailAction {
    /// Secondary actions ordered by progressive collapse priority:
    /// as the sidebar narrows, `Lock` moves into overflow first, then `Suspend`,
    /// `Reboot`, `LogOff`, and finally `Settings`.
    pub const SECONDARY_COLLAPSE_ORDER: [Self; 5] = [
        Self::Lock,
        Self::Suspend,
        Self::Reboot,
        Self::LogOff,
        Self::Settings,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Lock => "Lock Screen",
            Self::Suspend => "Sleep",
            Self::Reboot => "Restart",
            Self::LogOff => "Log Out",
            Self::Settings => "Aero Settings",
            Self::PowerOff => "Shut Down",
        }
    }

    pub const fn icon_name(self) -> &'static str {
        match self {
            Self::Lock => "system-lock-screen-symbolic",
            Self::Suspend => "weather-clear-night-symbolic",
            Self::Reboot => "system-reboot-symbolic",
            Self::LogOff => "system-log-out-symbolic",
            Self::Settings => "emblem-system-symbolic",
            Self::PowerOff => "system-shutdown-symbolic",
        }
    }
}

/// Result of progressive power-rail collapse for a given sidebar width.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowerRailLayout {
    /// Secondary buttons shown inline beside the primary Shut Down button.
    pub inline_secondary: Vec<PowerRailAction>,
    /// Secondary buttons collapsed into the overflow popover attached to Shut Down.
    pub overflow: Vec<PowerRailAction>,
}

impl PowerRailLayout {
    pub fn has_overflow(&self) -> bool {
        !self.overflow.is_empty()
    }

    /// Number of keyboard-focusable slots on the bottom power rail:
    /// inline secondary buttons + Shut Down + optional overflow chevron trigger.
    pub fn focus_slot_count(&self) -> usize {
        self.inline_secondary.len() + 1 + usize::from(self.has_overflow())
    }
}

/// Computes which secondary power-rail buttons stay inline vs collapse into the overflow menu
/// attached to Shut Down as `sidebar_width` narrows from `182px` down to `48px`.
pub fn power_rail_layout(sidebar_width: u32) -> PowerRailLayout {
    const RAIL_PAD: u32 = 6;
    const BTN_W: u32 = 25;
    const GAP: u32 = 4;
    const STEP: u32 = BTN_W + GAP; // 29px per extra inline button
    const FULL_ALL_SIX_W: u32 = 6 * BTN_W + 5 * GAP; // 170px -> fits at width >= 176
    const SPLIT_PILL_W: u32 = 42; // 25px Shut Down + 1px divider + 16px chevron

    let clamped = sidebar_width.clamp(SIDEBAR_MIN_W, SIDEBAR_MAX_W);
    let avail = clamped.saturating_sub(RAIL_PAD);

    if avail >= FULL_ALL_SIX_W {
        return PowerRailLayout {
            inline_secondary: PowerRailAction::SECONDARY_COLLAPSE_ORDER.to_vec(),
            overflow: Vec::new(),
        };
    }

    let rem = avail.saturating_sub(SPLIT_PILL_W);
    let inline_count = ((rem / STEP) as usize).min(4);
    let overflow_count = PowerRailAction::SECONDARY_COLLAPSE_ORDER.len() - inline_count;

    PowerRailLayout {
        overflow: PowerRailAction::SECONDARY_COLLAPSE_ORDER[..overflow_count].to_vec(),
        inline_secondary: PowerRailAction::SECONDARY_COLLAPSE_ORDER[overflow_count..].to_vec(),
    }
}

/// Snapped layout metrics for Column 1 (left glass sidebar) across `[48..=182]px`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SidebarMetrics {
    pub width: u32,
    pub icon_only: bool,
    pub avatar_frame_px: f32,
    pub avatar_inner_px: f32,
    pub place_icon_px: u16,
    pub fav_icon_px: u16,
    pub row_height_px: f32,
}

impl SidebarMetrics {
    pub fn for_width(raw_w: u32) -> Self {
        let width = raw_w.clamp(SIDEBAR_MIN_W, SIDEBAR_MAX_W);
        let icon_only = width <= SIDEBAR_ICON_ONLY_THRESHOLD;
        if !icon_only {
            Self {
                width,
                icon_only: false,
                avatar_frame_px: 48.0,
                avatar_inner_px: 38.0,
                place_icon_px: 18,
                fav_icon_px: 24,
                row_height_px: 32.0,
            }
        } else {
            let avatar_frame_px = (width as f32 - 8.0).clamp(36.0, 56.0);
            let avatar_inner_px = (avatar_frame_px * 0.79).round();
            let (place_icon_px, fav_icon_px, row_height_px) = if width >= 60 {
                (22, 28, 38.0)
            } else {
                (20, 24, 34.0)
            };
            Self {
                width,
                icon_only: true,
                avatar_frame_px,
                avatar_inner_px,
                place_icon_px,
                fav_icon_px,
                row_height_px,
            }
        }
    }
}

/// Minimum safe popup width given the current sidebar width so Col 2 and Col 3 never clip.
/// Yields `480px` at single-icon rail (`48..=142px`) and `520px` at full sidebar (`182px`).
pub fn min_popup_width_for_sidebar(sidebar_w: u32) -> u32 {
    let sw = sidebar_w.clamp(SIDEBAR_MIN_W, SIDEBAR_MAX_W);
    MIN_POPUP_WIDTH_PX.max(sw + MIN_CATEGORIES_W + MIN_RESULTS_W + HORIZONTAL_CHROME_W)
}

/// Computes new clamped `(popup_width, popup_height)` while dragging the top-right corner
/// of a bottom-left-anchored Wayland popup.
///
/// Using `surface_total_h` (the compositor's last reported height) makes vertical resizing
/// immune to Wayland reposition feedback jitter when growing upward from the Superbar.
pub fn compute_top_right_resize(
    cursor: Point,
    surface_total_h: u32,
    right_inset: f32,
    top_inset: f32,
    overhang_px: u32,
    sidebar_w: u32,
) -> (u32, u32) {
    let min_w = min_popup_width_for_sidebar(sidebar_w);
    let width = (cursor.x + right_inset)
        .round()
        .clamp(min_w as f32, MAX_POPUP_WIDTH_PX as f32) as u32;
    let desired_total_h = (surface_total_h as f32 - cursor.y + top_inset).round();
    let main_h = (desired_total_h - overhang_px as f32)
        .clamp(MIN_POPUP_HEIGHT_PX as f32, MAX_POPUP_HEIGHT_PX as f32) as u32;
    (width, main_h)
}

/// Computes new clamped `sidebar_width` while dragging the vertical divider between Col 1 and Col 2.
pub fn compute_sidebar_resize(
    start_sidebar_w: u32,
    start_x: f32,
    cursor_x: f32,
    popup_width: u32,
) -> u32 {
    let max_for_popup = popup_width
        .saturating_sub(MIN_CATEGORIES_W + MIN_RESULTS_W + HORIZONTAL_CHROME_W)
        .clamp(SIDEBAR_MIN_W, SIDEBAR_MAX_W);
    let raw = start_sidebar_w as f32 + (cursor_x - start_x);
    raw.round()
        .clamp(SIDEBAR_MIN_W as f32, max_for_popup as f32) as u32
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PopupGeometry {
    pub width: u32,
    pub main_glass_h: u32,
    pub total_h: u32,
    pub overhang_px: u32,
    pub sidebar_w: f32,
    pub categories_w: f32,
    pub results_w: f32,
    pub list_viewport_h: f32,
    /// Popup-local bounding box of Column 2 (Categories) used by event-driven `HoverAim`.
    pub categories_rect: Rectangle,
}

pub fn default_favorite_apps() -> Vec<String> {
    vec![
        "firefox".to_string(),
        "com.system76.CosmicFiles".to_string(),
        "com.system76.CosmicTerm".to_string(),
        "com.system76.CosmicEdit".to_string(),
        "com.system76.CosmicSettings".to_string(),
    ]
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StartConfig {
    /// Migrates v1 `pinned_ids` transparently into v2 `favorite_apps`.
    #[serde(alias = "pinned_ids")]
    pub favorite_apps: Vec<String>,
    pub recent_ids: Vec<String>,
    pub popup_width: u32,
    pub popup_height: u32,
    pub sidebar_width: u32,
    pub search_position: SearchPosition,
    pub category_hover: bool,
    pub show_descriptions: bool,
    pub show_recent_files: bool,
    pub avatar_overhang: bool,
    /// Compact list mode for the rightmost column: title-only rows with small icons and
    /// tighter row height (applies to category app lists, Recent Files, and search results).
    pub compact_right_list: bool,
    pub places: PlacesConfig,
}

impl Default for StartConfig {
    fn default() -> Self {
        Self {
            favorite_apps: default_favorite_apps(),
            recent_ids: Vec::new(),
            popup_width: DEFAULT_POPUP_WIDTH_PX,
            popup_height: DEFAULT_POPUP_HEIGHT_PX,
            sidebar_width: SIDEBAR_DEFAULT_W,
            search_position: SearchPosition::Bottom,
            category_hover: true,
            show_descriptions: true,
            show_recent_files: true,
            avatar_overhang: true,
            compact_right_list: false,
            places: PlacesConfig::default(),
        }
    }
}

impl StartConfig {
    pub fn clamped_sidebar_width(&self) -> u32 {
        let max_for_popup = self
            .popup_width
            .clamp(MIN_POPUP_WIDTH_PX, MAX_POPUP_WIDTH_PX)
            .saturating_sub(MIN_CATEGORIES_W + MIN_RESULTS_W + HORIZONTAL_CHROME_W)
            .clamp(SIDEBAR_MIN_W, SIDEBAR_MAX_W);
        self.sidebar_width.clamp(SIDEBAR_MIN_W, max_for_popup)
    }

    pub fn sidebar_metrics(&self) -> SidebarMetrics {
        SidebarMetrics::for_width(self.clamped_sidebar_width())
    }

    pub fn power_rail_layout(&self) -> PowerRailLayout {
        power_rail_layout(self.clamped_sidebar_width())
    }

    pub fn geometry(&self) -> PopupGeometry {
        let sidebar_w_u32 = self.clamped_sidebar_width();
        let min_w = min_popup_width_for_sidebar(sidebar_w_u32);
        let width = self.popup_width.clamp(min_w, MAX_POPUP_WIDTH_PX);
        let main_glass_h = self
            .popup_height
            .clamp(MIN_POPUP_HEIGHT_PX, MAX_POPUP_HEIGHT_PX);
        let overhang_px = if self.avatar_overhang {
            AVATAR_OVERHANG_PX
        } else {
            0
        };
        let total_h = main_glass_h + overhang_px;

        let sidebar_w = sidebar_w_u32 as f32;
        let card_x = 8.0 + sidebar_w + SIDEBAR_DIVIDER_W + 2.0;
        let right_card_inner_w = (width as f32 - card_x - 2.0 - 8.0 - 1.0).max(316.0);
        let preferred_cat_w: f32 = if width <= 560 {
            136.0
        } else if width <= 640 {
            152.0
        } else if width >= 780 {
            176.0
        } else {
            168.0
        };
        let categories_w = preferred_cat_w.min((right_card_inner_w - MIN_RESULTS_W as f32).max(MIN_CATEGORIES_W as f32));
        let results_w = (right_card_inner_w - categories_w).max(MIN_RESULTS_W as f32);

        let card_y = overhang_px as f32 + 8.0 + 2.0;
        let card_h = (main_glass_h as f32 - 15.0 - 4.0).max(200.0);
        let list_viewport_h = (card_h - SEARCH_WELL_H).max(160.0);
        let cols_y = match self.search_position {
            SearchPosition::Top => card_y + SEARCH_WELL_H,
            SearchPosition::Bottom => card_y,
        };

        PopupGeometry {
            width,
            main_glass_h,
            total_h,
            overhang_px,
            sidebar_w,
            categories_w,
            results_w,
            list_viewport_h,
            categories_rect: Rectangle {
                x: card_x,
                y: cols_y,
                width: categories_w,
                height: list_viewport_h,
            },
        }
    }

    pub fn is_favorite(&self, app_id: &str) -> bool {
        self.favorite_apps
            .iter()
            .any(|p| p.eq_ignore_ascii_case(app_id))
    }

    pub fn toggle_favorite(&mut self, app_id: &str) -> bool {
        if let Some(pos) = self
            .favorite_apps
            .iter()
            .position(|p| p.eq_ignore_ascii_case(app_id))
        {
            self.favorite_apps.remove(pos);
            false
        } else {
            self.favorite_apps.push(app_id.to_string());
            true
        }
    }

    pub fn move_favorite(&mut self, idx: usize, delta: isize) -> bool {
        let len = self.favorite_apps.len();
        if idx >= len {
            return false;
        }
        let target = idx as isize + delta;
        if target < 0 || target >= len as isize {
            return false;
        }
        self.favorite_apps.swap(idx, target as usize);
        true
    }

    /// Records an app launch in most-recently-used order (deduplicated case-insensitively,
    /// newest at index 0, capped at [`MAX_RECENT_IDS`]).
    pub fn record_recent(&mut self, app_id: &str) {
        let trimmed = app_id.trim();
        if trimmed.is_empty() {
            return;
        }
        self.recent_ids
            .retain(|existing| !existing.eq_ignore_ascii_case(trimmed));
        self.recent_ids.insert(0, trimmed.to_string());
        self.recent_ids.truncate(MAX_RECENT_IDS);
    }
}

pub fn config_path() -> PathBuf {
    aero_common::pins::xdg_config_dir()
        .join("aerospace")
        .join("aero-start.ron")
}

pub fn load_config_from(path: &Path) -> StartConfig {
    let Ok(raw) = fs::read_to_string(path) else {
        return StartConfig::default();
    };
    let mut cfg: StartConfig = ron::from_str(&raw).unwrap_or_default();
    cfg.sidebar_width = cfg.clamped_sidebar_width();
    let min_w = min_popup_width_for_sidebar(cfg.sidebar_width);
    cfg.popup_width = cfg.popup_width.clamp(min_w, MAX_POPUP_WIDTH_PX);
    cfg.popup_height = cfg
        .popup_height
        .clamp(MIN_POPUP_HEIGHT_PX, MAX_POPUP_HEIGHT_PX);
    cfg
}

pub fn load_config() -> StartConfig {
    load_config_from(&config_path())
}

pub fn save_config_to(cfg: &StartConfig, path: &Path) -> io::Result<()> {
    let ron_str = ron::ser::to_string_pretty(cfg, ron::ser::PrettyConfig::default())
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
    aero_common::write_atomic(path, &format!("{ron_str}\n"))
}

pub fn save_config(cfg: &StartConfig) -> io::Result<()> {
    save_config_to(cfg, &config_path())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v1_ron_migrates_pinned_ids_and_recent_ids_ignoring_obsolete_fields() {
        let v1_ron = r#"
(
    pinned_ids: [
        "org.mozilla.firefox",
        "com.system76.CosmicTerm",
    ],
    recent_ids: [
        "com.system76.CosmicEdit",
    ],
    visible_rows: 11,
    quick_links: [
        (
            id: "home",
            label: "$USER",
            target: "home",
            enabled: true,
            separator_before: false,
        ),
    ],
    show_status_bar: true,
    size_preset: Large,
)
"#;
        let migrated: StartConfig = ron::from_str(v1_ron).expect("v1 RON must migrate cleanly");
        assert_eq!(
            migrated.favorite_apps,
            vec!["org.mozilla.firefox", "com.system76.CosmicTerm"]
        );
        assert_eq!(migrated.recent_ids, vec!["com.system76.CosmicEdit"]);
        assert_eq!(migrated.popup_width, DEFAULT_POPUP_WIDTH_PX);
        assert_eq!(migrated.popup_height, DEFAULT_POPUP_HEIGHT_PX);
        assert_eq!(migrated.sidebar_width, SIDEBAR_DEFAULT_W);
        assert_eq!(migrated.search_position, SearchPosition::Bottom);
        assert!(migrated.category_hover);
        assert!(migrated.show_descriptions);
        assert!(migrated.show_recent_files);
        assert!(migrated.avatar_overhang);
        assert!(!migrated.compact_right_list);
    }

    #[test]
    fn compact_right_list_defaults_off_and_roundtrips_through_ron() {
        assert!(!StartConfig::default().compact_right_list);

        // Older v2 configs without the key keep the default (normal) look.
        let legacy: StartConfig =
            ron::from_str("(show_descriptions: false)").expect("legacy RON parses");
        assert!(!legacy.compact_right_list);

        let dir = std::env::temp_dir().join(format!("aero-start-compact-cfg-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("aero-start.ron");
        let mut cfg = StartConfig::default();
        cfg.compact_right_list = true;
        save_config_to(&cfg, &path).expect("save compact config");
        let raw = fs::read_to_string(&path).expect("read compact config");
        assert!(raw.contains("compact_right_list: true"));
        let loaded = load_config_from(&path);
        assert!(loaded.compact_right_list);
        assert_eq!(loaded, cfg);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn v2_roundtrip_persists_popup_and_sidebar_dimensions_and_clamps_on_load() {
        let dir = std::env::temp_dir().join(format!("aero-start-v2-cfg-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("aero-start.ron");

        let mut cfg = StartConfig::default();
        cfg.popup_width = 840;
        cfg.popup_height = 610;
        cfg.sidebar_width = 64;
        cfg.search_position = SearchPosition::Top;
        cfg.category_hover = false;
        cfg.places.toggle(PlaceToggle::Home);
        assert!(cfg.places.home);

        assert!(cfg.toggle_favorite("com.system76.CosmicStore"));
        assert!(cfg.is_favorite("COM.SYSTEM76.COSMICSTORE"));
        let last = cfg.favorite_apps.len() - 1;
        assert!(cfg.move_favorite(last, -1));
        assert!(!cfg.move_favorite(0, -1));
        assert!(!cfg.move_favorite(last, 1));
        assert!(!cfg.toggle_favorite("com.system76.CosmicStore"));

        for i in 0..30 {
            cfg.record_recent(&format!("app.{i}"));
        }
        assert_eq!(cfg.recent_ids.len(), MAX_RECENT_IDS);
        assert_eq!(cfg.recent_ids[0], "app.29");
        cfg.record_recent("APP.15");
        assert_eq!(cfg.recent_ids[0], "APP.15");

        save_config_to(&cfg, &path).unwrap();
        let loaded = load_config_from(&path);
        assert_eq!(loaded, cfg);

        // Extreme out-of-range dimensions clamp cleanly on load.
        let mut extreme = loaded;
        extreme.popup_width = 9999;
        extreme.popup_height = 50;
        extreme.sidebar_width = 10;
        save_config_to(&extreme, &path).unwrap();
        let clamped = load_config_from(&path);
        assert_eq!(clamped.popup_width, MAX_POPUP_WIDTH_PX);
        assert_eq!(clamped.popup_height, MIN_POPUP_HEIGHT_PX);
        assert_eq!(clamped.sidebar_width, SIDEBAR_MIN_W);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn popup_resize_clamps_to_safe_bounds_and_respects_sidebar_width() {
        assert_eq!(min_popup_width_for_sidebar(SIDEBAR_MIN_W), 480);
        assert_eq!(min_popup_width_for_sidebar(SIDEBAR_ICON_ONLY_THRESHOLD), 480);
        assert_eq!(min_popup_width_for_sidebar(SIDEBAR_MAX_W), 520);

        for (w, h, sw) in [
            (400, 300, 48),
            (480, 420, 48),
            (500, 420, 182),
            (700, 490, 182),
            (1400, 1200, 182),
        ] {
            let cfg = StartConfig {
                popup_width: w,
                popup_height: h,
                sidebar_width: sw,
                ..StartConfig::default()
            };
            let g = cfg.geometry();
            assert!(g.width >= MIN_POPUP_WIDTH_PX && g.width <= MAX_POPUP_WIDTH_PX);
            assert!(g.main_glass_h >= MIN_POPUP_HEIGHT_PX && g.main_glass_h <= MAX_POPUP_HEIGHT_PX);
            assert!(g.results_w >= MIN_RESULTS_W as f32);
            assert!(g.categories_w >= MIN_CATEGORIES_W as f32);
            assert!(g.categories_rect.x > g.sidebar_w);
        }
    }

    #[test]
    fn top_right_resize_keeps_cursor_locked_without_feedback_drift() {
        // Initial popup 700x490, overhang 0, cursor grabs at (692, 6) => right_inset=8, top_inset=6.
        let (w0, h0) = compute_top_right_resize(Point::new(692.0, 6.0), 490, 8.0, 6.0, 0, 182);
        assert_eq!((w0, h0), (700, 490));

        // Drag 40px right and 30px up (y = -24 before compositor reposition).
        let (w1, h1) = compute_top_right_resize(Point::new(732.0, -24.0), 490, 8.0, 6.0, 0, 182);
        assert_eq!((w1, h1), (740, 520));

        // After compositor repositions top edge up 30px, unmoved cursor sits at (732, 6) on surface_total_h=520.
        let (w2, h2) = compute_top_right_resize(Point::new(732.0, 6.0), 520, 8.0, 6.0, 0, 182);
        assert_eq!((w2, h2), (740, 520));

        // Dragging past max clamps cleanly; dragging below min clamps cleanly.
        let (w_max, h_max) =
            compute_top_right_resize(Point::new(2000.0, -900.0), 520, 8.0, 6.0, 0, 182);
        assert_eq!((w_max, h_max), (MAX_POPUP_WIDTH_PX, MAX_POPUP_HEIGHT_PX));
        let (w_min, h_min) =
            compute_top_right_resize(Point::new(100.0, 400.0), 520, 8.0, 6.0, 0, 182);
        assert_eq!((w_min, h_min), (520, MIN_POPUP_HEIGHT_PX));
    }

    #[test]
    fn sidebar_resize_clamps_between_single_icon_rail_and_max() {
        assert_eq!(compute_sidebar_resize(182, 190.0, 10.0, 700), SIDEBAR_MIN_W);
        assert_eq!(compute_sidebar_resize(48, 56.0, 400.0, 700), SIDEBAR_MAX_W);
        assert_eq!(compute_sidebar_resize(182, 190.0, 130.0, 700), 122);
        // On a narrow 480px popup, sidebar caps at 480 - 338 = 142 so Col 2/3 never clip.
        assert_eq!(compute_sidebar_resize(60, 68.0, 300.0, 480), 142);
    }

    #[test]
    fn power_rail_collapses_progressively_from_182px_down_to_48px() {
        // Full 182px: all 5 secondary buttons inline beside Shut Down, 0 overflow.
        let w182 = power_rail_layout(182);
        assert_eq!(w182.inline_secondary.len(), 5);
        assert!(w182.overflow.is_empty());
        assert_eq!(w182.focus_slot_count(), 6);

        // Step down one button at a time in exact priority order: Lock -> Suspend -> Reboot -> LogOff -> Settings.
        let w168 = power_rail_layout(168);
        assert_eq!(w168.inline_secondary.len(), 4);
        assert_eq!(w168.overflow, vec![PowerRailAction::Lock]);
        assert_eq!(w168.focus_slot_count(), 6);

        let w140 = power_rail_layout(140);
        assert_eq!(w140.inline_secondary.len(), 3);
        assert_eq!(
            w140.overflow,
            vec![PowerRailAction::Lock, PowerRailAction::Suspend]
        );

        let w112 = power_rail_layout(112);
        assert_eq!(w112.inline_secondary.len(), 2);
        assert_eq!(
            w112.overflow,
            vec![
                PowerRailAction::Lock,
                PowerRailAction::Suspend,
                PowerRailAction::Reboot,
            ]
        );

        let w84 = power_rail_layout(84);
        assert_eq!(w84.inline_secondary, vec![PowerRailAction::Settings]);
        assert_eq!(w84.overflow.len(), 4);

        // Icon-only threshold (76px) and single-icon rail minimum (48px): all 5 secondary in overflow.
        for w in [76, 60, 48] {
            let layout = power_rail_layout(w);
            assert!(layout.inline_secondary.is_empty());
            assert_eq!(
                layout.overflow,
                PowerRailAction::SECONDARY_COLLAPSE_ORDER.to_vec()
            );
            assert_eq!(layout.focus_slot_count(), 2); // Shut Down + chevron trigger
        }

        // Monotonicity across every integer width 48..=182.
        let mut prev_overflow = 5usize;
        for w in SIDEBAR_MIN_W..=SIDEBAR_MAX_W {
            let l = power_rail_layout(w);
            assert_eq!(l.inline_secondary.len() + l.overflow.len(), 5);
            assert!(l.overflow.len() <= prev_overflow);
            prev_overflow = l.overflow.len();
        }
        assert_eq!(prev_overflow, 0);
    }

    #[test]
    fn sidebar_metrics_snaps_to_icon_only_at_threshold_and_scales_icons() {
        let full = SidebarMetrics::for_width(182);
        assert!(!full.icon_only);
        assert_eq!(full.avatar_frame_px, 48.0);
        assert_eq!(full.fav_icon_px, 24);

        let above = SidebarMetrics::for_width(SIDEBAR_ICON_ONLY_THRESHOLD + 1);
        assert!(!above.icon_only);

        let at_thresh = SidebarMetrics::for_width(SIDEBAR_ICON_ONLY_THRESHOLD);
        assert!(at_thresh.icon_only);
        assert_eq!(at_thresh.avatar_frame_px, 56.0);
        assert_eq!(at_thresh.fav_icon_px, 28);

        let rail = SidebarMetrics::for_width(SIDEBAR_MIN_W);
        assert!(rail.icon_only);
        assert_eq!(rail.width, SIDEBAR_MIN_W);
        assert_eq!(rail.avatar_frame_px, 40.0);
        assert_eq!(rail.fav_icon_px, 24);
        assert_eq!(rail.place_icon_px, 20);
    }
}
