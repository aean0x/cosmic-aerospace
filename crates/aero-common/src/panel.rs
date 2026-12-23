// SPDX-License-Identifier: GPL-3.0-only

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use cosmic::cosmic_config::{self, CosmicConfigEntry};

use crate::pins::xdg_config_dir;
use crate::write_atomic;

pub const STANDARD_PANEL_HEIGHT: u32 = 40;
pub const SMALL_PANEL_HEIGHT: u32 = 30;
pub const COSMIC_PANEL_CONFIG_ID: &str = "com.system76.CosmicPanel.Panel";
pub const AERO_START_CONFIG_ID: &str = "com.aerospace.AeroStart";
/// Unified vertical popup offset (logical px) separating taskbar Jump Lists, window
/// previews, and tray flyouts cleanly above the top edge of the Superbar.
pub const TASKBAR_POPUP_GAP_PX: i32 = -7;
/// Parses a COSMIC panel size string (from `CosmicPanel.Panel/v1/size` or `COSMIC_PANEL_SIZE`),
/// e.g. `"Custom(30)"`, `"Custom(40)"`, `"XS"`, `"S"`, `"M"`, `"L"`.
pub fn parse_panel_height_str(raw: &str) -> Option<u32> {
    let trimmed = raw.trim();
    if let Some(inner) = trimmed
        .strip_prefix("Custom(")
        .and_then(|s| s.strip_suffix(')'))
        && let Ok(h) = inner.trim().parse::<u32>()
    {
        return Some(h.clamp(28, 48));
    }
    match trimmed {
        "XS" => Some(SMALL_PANEL_HEIGHT),
        "S" => Some(36),
        "M" => Some(STANDARD_PANEL_HEIGHT),
        "L" | "XL" => Some(48),
        _ => None,
    }
}

pub fn panel_config_dir() -> PathBuf {
    xdg_config_dir()
        .join("cosmic")
        .join(COSMIC_PANEL_CONFIG_ID)
        .join("v1")
}

/// Resolves the active Superbar height in logical pixels.
///
/// Priority:
/// 1. `~/.config/cosmic/com.system76.CosmicPanel.Panel/v1/size` (canonical panel height;
///    reading this first prevents right-wing `size_wings = Some((None, Some(XS)))` from
///    shrinking `aero-show-desktop` or `aero-clock` to 30px on a 40px taskbar, and enables
///    instant live runtime toggling without applet restarts).
/// 2. `COSMIC_PANEL_SIZE` env var (fallback when no user config file exists).
/// 3. `STANDARD_PANEL_HEIGHT` (40px).
pub fn panel_height_px() -> u32 {
    let cfg_path = panel_config_dir().join("size");
    if let Ok(raw) = fs::read_to_string(cfg_path)
        && let Some(h) = parse_panel_height_str(&raw)
    {
        return h;
    }
    if let Ok(env_sz) = std::env::var("COSMIC_PANEL_SIZE")
        && let Some(h) = parse_panel_height_str(&env_sz)
    {
        return h;
    }
    STANDARD_PANEL_HEIGHT
}

/// Live-toggles Windows 7 Small Icons taskbar mode (`30px` vs `40px`) by atomically updating
/// `com.system76.CosmicPanel.Panel/v1/size` and `size_wings`.
///
/// - `small_icons == true`: writes `Custom(30)` and `size_wings = None` so `CosmicAppletStatusArea`
///   scales down to `28px` and the entire panel shrinks cleanly to `30px`.
/// - `small_icons == false`: writes `Custom(40)` and `size_wings = Some((None, Some(XS)))` so
///   tray icons stay compact 16px while all `aero-*` applets fill the full `40px` height.
pub fn set_small_icons_mode_in(dir: &Path, small_icons: bool) -> io::Result<()> {
    let size_val = if small_icons {
        format!("Custom({SMALL_PANEL_HEIGHT})\n")
    } else {
        format!("Custom({STANDARD_PANEL_HEIGHT})\n")
    };
    let wings_val = if small_icons {
        "None\n"
    } else {
        "Some((None, Some(XS)))\n"
    };
    write_atomic(&dir.join("size_wings"), wings_val)?;
    write_atomic(&dir.join("size"), &size_val)?;
    Ok(())
}

pub fn set_small_icons_mode(small_icons: bool) -> io::Result<()> {
    set_small_icons_mode_in(&panel_config_dir(), small_icons)
}

