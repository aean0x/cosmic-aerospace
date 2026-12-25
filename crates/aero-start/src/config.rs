// SPDX-License-Identifier: GPL-3.0-only
use std::io;
use std::path::{Path, PathBuf};
use cosmic::iced::{Point, Rectangle};
use serde::{Deserialize, Serialize};
use crate::avatar::AVATAR_OVERHANG_PX;

pub const MAX_RECENT_IDS: usize = 20;
pub const SEARCH_WELL_H: f32 = 44.0;
pub const SIDEBAR_DIVIDER_W: f32 = 10.0;
pub const MIN_POPUP_WIDTH_PX: u32 = 480;
pub const MAX_POPUP_WIDTH_PX: u32 = 1100;
pub const DEFAULT_POPUP_WIDTH_PX: u32 = 700;
pub const MIN_POPUP_HEIGHT_PX: u32 = 420;
pub const MAX_POPUP_HEIGHT_PX: u32 = 920;
pub const DEFAULT_POPUP_HEIGHT_PX: u32 = 490;
pub const SIDEBAR_MIN_W: u32 = 48;
pub const SIDEBAR_MAX_W: u32 = 182;
pub const SIDEBAR_DEFAULT_W: u32 = 182;
pub const SIDEBAR_ICON_ONLY_THRESHOLD: u32 = 76;
const MIN_CATEGORIES_W: u32 = 132;
const MIN_RESULTS_W: u32 = 184;
const NON_SIDEBAR_MIN_W: u32 = MIN_CATEGORIES_W + MIN_RESULTS_W + 31;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuSizePreset { Compact, Standard, Large }
impl MenuSizePreset {
    pub const ALL: [Self; 3] = [Self::Compact, Self::Standard, Self::Large];
    pub const fn label(self) -> &'static str { match self { Self::Compact => "Compact", Self::Standard => "Standard", Self::Large => "Large" } }
    pub const fn dimensions(self) -> (u32, u32) { match self { Self::Compact => (620, 430), Self::Standard => (DEFAULT_POPUP_WIDTH_PX, DEFAULT_POPUP_HEIGHT_PX), Self::Large => (780, 560) } }
    pub const fn matches(self, w: u32, h: u32) -> bool { let (pw, ph) = self.dimensions(); pw == w && ph == h }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SearchPosition { #[default] Bottom, Top }
impl SearchPosition { pub const fn label(self) -> &'static str { match self { Self::Bottom => "Bottom", Self::Top => "Top" } } }

#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceToggle { Home, Desktop, Downloads, Documents, Music, Pictures, Videos, Bookmarks }
#[cfg(test)]
impl PlaceToggle {
    pub const ALL: [Self; 8] = [Self::Home, Self::Desktop, Self::Downloads, Self::Documents, Self::Music, Self::Pictures, Self::Videos, Self::Bookmarks];
    pub const fn label(self) -> &'static str {
        match self { Self::Home => "Home", Self::Desktop => "Desktop", Self::Downloads => "Downloads", Self::Documents => "Documents", Self::Music => "Music", Self::Pictures => "Pictures", Self::Videos => "Videos", Self::Bookmarks => "Bookmarks" }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlacesConfig { pub home: bool, pub desktop: bool, pub downloads: bool, pub documents: bool, pub music: bool, pub pictures: bool, pub videos: bool, pub bookmarks: bool }
impl Default for PlacesConfig { fn default() -> Self { Self { home: false, desktop: true, downloads: true, documents: true, music: false, pictures: false, videos: false, bookmarks: true } } }
#[cfg(test)]
impl PlacesConfig {
    pub const fn is_enabled(&self, t: PlaceToggle) -> bool {
        match t { PlaceToggle::Home => self.home, PlaceToggle::Desktop => self.desktop, PlaceToggle::Downloads => self.downloads, PlaceToggle::Documents => self.documents, PlaceToggle::Music => self.music, PlaceToggle::Pictures => self.pictures, PlaceToggle::Videos => self.videos, PlaceToggle::Bookmarks => self.bookmarks }
    }
    pub fn toggle(&mut self, t: PlaceToggle) {
        let s = match t { PlaceToggle::Home => &mut self.home, PlaceToggle::Desktop => &mut self.desktop, PlaceToggle::Downloads => &mut self.downloads, PlaceToggle::Documents => &mut self.documents, PlaceToggle::Music => &mut self.music, PlaceToggle::Pictures => &mut self.pictures, PlaceToggle::Videos => &mut self.videos, PlaceToggle::Bookmarks => &mut self.bookmarks };
        *s = !*s;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BuiltinPlace { Home, Desktop, Downloads, Documents, Music, Pictures, Videos }
impl BuiltinPlace {
    pub const ALL: [Self; 7] = [Self::Home, Self::Desktop, Self::Downloads, Self::Documents, Self::Music, Self::Pictures, Self::Videos];
    pub const fn id(self) -> &'static str {
        match self { Self::Home => "home", Self::Desktop => "desktop", Self::Downloads => "downloads", Self::Documents => "documents", Self::Music => "music", Self::Pictures => "pictures", Self::Videos => "videos" }
    }
    pub const fn label(self) -> &'static str {
        match self { Self::Home => "Home", Self::Desktop => "Desktop", Self::Downloads => "Downloads", Self::Documents => "Documents", Self::Music => "Music", Self::Pictures => "Pictures", Self::Videos => "Videos" }
    }
    pub const fn icon_name(self) -> &'static str {
        match self {
            Self::Home => "user-home-symbolic", Self::Desktop => "user-desktop-symbolic",
            Self::Downloads => "folder-download-symbolic", Self::Documents => "folder-documents-symbolic",
            Self::Music => "folder-music-symbolic", Self::Pictures => "folder-pictures-symbolic", Self::Videos => "folder-videos-symbolic",
        }
    }
    pub const fn xdg_key_and_fallback(self) -> Option<(&'static str, &'static str)> {
        match self {
            Self::Home => None,
            Self::Desktop => Some(("XDG_DESKTOP_DIR", "Desktop")), Self::Downloads => Some(("XDG_DOWNLOAD_DIR", "Downloads")),
            Self::Documents => Some(("XDG_DOCUMENTS_DIR", "Documents")), Self::Music => Some(("XDG_MUSIC_DIR", "Music")),
            Self::Pictures => Some(("XDG_PICTURES_DIR", "Pictures")), Self::Videos => Some(("XDG_VIDEOS_DIR", "Videos")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShortcutKind {
    Place(BuiltinPlace),
    Path(String),
    Command(String),
    DesktopEntry(String),
}
impl ShortcutKind {
    pub const fn badge_label(&self) -> &'static str {
        match self { Self::Place(_) => "Place", Self::Path(_) => "Path", Self::Command(_) => "Command", Self::DesktopEntry(_) => "App" }
    }
    pub fn target_summary(&self) -> String {
        match self {
            Self::Place(p) => format!("XDG {}", p.label()),
            Self::Path(p) | Self::Command(p) | Self::DesktopEntry(p) => p.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SidebarShortcut {
    pub id: String,
    pub label: String,
    pub kind: ShortcutKind,
    pub icon: Option<String>,
    pub enabled: bool,
}
impl Default for SidebarShortcut {
    fn default() -> Self {
        Self { id: "shortcut".into(), label: "Home".into(), kind: ShortcutKind::Place(BuiltinPlace::Home), icon: None, enabled: true }
    }
}
impl SidebarShortcut {
    pub fn builtin(place: BuiltinPlace) -> Self {
        Self { id: format!("place-{}", place.id()), label: place.label().into(), kind: ShortcutKind::Place(place), icon: None, enabled: true }
    }
}
pub fn default_sidebar_shortcuts() -> Vec<SidebarShortcut> {
    [BuiltinPlace::Desktop, BuiltinPlace::Downloads, BuiltinPlace::Documents].into_iter().map(SidebarShortcut::builtin).collect()
}
pub fn shortcuts_from_places(places: &PlacesConfig) -> Vec<SidebarShortcut> {
    let mut out = Vec::new();
    for (en, bp) in [
        (places.home, BuiltinPlace::Home), (places.desktop, BuiltinPlace::Desktop), (places.downloads, BuiltinPlace::Downloads),
        (places.documents, BuiltinPlace::Documents), (places.music, BuiltinPlace::Music), (places.pictures, BuiltinPlace::Pictures), (places.videos, BuiltinPlace::Videos),
    ] { if en { out.push(SidebarShortcut::builtin(bp)); } }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerRailAction { Lock, Suspend, Reboot, LogOff, Settings, PowerOff }
impl PowerRailAction {
    pub const SECONDARY_COLLAPSE_ORDER: [Self; 5] = [Self::Lock, Self::Suspend, Self::Reboot, Self::LogOff, Self::Settings];
    pub const fn meta(self) -> (&'static str, &'static str) {
        match self {
            Self::Lock => ("Lock Screen", "system-lock-screen-symbolic"), Self::Suspend => ("Sleep", "weather-clear-night-symbolic"),
            Self::Reboot => ("Restart", "system-reboot-symbolic"), Self::LogOff => ("Log Out", "system-log-out-symbolic"),
            Self::Settings => ("Aero Settings", "emblem-system-symbolic"), Self::PowerOff => ("Shut Down", "system-shutdown-symbolic"),
        }
    }
    pub const fn label(self) -> &'static str { self.meta().0 }
    pub const fn icon_name(self) -> &'static str { self.meta().1 }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowerRailLayout { pub inline_secondary: Vec<PowerRailAction>, pub overflow: Vec<PowerRailAction> }
impl PowerRailLayout {
    pub fn has_overflow(&self) -> bool { !self.overflow.is_empty() }
    pub fn focus_slot_count(&self) -> usize { self.inline_secondary.len() + 1 + usize::from(self.has_overflow()) }
}
pub fn power_rail_layout(sidebar_width: u32) -> PowerRailLayout {
    let avail = sidebar_width.clamp(SIDEBAR_MIN_W, SIDEBAR_MAX_W).saturating_sub(6);
    if avail >= 170 { return PowerRailLayout { inline_secondary: PowerRailAction::SECONDARY_COLLAPSE_ORDER.to_vec(), overflow: Vec::new() }; }
    let over_n = PowerRailAction::SECONDARY_COLLAPSE_ORDER.len() - ((avail.saturating_sub(42) / 29) as usize).min(4);
    PowerRailLayout { overflow: PowerRailAction::SECONDARY_COLLAPSE_ORDER[..over_n].to_vec(), inline_secondary: PowerRailAction::SECONDARY_COLLAPSE_ORDER[over_n..].to_vec() }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SidebarMetrics { pub width: u32, pub icon_only: bool, pub avatar_frame_px: f32, pub avatar_inner_px: f32, pub place_icon_px: u16, pub fav_icon_px: u16, pub row_height_px: f32 }
impl SidebarMetrics {
    pub fn for_width(raw: u32) -> Self {
        let w = raw.clamp(SIDEBAR_MIN_W, SIDEBAR_MAX_W);
        if w > SIDEBAR_ICON_ONLY_THRESHOLD { return Self { width: w, icon_only: false, avatar_frame_px: 48.0, avatar_inner_px: 38.0, place_icon_px: 18, fav_icon_px: 24, row_height_px: 32.0 }; }
        let (af, (pi, fi, rh)) = ((w as f32 - 8.0).clamp(36.0, 56.0), if w >= 60 { (22, 28, 38.0) } else { (20, 24, 34.0) });
        Self { width: w, icon_only: true, avatar_frame_px: af, avatar_inner_px: (af * 0.79).round(), place_icon_px: pi, fav_icon_px: fi, row_height_px: rh }
    }
}

pub fn min_popup_width_for_sidebar(sw: u32) -> u32 { MIN_POPUP_WIDTH_PX.max(sw.clamp(SIDEBAR_MIN_W, SIDEBAR_MAX_W) + NON_SIDEBAR_MIN_W) }
pub fn compute_top_right_resize(c: Point, th: u32, ri: f32, ti: f32, ov: u32, sw: u32) -> (u32, u32) {
    let (min_w, safe_th) = (min_popup_width_for_sidebar(sw), th.clamp(MIN_POPUP_HEIGHT_PX, MAX_POPUP_HEIGHT_PX + AVATAR_OVERHANG_PX));
    let raw_w = if c.x.is_finite() && ri.is_finite() { (c.x + ri).round() } else { min_w as f32 };
    let raw_h = if c.y.is_finite() && ti.is_finite() { (safe_th as f32 - c.y + ti).round() - ov as f32 } else { MIN_POPUP_HEIGHT_PX as f32 };
    (raw_w.clamp(min_w as f32, MAX_POPUP_WIDTH_PX as f32) as u32, raw_h.clamp(MIN_POPUP_HEIGHT_PX as f32, MAX_POPUP_HEIGHT_PX as f32) as u32)
}
pub fn compute_sidebar_resize(sw: u32, sx: f32, cx: f32, pw: u32) -> u32 {
    let max_sw = pw.saturating_sub(NON_SIDEBAR_MIN_W).clamp(SIDEBAR_MIN_W, SIDEBAR_MAX_W);
    let raw = if sx.is_finite() && cx.is_finite() { (sw as f32 + (cx - sx)).round() } else { sw as f32 };
    raw.clamp(SIDEBAR_MIN_W as f32, max_sw as f32) as u32
}
pub fn compute_virtual_window(total: usize, scroll_y: f32, viewport_h: f32, stride: f32, overscan: usize) -> (usize, usize) {
    if total == 0 || !stride.is_finite() || stride <= 0.0 { return (0, 0); }
    let sy = if scroll_y.is_finite() { scroll_y.max(0.0) } else { 0.0 };
    let vh = if viewport_h.is_finite() && viewport_h > 0.0 { viewport_h } else { 420.0 };
    let first = (sy / stride).floor() as usize;
    let vis = (vh / stride).ceil() as usize + 1;
    let start = first.saturating_sub(overscan).min(total);
    let end = first.saturating_add(vis).saturating_add(overscan).min(total);
    (start, end.max(start))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PopupGeometry { pub width: u32, pub main_glass_h: u32, pub total_h: u32, pub overhang_px: u32, pub sidebar_w: f32, pub categories_w: f32, pub results_w: f32, pub list_viewport_h: f32, pub categories_rect: Rectangle }

pub fn default_favorite_apps() -> Vec<String> { ["firefox", "com.system76.CosmicFiles", "com.system76.CosmicTerm", "com.system76.CosmicEdit", "com.system76.CosmicSettings"].into_iter().map(String::from).collect() }

fn serde_none<T>() -> Option<T> { None }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StartConfig {
    #[serde(alias = "pinned_ids")] pub favorite_apps: Vec<String>,
    pub recent_ids: Vec<String>, pub popup_width: u32, pub popup_height: u32, pub sidebar_width: u32,
    pub search_position: SearchPosition, pub category_hover: bool, pub show_descriptions: bool,
    pub show_recent_files: bool, pub avatar_overhang: bool, pub compact_right_list: bool,
    pub hide_sidebar_icons: bool, pub places: PlacesConfig,
    #[serde(default = "serde_none")] pub sidebar_shortcuts: Option<Vec<SidebarShortcut>>,
    #[serde(default = "serde_none")] pub show_gtk_bookmarks: Option<bool>,
    pub collapsible_third_column: bool,
}
impl Default for StartConfig {
    fn default() -> Self {
        Self {
            favorite_apps: default_favorite_apps(), recent_ids: Vec::new(), popup_width: DEFAULT_POPUP_WIDTH_PX, popup_height: DEFAULT_POPUP_HEIGHT_PX,
            sidebar_width: SIDEBAR_DEFAULT_W, search_position: SearchPosition::Bottom, category_hover: true, show_descriptions: true,
            show_recent_files: true, avatar_overhang: true, compact_right_list: false, hide_sidebar_icons: false, places: PlacesConfig::default(),
            sidebar_shortcuts: Some(default_sidebar_shortcuts()), show_gtk_bookmarks: Some(true),
            collapsible_third_column: false,
        }
    }
}
impl StartConfig {
    pub fn clamped_sidebar_width(&self) -> u32 {
        let max_sw = self.popup_width.clamp(MIN_POPUP_WIDTH_PX, MAX_POPUP_WIDTH_PX).saturating_sub(NON_SIDEBAR_MIN_W).clamp(SIDEBAR_MIN_W, SIDEBAR_MAX_W);
        self.sidebar_width.clamp(SIDEBAR_MIN_W, max_sw)
    }
    pub fn sidebar_metrics(&self) -> SidebarMetrics { SidebarMetrics::for_width(self.clamped_sidebar_width()) }
    pub fn sidebar_row_height(&self) -> f32 { let sm = self.sidebar_metrics(); if self.hide_sidebar_icons && !sm.icon_only { 28.0 } else { sm.row_height_px } }
    pub fn power_rail_layout(&self) -> PowerRailLayout { power_rail_layout(self.clamped_sidebar_width()) }
    pub fn geometry(&self) -> PopupGeometry {
        let sw = self.clamped_sidebar_width();
        let (width, main_glass_h, overhang_px) = (self.popup_width.clamp(min_popup_width_for_sidebar(sw), MAX_POPUP_WIDTH_PX), self.popup_height.clamp(MIN_POPUP_HEIGHT_PX, MAX_POPUP_HEIGHT_PX), if self.avatar_overhang { AVATAR_OVERHANG_PX } else { 0 });
        let (sidebar_w, cx) = (sw as f32, 8.0 + sw as f32 + SIDEBAR_DIVIDER_W + 2.0);
        let iw = (width as f32 - cx - 11.0).max(316.0);
        let pref: f32 = if width <= 560 { 136.0 } else if width <= 640 { 152.0 } else if width >= 780 { 176.0 } else { 168.0 };
        let cw = pref.min((iw - MIN_RESULTS_W as f32).max(MIN_CATEGORIES_W as f32));
        let vh = ((main_glass_h as f32 - 19.0).max(200.0) - SEARCH_WELL_H).max(160.0);
        let cy = overhang_px as f32 + 10.0 + if self.search_position == SearchPosition::Top { SEARCH_WELL_H } else { 0.0 };
        PopupGeometry { width, main_glass_h, total_h: main_glass_h + overhang_px, overhang_px, sidebar_w, categories_w: cw, results_w: (iw - cw).max(MIN_RESULTS_W as f32), list_viewport_h: vh, categories_rect: Rectangle { x: cx, y: cy, width: cw, height: vh } }
    }
    pub fn is_favorite(&self, id: &str) -> bool { self.favorite_apps.iter().any(|p| p.eq_ignore_ascii_case(id)) }
    pub fn toggle_favorite(&mut self, id: &str) -> bool {
        if let Some(p) = self.favorite_apps.iter().position(|p| p.eq_ignore_ascii_case(id)) { self.favorite_apps.remove(p); false } else { self.favorite_apps.push(id.to_string()); true }
    }
    pub fn move_favorite(&mut self, idx: usize, d: isize) -> bool {
        let t = idx as isize + d;
        if idx >= self.favorite_apps.len() || t < 0 || t >= self.favorite_apps.len() as isize { return false; }
        self.favorite_apps.swap(idx, t as usize); true
    }
    pub fn record_recent(&mut self, id: &str) {
        let t = id.trim();
        if !t.is_empty() { self.recent_ids.retain(|e| !e.eq_ignore_ascii_case(t)); self.recent_ids.insert(0, t.to_string()); self.recent_ids.truncate(MAX_RECENT_IDS); }
    }
    pub fn shortcuts(&self) -> &[SidebarShortcut] { self.sidebar_shortcuts.as_deref().unwrap_or(&[]) }
    fn shortcuts_mut(&mut self) -> &mut Vec<SidebarShortcut> {
        let places = self.places;
        self.sidebar_shortcuts.get_or_insert_with(|| shortcuts_from_places(&places))
    }
    pub fn gtk_bookmarks_enabled(&self) -> bool { self.show_gtk_bookmarks.unwrap_or(self.places.bookmarks) }
    pub fn set_gtk_bookmarks_enabled(&mut self, v: bool) { self.show_gtk_bookmarks = Some(v); self.places.bookmarks = v; }
    pub fn has_builtin_place(&self, place: BuiltinPlace) -> bool { self.shortcuts().iter().any(|s| s.kind == ShortcutKind::Place(place)) }
    pub fn add_shortcut(&mut self, shortcut: SidebarShortcut) { self.shortcuts_mut().push(shortcut); }
    pub fn update_shortcut(&mut self, idx: usize, shortcut: SidebarShortcut) -> bool {
        let list = self.shortcuts_mut();
        if let Some(slot) = list.get_mut(idx) { *slot = shortcut; true } else { false }
    }
    pub fn remove_shortcut(&mut self, idx: usize) -> bool {
        let list = self.shortcuts_mut();
        if idx < list.len() { list.remove(idx); true } else { false }
    }
    pub fn toggle_shortcut(&mut self, idx: usize) -> bool {
        let list = self.shortcuts_mut();
        if let Some(slot) = list.get_mut(idx) { slot.enabled = !slot.enabled; true } else { false }
    }
    pub fn move_shortcut(&mut self, idx: usize, d: isize) -> bool {
        let list = self.shortcuts_mut();
        let t = idx as isize + d;
        if idx >= list.len() || t < 0 || t >= list.len() as isize { return false; }
        list.swap(idx, t as usize); true
    }
}


/// Width of the hairline divider between the categories column and the results column.
pub const COLUMN_DIVIDER_W: f32 = 1.0;
/// Smallest compact (2-column) width; keeps the categories column and search well usable.
pub const MIN_COMPACT_WIDTH_PX: u32 = 280;
/// Sweep duration for the collapsible third column (~140-180 ms window).
pub const DRAWER_SWEEP_MS: u64 = 160;

/// Compact 2-column width: the full menu minus the results column and its divider.
/// The categories column keeps exactly the width it has in the expanded 3-column layout.
pub fn compact_width_for(g: &PopupGeometry) -> u32 {
    let cut = (g.results_w + COLUMN_DIVIDER_W).round().max(0.0) as u32;
    g.width.saturating_sub(cut).max(MIN_COMPACT_WIDTH_PX).min(g.width)
}

/// Ease-out cubic: fast start, gentle landing.
pub fn ease_out_cubic(t: f32) -> f32 {
    let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 1.0 };
    1.0 - (1.0 - t).powi(3)
}

/// Visible glass width for a sweep position `p` (0 = compact 2-column, 1 = expanded 3-column).
pub fn sweep_width(compact: u32, full: u32, p: f32) -> u32 {
    if full <= compact { return full; }
    let p = if p.is_finite() { p.clamp(0.0, 1.0) } else { 1.0 };
    (compact as f32 + (full - compact) as f32 * p).round() as u32
}

/// What a category click does to the collapsible third column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawerClick { Expand, Collapse, Switch }

pub fn drawer_click(revealed: bool, clicked_active: bool) -> DrawerClick {
    match (revealed, clicked_active) {
        (false, _) => DrawerClick::Expand,
        (true, true) => DrawerClick::Collapse,
        (true, false) => DrawerClick::Switch,
    }
}

pub fn config_path() -> PathBuf { aero_common::pins::xdg_config_dir().join("aerospace/aero-start.ron") }
pub fn load_config_from(path: &Path) -> StartConfig {
    let mut c: StartConfig = aero_common::load_ron_or_default(path);
    if c.sidebar_shortcuts.is_none() { c.sidebar_shortcuts = Some(shortcuts_from_places(&c.places)); }
    if c.show_gtk_bookmarks.is_none() { c.show_gtk_bookmarks = Some(c.places.bookmarks); }
    c.sidebar_width = c.clamped_sidebar_width();
    c.popup_width = c.popup_width.clamp(min_popup_width_for_sidebar(c.sidebar_width), MAX_POPUP_WIDTH_PX);
    c.popup_height = c.popup_height.clamp(MIN_POPUP_HEIGHT_PX, MAX_POPUP_HEIGHT_PX);
    c
}
pub fn load_config() -> StartConfig { load_config_from(&config_path()) }
pub fn save_config_to(cfg: &StartConfig, path: &Path) -> io::Result<()> { aero_common::save_ron_atomic(path, cfg) }
pub fn save_config(cfg: &StartConfig) -> io::Result<()> { save_config_to(cfg, &config_path()) }

#[cfg(test)]
mod tests {
    use std::fs;
    use super::*;
    #[test] fn v1_ron_migrates_pinned_ids_and_recent_ids_ignoring_obsolete_fields() {
        let m: StartConfig = ron::from_str(r#"(pinned_ids: ["org.mozilla.firefox", "com.system76.CosmicTerm"], recent_ids: ["com.system76.CosmicEdit"], visible_rows: 11, quick_links: [(id: "home", label: "$USER", target: "home", enabled: true, separator_before: false)], show_status_bar: true, size_preset: Large)"#).unwrap();
        assert_eq!((m.favorite_apps.as_slice(), m.recent_ids.as_slice(), m.popup_width, m.popup_height, m.sidebar_width, m.search_position), (&["org.mozilla.firefox".to_string(), "com.system76.CosmicTerm".to_string()][..], &["com.system76.CosmicEdit".to_string()][..], DEFAULT_POPUP_WIDTH_PX, DEFAULT_POPUP_HEIGHT_PX, SIDEBAR_DEFAULT_W, SearchPosition::Bottom));
        assert!(m.category_hover && m.show_descriptions && m.show_recent_files && m.avatar_overhang && !m.compact_right_list);
        assert!(!m.collapsible_third_column);
    }
    #[test] fn collapsible_third_column_defaults_off_and_roundtrips_through_ron() {
        assert!(!StartConfig::default().collapsible_third_column);
        assert!(!ron::from_str::<StartConfig>("(popup_width: 640)").unwrap().collapsible_third_column);
        let dir = std::env::temp_dir().join(format!("aero-start-drawer-cfg-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let (path, cfg) = (dir.join("aero-start.ron"), StartConfig { collapsible_third_column: true, ..Default::default() });
        save_config_to(&cfg, &path).unwrap();
        assert!(load_config_from(&path).collapsible_third_column);
        let _ = fs::remove_dir_all(&dir);
    }
    #[test] fn compact_width_hides_exactly_results_column_and_divider() {
        for (w, sw) in [(700, 182), (526, 179), (620, 182), (780, 120), (529, 182)] {
            let cfg = StartConfig { popup_width: w, sidebar_width: sw, ..Default::default() };
            let g = cfg.geometry();
            let c = compact_width_for(&g);
            assert!(c < g.width, "{w}/{sw}: compact {c} full {}", g.width);
            assert_eq!(g.width - c, (g.results_w + COLUMN_DIVIDER_W).round() as u32);
            // Categories column keeps its expanded width inside the compact menu.
            assert!(c as f32 > g.categories_rect.x + g.categories_w);
        }
    }
    #[test] fn sweep_eases_out_and_spans_compact_to_full() {
        assert_eq!(ease_out_cubic(0.0), 0.0);
        assert!((ease_out_cubic(1.0) - 1.0).abs() < 1e-6);
        assert!(ease_out_cubic(0.5) > 0.5);
        assert!(ease_out_cubic(0.25) - ease_out_cubic(0.0) > ease_out_cubic(1.0) - ease_out_cubic(0.75));
        assert_eq!(sweep_width(380, 700, 0.0), 380);
        assert_eq!(sweep_width(380, 700, 1.0), 700);
        let mid = sweep_width(380, 700, ease_out_cubic(0.5));
        assert!(mid > 540 && mid < 700);
        assert_eq!(sweep_width(500, 500, 0.3), 500);
    }
    #[test] fn drawer_click_expands_collapses_same_and_switches_other() {
        assert_eq!(drawer_click(false, false), DrawerClick::Expand);
        assert_eq!(drawer_click(false, true), DrawerClick::Expand);
        assert_eq!(drawer_click(true, true), DrawerClick::Collapse);
        assert_eq!(drawer_click(true, false), DrawerClick::Switch);
    }
    #[test] fn compact_right_list_defaults_off_and_roundtrips_through_ron() {
        assert!(!StartConfig::default().compact_right_list && !ron::from_str::<StartConfig>("(show_descriptions: false)").unwrap().compact_right_list);
        let dir = std::env::temp_dir().join(format!("aero-start-compact-cfg-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir); let (path, cfg) = (dir.join("aero-start.ron"), StartConfig { compact_right_list: true, ..Default::default() });
        save_config_to(&cfg, &path).unwrap();
        assert!(fs::read_to_string(&path).unwrap().contains("compact_right_list: true") && load_config_from(&path) == cfg);
        let _ = fs::remove_dir_all(&dir);
    }
    #[test] fn v2_roundtrip_persists_popup_and_sidebar_dimensions_and_clamps_on_load() {
        let dir = std::env::temp_dir().join(format!("aero-start-v2-cfg-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir); let path = dir.join("aero-start.ron");
        let mut cfg = StartConfig { popup_width: 840, popup_height: 610, sidebar_width: 64, search_position: SearchPosition::Top, category_hover: false, ..Default::default() };
        cfg.places.toggle(PlaceToggle::Home);
        assert!(cfg.places.home && cfg.toggle_favorite("com.system76.CosmicStore") && cfg.is_favorite("COM.SYSTEM76.COSMICSTORE"));
        let last = cfg.favorite_apps.len() - 1;
        assert!(cfg.move_favorite(last, -1) && !cfg.move_favorite(0, -1) && !cfg.move_favorite(last, 1) && !cfg.toggle_favorite("com.system76.CosmicStore"));
        for i in 0..30 { cfg.record_recent(&format!("app.{i}")); }
        assert_eq!((cfg.recent_ids.len(), cfg.recent_ids[0].as_str()), (MAX_RECENT_IDS, "app.29"));
        cfg.record_recent("APP.15"); assert_eq!(cfg.recent_ids[0], "APP.15");
        save_config_to(&cfg, &path).unwrap(); let loaded = load_config_from(&path); assert_eq!(loaded, cfg);
        save_config_to(&StartConfig { popup_width: 9999, popup_height: 50, sidebar_width: 10, ..loaded }, &path).unwrap();
        let cl = load_config_from(&path);
        assert_eq!((cl.popup_width, cl.popup_height, cl.sidebar_width), (MAX_POPUP_WIDTH_PX, MIN_POPUP_HEIGHT_PX, SIDEBAR_MIN_W));
        let _ = fs::remove_dir_all(&dir);
    }
    #[test] fn popup_resize_clamps_to_safe_bounds_and_respects_sidebar_width() {
        assert_eq!((min_popup_width_for_sidebar(SIDEBAR_MIN_W), min_popup_width_for_sidebar(SIDEBAR_ICON_ONLY_THRESHOLD), min_popup_width_for_sidebar(SIDEBAR_MAX_W)), (480, 480, 529));
        for (w, h, sw) in [(400, 300, 48), (480, 420, 48), (500, 420, 182), (700, 490, 182), (1400, 1200, 182)] {
            let g = StartConfig { popup_width: w, popup_height: h, sidebar_width: sw, ..Default::default() }.geometry();
            assert!((MIN_POPUP_WIDTH_PX..=MAX_POPUP_WIDTH_PX).contains(&g.width) && (MIN_POPUP_HEIGHT_PX..=MAX_POPUP_HEIGHT_PX).contains(&g.main_glass_h) && g.results_w >= MIN_RESULTS_W as f32 && g.categories_w >= MIN_CATEGORIES_W as f32 && g.categories_rect.x > g.sidebar_w);
        }
    }
    #[test] fn top_right_resize_keeps_cursor_locked_without_feedback_drift() {
        for (pt, th, exp) in [(Point::new(692.0, 6.0), 490, (700, 490)), (Point::new(732.0, -24.0), 490, (740, 520)), (Point::new(732.0, 6.0), 520, (740, 520)), (Point::new(2000.0, -900.0), 520, (MAX_POPUP_WIDTH_PX, MAX_POPUP_HEIGHT_PX)), (Point::new(100.0, 400.0), 520, (529, MIN_POPUP_HEIGHT_PX))] {
            assert_eq!(compute_top_right_resize(pt, th, 8.0, 6.0, 0, 182), exp);
        }
        assert_eq!(compute_top_right_resize(Point::new(f32::NAN, f32::INFINITY), 0, f32::NAN, 0.0, 22, 182), (529, MIN_POPUP_HEIGHT_PX));
    }
    #[test] fn sidebar_resize_clamps_between_single_icon_rail_and_max() {
        assert_eq!((compute_sidebar_resize(182, 190.0, 10.0, 700), compute_sidebar_resize(48, 56.0, 400.0, 700), compute_sidebar_resize(182, 190.0, 130.0, 700), compute_sidebar_resize(60, 68.0, 300.0, 480)), (SIDEBAR_MIN_W, SIDEBAR_MAX_W, 122, 133));
        assert_eq!(compute_sidebar_resize(120, f32::NAN, 10.0, 700), 120);
    }
    #[test] fn power_rail_collapses_progressively_from_182px_down_to_48px() {
        use PowerRailAction::*;
        for (w, inl, ov, s) in [(182, 5, vec![], 6), (168, 4, vec![Lock], 6), (140, 3, vec![Lock, Suspend], 5), (112, 2, vec![Lock, Suspend, Reboot], 4), (84, 1, vec![Lock, Suspend, Reboot, LogOff], 3)] {
            let l = power_rail_layout(w); assert_eq!((l.inline_secondary.len(), l.focus_slot_count(), l.overflow), (inl, s, ov));
        }
        assert_eq!(power_rail_layout(84).inline_secondary, vec![Settings]);
        for w in [76, 60, 48] { let l = power_rail_layout(w); assert!(l.inline_secondary.is_empty() && l.overflow == PowerRailAction::SECONDARY_COLLAPSE_ORDER && l.focus_slot_count() == 2); }
        let mut prev = 5usize;
        for w in SIDEBAR_MIN_W..=SIDEBAR_MAX_W { let l = power_rail_layout(w); assert!(l.inline_secondary.len() + l.overflow.len() == 5 && l.overflow.len() <= prev); prev = l.overflow.len(); }
        assert_eq!(prev, 0);
    }
    #[test] fn sidebar_metrics_snaps_to_icon_only_at_threshold_and_scales_icons() {
        let (f, a, r) = (SidebarMetrics::for_width(182), SidebarMetrics::for_width(SIDEBAR_ICON_ONLY_THRESHOLD), SidebarMetrics::for_width(SIDEBAR_MIN_W));
        assert!(!f.icon_only && f.avatar_frame_px == 48.0 && f.fav_icon_px == 24 && !SidebarMetrics::for_width(SIDEBAR_ICON_ONLY_THRESHOLD + 1).icon_only);
        assert!(a.icon_only && a.avatar_frame_px == 56.0 && a.fav_icon_px == 28 && r.icon_only && r.width == SIDEBAR_MIN_W && r.avatar_frame_px == 40.0 && r.fav_icon_px == 24 && r.place_icon_px == 20);
    }
    #[test] fn hide_sidebar_icons_and_custom_shortcuts_persist_and_migrate_legacy_places() {
        let dir = std::env::temp_dir().join(format!("aero-start-shortcuts-cfg-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("aero-start.ron");
        fs::write(&path, "(places: (home: true, desktop: false, downloads: true, documents: false, music: true, pictures: false, videos: false, bookmarks: false))").unwrap();
        let mut migrated = load_config_from(&path);
        assert!(!migrated.hide_sidebar_icons && !migrated.gtk_bookmarks_enabled());
        assert_eq!(migrated.shortcuts().iter().map(|s| s.label.as_str()).collect::<Vec<_>>(), vec!["Home", "Downloads", "Music"]);
        migrated.hide_sidebar_icons = true;
        assert_eq!(migrated.sidebar_row_height(), 28.0);
        migrated.add_shortcut(SidebarShortcut { id: "c1".into(), label: "Monitor".into(), kind: ShortcutKind::Command("foot -e htop".into()), icon: None, enabled: true });
        assert!(migrated.move_shortcut(3, -1) && migrated.shortcuts()[2].label == "Monitor");
        assert!(migrated.toggle_shortcut(0) && !migrated.shortcuts()[0].enabled);
        assert!(migrated.remove_shortcut(1));
        save_config_to(&migrated, &path).unwrap();
        assert_eq!(load_config_from(&path), migrated);
        let _ = fs::remove_dir_all(&dir);
    }
    #[test] fn virtual_window_clamps_bounds_and_handles_edge_cases() {
        assert_eq!(compute_virtual_window(0, 100.0, 400.0, 40.0, 4), (0, 0));
        assert_eq!(compute_virtual_window(200, 0.0, 400.0, 40.0, 4), (0, 15));
        assert_eq!(compute_virtual_window(200, 800.0, 400.0, 40.0, 4), (16, 35));
        assert_eq!(compute_virtual_window(10, 5000.0, 400.0, 40.0, 4), (10, 10));
    }
}
