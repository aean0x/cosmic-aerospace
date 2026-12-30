// SPDX-License-Identifier: GPL-3.0-only
use std::path::{Path, PathBuf};
use std::{fs, io};
use crate::pins::xdg_config_dir;
use crate::{define_config_watch, write_atomic};

pub const STANDARD_PANEL_HEIGHT: u32 = 40;
pub const SMALL_PANEL_HEIGHT: u32 = 30;
pub const COSMIC_PANEL_CONFIG_ID: &str = "com.system76.CosmicPanel.Panel";
pub const AERO_START_CONFIG_ID: &str = "com.aerospace.AeroStart";
pub const TASKBAR_POPUP_GAP_PX: i32 = -7;
pub const STANDARD_START_SLOT_W: f32 = 57.0;
pub const STANDARD_ORB_H: f32 = 36.0;
pub const SMALL_ORB_H: f32 = 35.0;

pub fn parse_panel_height_str(raw: &str) -> Option<u32> {
    let t = raw.trim();
    if let Some(i) = t.strip_prefix("Custom(").and_then(|s| s.strip_suffix(')')) && let Ok(h) = i.trim().parse::<u32>() {
        return Some(h.clamp(28, 48));
    }
    match t { "XS" => Some(SMALL_PANEL_HEIGHT), "S" => Some(36), "M" => Some(STANDARD_PANEL_HEIGHT), "L" | "XL" => Some(48), _ => None }
}
pub fn panel_config_dir() -> PathBuf { xdg_config_dir().join("cosmic").join(COSMIC_PANEL_CONFIG_ID).join("v1") }
pub fn panel_height_px() -> u32 {
    fs::read_to_string(panel_config_dir().join("size")).ok().and_then(|s| parse_panel_height_str(&s))
        .or_else(|| std::env::var("COSMIC_PANEL_SIZE").ok().and_then(|s| parse_panel_height_str(&s)))
        .unwrap_or(STANDARD_PANEL_HEIGHT)
}
pub fn set_small_icons_mode_in(dir: &Path, small: bool) -> io::Result<()> {
    write_atomic(&dir.join("size_wings"), if small { "None\n" } else { "Some((None, Some(XS)))\n" })?;
    write_atomic(&dir.join("size"), &format!("Custom({})\n", if small { SMALL_PANEL_HEIGHT } else { STANDARD_PANEL_HEIGHT }))
}
pub fn set_small_icons_mode(small: bool) -> io::Result<()> { set_small_icons_mode_in(&panel_config_dir(), small) }
pub fn request_open_aero_settings() -> io::Result<()> {
    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_millis() as u64);
    write_atomic(&xdg_config_dir().join("cosmic").join(AERO_START_CONFIG_ID).join("v1/open_settings_nonce"), &format!("{nonce}\n"))
}
pub fn panel_has_custom_center_or_trailing_left_applets() -> bool {
    let dir = panel_config_dir();
    if fs::read_to_string(dir.join("plugins_center")).ok().is_some_and(|s| !matches!(s.trim(), "" | "None" | "Some([])")) { return true; }
    fs::read_to_string(dir.join("plugins_wings")).ok()
        .and_then(|s| ron::from_str::<Option<(Vec<String>, Vec<String>)>>(s.trim()).ok()).flatten()
        .is_some_and(|(left, _)| left.iter().position(|id| id == crate::tasks_config::AERO_TASKS_CONFIG_ID).is_some_and(|p| p + 1 < left.len()))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PanelMetrics {
    pub bar_h: f32, pub small_icons: bool, pub start_slot_w: f32, pub orb_size: f32,
    pub task_icon_size: u16, pub task_compact_w: f32, pub task_expanded_w: f32, pub task_label_font_size: f32,
    pub clock_w: f32, pub clock_pill_h: f32, pub clock_font_size: f32, pub clock_line_h: f32,
    pub clock_single_line: bool, pub tray_slot_w: f32, pub show_desktop_w: f32,
}
impl PanelMetrics {
    pub fn for_height(height_px: u32) -> Self {
        let clamped = height_px.clamp(28, 48);
        let (bar_h, small) = (clamped as f32, clamped <= 34);
        let orb_size = if small { SMALL_ORB_H } else { (bar_h - 4.0).max(STANDARD_ORB_H) };
        let start_slot_w = if orb_size > STANDARD_ORB_H { (orb_size * (116.0 / 76.0)).round() + 2.0 } else { STANDARD_START_SLOT_W };
        Self {
            bar_h, small_icons: small, start_slot_w, orb_size,
            task_icon_size: if small { 16 } else { 24 },
            task_compact_w: if small { 38.0 } else { 60.0 },
            task_expanded_w: if small { 144.0 } else { 160.0 },
            task_label_font_size: 12.5,
            clock_w: if small { 62.0 } else { 78.0 },
            clock_pill_h: (bar_h - 4.0).max(if small { 24.0 } else { 32.0 }),
            clock_font_size: if small { 11.5 } else { 12.0 },
            clock_line_h: 14.0, clock_single_line: small,
            tray_slot_w: if small { 26.0 } else { 30.0 },
            show_desktop_w: if small { 14.0 } else { 15.0 },
        }
    }
    pub fn orb_sprite_w(&self) -> f32 { (self.start_slot_w - 2.0).max(1.0) }
    pub fn orb_overflow_px(&self) -> f32 { (self.orb_size - self.bar_h).max(0.0) }
    pub fn orb_bleed_px(&self) -> f32 { self.orb_overflow_px().round() }
    #[cfg(test)]
    pub fn orb_screen_edge_clip_px(&self) -> f32 { (self.orb_overflow_px() - self.orb_bleed_px()).max(0.0) }
}

define_config_watch!(pub PanelSizeWatch, "size", u32, |_cfg| panel_height_px());
pub fn panel_size_subscription() -> cosmic::iced::Subscription<u32> { PanelSizeWatch::subscription(COSMIC_PANEL_CONFIG_ID) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_custom_and_named_panel_sizes() {
        for (raw, want) in [("Custom(30)", Some(30)), ("Custom(40)\n", Some(40)), ("XS", Some(30)), ("M", Some(40)), ("invalid", None)] {
            assert_eq!(parse_panel_height_str(raw), want);
        }
    }
    #[test]
    fn metrics_scale_proportionally_for_small_vs_standard_mode() {
        let (std, sm, lg) = (PanelMetrics::for_height(40), PanelMetrics::for_height(30), PanelMetrics::for_height(48));
        assert!(!std.small_icons && std.bar_h == 40.0 && std.orb_size == 36.0 && std.start_slot_w == 57.0 && std.orb_sprite_w() == 55.0);
        assert_eq!((std.orb_bleed_px(), std.orb_overflow_px(), std.orb_screen_edge_clip_px()), (0.0, 0.0, 0.0));
        assert_eq!((std.task_icon_size, std.task_compact_w, std.task_expanded_w, std.task_label_font_size, std.clock_font_size, std.clock_single_line), (24, 60.0, 160.0, 12.5, 12.0, false));
        assert!(sm.small_icons && sm.bar_h == 30.0 && sm.orb_size == 35.0 && sm.start_slot_w == 57.0 && sm.orb_sprite_w() == 55.0);
        assert_eq!((sm.orb_overflow_px(), sm.orb_bleed_px(), sm.orb_screen_edge_clip_px()), (5.0, 5.0, 0.0));
        assert_eq!((sm.task_icon_size, sm.task_compact_w, sm.task_expanded_w, sm.clock_font_size, sm.clock_single_line), (16, 38.0, 144.0, 11.5, true));
        assert!(!lg.small_icons && lg.orb_size == 44.0 && lg.start_slot_w > STANDARD_START_SLOT_W && lg.orb_bleed_px() == 0.0);
    }
    #[test]
    fn small_icons_toggle_writes_size_and_wings_cleanly() {
        let dir = std::env::temp_dir().join(format!("aero-panel-cfg-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for (small, sz, w) in [(true, "Custom(30)", "None"), (false, "Custom(40)", "Some((None, Some(XS)))")] {
            set_small_icons_mode_in(&dir, small).unwrap();
            assert_eq!((fs::read_to_string(dir.join("size")).unwrap().trim(), fs::read_to_string(dir.join("size_wings")).unwrap().trim()), (sz, w));
        }
        let _ = fs::remove_dir_all(&dir);
    }
}