/// Signals `aero-start` (via kernel inotify on `com.aerospace.AeroStart/v1/open_settings_nonce`,
/// 0% idle CPU) to open the unified Taskbar & Start Menu Settings view.
pub fn request_open_aero_settings() -> io::Result<()> {
    let dir = xdg_config_dir()
        .join("cosmic")
        .join(AERO_START_CONFIG_ID)
        .join("v1");
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(1);
    write_atomic(&dir.join("open_settings_nonce"), &format!("{nonce}\n"))
}

/// Returns `true` when the user has customized the panel with center applets or extra left-wing
/// applets placed after `AeroTasks` (so `aero-tasks` avoids stretching its empty-space click
/// target into user-placed applets).
pub fn panel_has_custom_center_or_trailing_left_applets() -> bool {
    let dir = panel_config_dir();
    if let Ok(center) = fs::read_to_string(dir.join("plugins_center")) {
        let trimmed = center.trim();
        if !trimmed.is_empty() && trimmed != "None" && trimmed != "Some([])" {
            return true;
        }
    }
    if let Ok(wings) = fs::read_to_string(dir.join("plugins_wings"))
        && let Ok(Some((left, _right))) =
            ron::from_str::<Option<(Vec<String>, Vec<String>)>>(wings.trim())
        && let Some(pos) = left
            .iter()
            .position(|id| id == "com.aerospace.AeroTasks")
        && pos + 1 < left.len()
    {
        return true;
    }
    false
}

/// Standard Windows 7 Start orb slot width (58px, matching the 2x 116x80 orb sprite).
pub const STANDARD_START_SLOT_W: f32 = 58.0;

/// Standard Windows 7 Start orb height (40px, preserved even on smaller 30px taskbars).
pub const STANDARD_ORB_H: f32 = 40.0;

/// Proportional Win7 Superbar layout metrics for Standard (40px) vs Small Icons (30px) mode.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PanelMetrics {
    pub bar_h: f32,
    pub small_icons: bool,
    pub start_slot_w: f32,
    pub orb_size: f32,
    pub task_icon_size: u16,
    pub task_compact_w: f32,
    pub task_expanded_w: f32,
    pub task_label_font_size: f32,
    pub clock_w: f32,
    pub clock_pill_h: f32,
    pub clock_font_size: f32,
    pub clock_line_h: f32,
    pub clock_single_line: bool,
    pub tray_slot_w: f32,
    pub show_desktop_w: f32,
}

impl PanelMetrics {
    pub fn for_height(height_px: u32) -> Self {
        let clamped = height_px.clamp(28, 48);
        let bar_h = clamped as f32;
        let small_icons = clamped <= 34;
        if small_icons {
            Self {
                bar_h,
                small_icons: true,
                start_slot_w: STANDARD_START_SLOT_W,
                orb_size: STANDARD_ORB_H,
                task_icon_size: 16,
                task_compact_w: 38.0,
                task_expanded_w: 144.0,
                task_label_font_size: 12.5,
                clock_w: 62.0,
                clock_pill_h: (bar_h - 4.0).max(24.0),
                clock_font_size: 11.5,
                clock_line_h: 14.0,
                clock_single_line: true,
                tray_slot_w: 26.0,
                show_desktop_w: 14.0,
            }
        } else {
            Self {
                bar_h,
                small_icons: false,
                start_slot_w: STANDARD_START_SLOT_W,
                orb_size: bar_h.max(STANDARD_ORB_H),
                task_icon_size: 24,
                task_compact_w: 60.0,
                task_expanded_w: 160.0,
                task_label_font_size: 12.5,
                clock_w: 78.0,
                clock_pill_h: (bar_h - 4.0).max(32.0),
                clock_font_size: 12.0,
                clock_line_h: 14.0,
                clock_single_line: false,
                tray_slot_w: 30.0,
                show_desktop_w: 15.0,
            }
        }
    }

    /// Total logical pixels by which the full-size Start orb exceeds the taskbar height
    /// when the panel is shorter than the standard 40px height.
    pub fn orb_overflow_px(&self) -> f32 {
        (self.orb_size - self.bar_h).max(0.0)
    }

    /// Logical pixels the full-size Start orb protrudes past the taskbar's inner edge.
    ///
    /// Windows 7 vertically centers the 40px orb on a smaller taskbar (e.g. 30px small
    /// icons), so only half of the overflow bleeds past the inner edge (5px on a 30px
    /// taskbar); the other half is clipped at the screen edge.
    pub fn orb_bleed_px(&self) -> f32 {
        (self.orb_overflow_px() / 2.0).round()
    }

    /// Logical pixels of the full-size Start orb clipped at the screen edge (the outer
    /// taskbar edge) when the orb is vertically centered on a smaller taskbar.
    pub fn orb_screen_edge_clip_px(&self) -> f32 {
        (self.orb_overflow_px() - self.orb_bleed_px()).max(0.0)
    }
}

/// Shared `CosmicConfigEntry` watcher for live Superbar panel height changes (`30px` vs `40px`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PanelSizeWatch {
    pub height_px: u32,
}

impl CosmicConfigEntry for PanelSizeWatch {
    const VERSION: u64 = 1;

    fn write_entry(&self, _config: &cosmic_config::Config) -> Result<(), cosmic_config::Error> {
        Ok(())
    }

    fn get_entry(
        _config: &cosmic_config::Config,
    ) -> Result<Self, (Vec<cosmic_config::Error>, Self)> {
        Ok(Self {
            height_px: panel_height_px(),
        })
    }

    fn update_keys<T: AsRef<str>>(
        &mut self,
        _config: &cosmic_config::Config,
        keys: &[T],
    ) -> (Vec<cosmic_config::Error>, Vec<&'static str>) {
        if keys.iter().any(|k| k.as_ref() == "size") {
            self.height_px = panel_height_px();
            (Vec::new(), vec!["size"])
        } else {
            (Vec::new(), Vec::new())
        }
    }
}

/// Subscribes to live Superbar height changes from `com.system76.CosmicPanel.Panel/v1/size`.
pub fn panel_size_subscription() -> cosmic::iced::Subscription<u32> {
    cosmic_config::config_subscription::<_, PanelSizeWatch>(
        std::any::TypeId::of::<PanelSizeWatch>(),
        std::borrow::Cow::Borrowed(COSMIC_PANEL_CONFIG_ID),
        1,
    )
    .map(|u| u.config.height_px)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_custom_and_named_panel_sizes() {
        assert_eq!(parse_panel_height_str("Custom(30)"), Some(30));
        assert_eq!(parse_panel_height_str("Custom(40)\n"), Some(40));
        assert_eq!(parse_panel_height_str("XS"), Some(30));
        assert_eq!(parse_panel_height_str("M"), Some(40));
        assert_eq!(parse_panel_height_str("invalid"), None);
    }

    #[test]
    fn metrics_scale_proportionally_for_small_vs_standard_mode() {
        let std = PanelMetrics::for_height(40);
        assert!(!std.small_icons);
        assert_eq!(std.bar_h, 40.0);
        assert_eq!(std.orb_size, 40.0);
        assert_eq!(std.start_slot_w, 58.0);
        assert_eq!(std.orb_bleed_px(), 0.0);
        assert_eq!(std.orb_overflow_px(), 0.0);
        assert_eq!(std.orb_screen_edge_clip_px(), 0.0);
        assert_eq!(std.task_icon_size, 24);
        assert_eq!(std.task_compact_w, 60.0);
        assert_eq!(std.task_expanded_w, 160.0);
        assert_eq!(std.task_label_font_size, 12.5);
        assert_eq!(std.clock_font_size, 12.0);
        assert!(!std.clock_single_line);

        let small = PanelMetrics::for_height(30);
        assert!(small.small_icons);
        assert_eq!(small.bar_h, 30.0);
        assert_eq!(small.orb_size, 40.0);
        assert_eq!(small.start_slot_w, 58.0);
        // Win7 vertically centers the 40px orb on the 30px small taskbar:
        // 5px inner-edge bleed + 30px body + 5px screen-edge clip.
        assert_eq!(small.orb_overflow_px(), 10.0);
        assert_eq!(small.orb_bleed_px(), 5.0);
        assert_eq!(small.orb_screen_edge_clip_px(), 5.0);
        assert_eq!(small.task_icon_size, 16);
        assert_eq!(small.task_compact_w, 38.0);
        assert_eq!(small.task_expanded_w, 144.0);
        assert_eq!(small.clock_font_size, 11.5);
        assert!(small.clock_single_line);
    }

    #[test]
    fn small_icons_toggle_writes_size_and_wings_cleanly() {
        let dir = std::env::temp_dir().join(format!("aero-panel-cfg-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);

        set_small_icons_mode_in(&dir, true).unwrap();
        assert_eq!(
            fs::read_to_string(dir.join("size")).unwrap().trim(),
            "Custom(30)"
        );
        assert_eq!(
            fs::read_to_string(dir.join("size_wings")).unwrap().trim(),
            "None"
        );

        set_small_icons_mode_in(&dir, false).unwrap();
        assert_eq!(
            fs::read_to_string(dir.join("size")).unwrap().trim(),
            "Custom(40)"
        );
        assert_eq!(
            fs::read_to_string(dir.join("size_wings")).unwrap().trim(),
            "Some((None, Some(XS)))"
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
