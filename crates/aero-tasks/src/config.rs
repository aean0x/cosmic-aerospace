// SPDX-License-Identifier: GPL-3.0-only

use aero_common::panel::PanelMetrics;
pub use aero_common::tasks_config::{CombineMode, TasksConfig, load_tasks_config};

/// Minimum labeled taskbar button width before `CombineWhenFull` begins collapsing
/// multi-window groups (largest groups first), matching Windows 7's gradual shrink curve.
pub const MIN_EXPANDED_BTN_W: f32 = 110.0;
/// Hard floor for extreme overflow in `NeverCombine` or when every group is already collapsed.
pub const HARD_MIN_LABELED_BTN_W: f32 = 72.0;

/// Smooth Win7 launch flash ease-out glow envelope over `0..650ms` (returns `0.0` at/after `650ms`).
pub const LAUNCH_FLASH_DURATION_MS: u64 = 650;
/// Fallback timeout for keeping a clicked pinned taskbar icon highlighted while its window opens.
pub const LAUNCH_PENDING_TIMEOUT_MS: u64 = 10_000;

/// Bounded Win7 orange attention/urgent flash: 6 smooth pulses over `4800ms`, then holds a
/// steady warm orange Aero glow (`URGENT_STEADY_INTENSITY`) with ZERO active timer (`0.00%` CPU).
pub const URGENT_FLASH_CYCLES: u64 = 6;
pub const URGENT_CYCLE_MS: u64 = 800;
pub const URGENT_FLASH_DURATION_MS: u64 = URGENT_FLASH_CYCLES * URGENT_CYCLE_MS;
pub const URGENT_STEADY_INTENSITY: f32 = 0.78;

/// Ease-out snap duration for taskbar drag-reorder neighbours and drop settle (`~175ms` ease-out cubic).
pub const REORDER_SNAP_DURATION_MS: u64 = 175;

/// Computed per-group layout plan for a horizontal Win7 Superbar.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskbarLayoutPlan {
    /// Width of labeled running buttons (gradually shrunk from `pm.task_expanded_w` down to
    /// `MIN_EXPANDED_BTN_W` before collapsing, or `pm.task_compact_w` in `AlwaysCombine`).
    pub button_width: f32,
    /// Whether each group index is collapsed into a single button (`true`) vs expanded into
    /// side-by-side per-window tiles inside one shared rounded glass frame (`false`).
    pub collapsed_groups: Vec<bool>,
    /// Whether running buttons display window title labels (`false` ONLY for `AlwaysCombine`).
    pub labeled: bool,
}

/// Computes available horizontal space in logical pixels for `aero-tasks` on a horizontal Superbar,
/// subtracting the Start orb slot, right-wing tray/network/audio/clock/peek area, and panel spacing.
pub fn available_taskbar_width_px(output_width_px: Option<u32>, pm: &PanelMetrics) -> f32 {
    let out_w = output_width_px.unwrap_or(1920).max(640) as f32;
    // Right wing reservation: status-area tray (~120px) + network + audio + clock + peek + breathing room.
    let right_wing_reserved = pm.tray_slot_w * 2.0
        + pm.clock_w
        + pm.show_desktop_w
        + if pm.small_icons { 126.0 } else { 150.0 };
    (out_w - pm.start_slot_w - right_wing_reserved - 24.0).max(320.0)
}

/// Computes the exact Windows 7 taskbar layout plan for the given visible per-group window counts:
/// - `AlwaysCombine`: every group is collapsed, icon-only (`labeled = false`), width `compact_btn_w`.
/// - `NeverCombine`: no group is collapsed (`labeled = true`), gradual shrink down to `HARD_MIN_LABELED_BTN_W`.
/// - `CombineWhenFull`:
///   1. Starts uncollapsed with labeled buttons (`max_expanded_w`, e.g. `160px`), `0px` internal gap
///      between same-program tiles and `group_gap` between distinct groups.
///   2. Gradually shrinks button width from `max_expanded_w` down to `min_expanded_w` (`110px`).
///   3. Only once buttons would shrink below `min_expanded_w` (`110px`), collapses multi-window
///      groups **largest group first** (ties broken rightmost) into a single **labeled** button
///      showing the group's MRU window title.
pub fn plan_taskbar_layout(
    mode: CombineMode,
    group_window_counts: &[usize],
    compact_btn_w: f32,
    max_expanded_w: f32,
    min_expanded_w: f32,
    group_gap: f32,
    available_width_px: f32,
) -> TaskbarLayoutPlan {
    let n = group_window_counts.len();
    if n == 0 {
        return TaskbarLayoutPlan {
            button_width: max_expanded_w,
            collapsed_groups: Vec::new(),
            labeled: mode != CombineMode::AlwaysCombine,
        };
    }

    match mode {
        CombineMode::AlwaysCombine => TaskbarLayoutPlan {
            button_width: compact_btn_w,
            collapsed_groups: vec![true; n],
            labeled: false,
        },
        CombineMode::NeverCombine => {
            let pinned_unrunning = group_window_counts.iter().filter(|&&c| c == 0).count();
            let labeled_slots: usize = group_window_counts.iter().copied().sum();
            let fixed_w = (pinned_unrunning as f32) * compact_btn_w
                + (n.saturating_sub(1) as f32) * group_gap;
            let btn_w = if labeled_slots == 0 {
                max_expanded_w
            } else {
                let per_slot = (available_width_px - fixed_w) / (labeled_slots as f32);
                per_slot.clamp(HARD_MIN_LABELED_BTN_W, max_expanded_w)
            };
            TaskbarLayoutPlan {
                button_width: btn_w,
                collapsed_groups: vec![false; n],
                labeled: true,
            }
        }
        CombineMode::CombineWhenFull => {
            let pinned_unrunning = group_window_counts.iter().filter(|&&c| c == 0).count();
            let fixed_w = (pinned_unrunning as f32) * compact_btn_w
                + (n.saturating_sub(1) as f32) * group_gap;
            let mut collapsed = vec![false; n];

            let count_labeled_slots = |collapsed: &[bool]| -> usize {
                group_window_counts
                    .iter()
                    .enumerate()
                    .map(|(i, &c)| {
                        if c == 0 {
                            0
                        } else if collapsed[i] {
                            1
                        } else {
                            c
                        }
                    })
                    .sum()
            };

            loop {
                let slots = count_labeled_slots(&collapsed);
                if slots == 0 {
                    return TaskbarLayoutPlan {
                        button_width: max_expanded_w,
                        collapsed_groups: collapsed,
                        labeled: true,
                    };
                }
                let needed_at_min = fixed_w + (slots as f32) * min_expanded_w;
                if needed_at_min <= available_width_px {
                    break;
                }
                // Collapse the largest uncollapsed multi-window group first (ties -> rightmost).
                let best = group_window_counts
                    .iter()
                    .enumerate()
                    .filter(|&(i, &c)| !collapsed[i] && c >= 2)
                    .max_by_key(|&(i, &c)| (c, i))
                    .map(|(i, _)| i);
                let Some(idx) = best else {
                    break;
                };
                collapsed[idx] = true;
            }

            let slots = count_labeled_slots(&collapsed);
            let btn_w = if slots == 0 {
                max_expanded_w
            } else {
                let per_slot = (available_width_px - fixed_w) / (slots as f32);
                if per_slot >= min_expanded_w {
                    per_slot.min(max_expanded_w)
                } else {
                    per_slot.clamp(HARD_MIN_LABELED_BTN_W, min_expanded_w)
                }
            };

            TaskbarLayoutPlan {
                button_width: btn_w,
                collapsed_groups: collapsed,
                labeled: true,
            }
        }
    }
}

pub fn launch_flash_intensity(elapsed_ms: u64) -> f32 {
    if elapsed_ms >= LAUNCH_FLASH_DURATION_MS {
        return 0.0;
    }
    let t = elapsed_ms as f32;
    if t < 110.0 {
        ((t / 110.0) * std::f32::consts::FRAC_PI_2).sin()
    } else {
        let u = (t - 110.0) / ((LAUNCH_FLASH_DURATION_MS - 110) as f32);
        let rem = (1.0 - u).clamp(0.0, 1.0);
        rem * rem
    }
}

/// Bounded Win7 orange attention/urgent glow envelope:
/// - `0..URGENT_FLASH_DURATION_MS` (6 smooth sinusoidal pulses over 4.8s): oscillates `0.25..1.0`.
/// - `>= URGENT_FLASH_DURATION_MS`: settles at steady `URGENT_STEADY_INTENSITY` (`0.78`) with
///   no active animation timer required (`0.00%` idle CPU).
pub fn urgent_flash_intensity(elapsed_ms: u64) -> f32 {
    if elapsed_ms >= URGENT_FLASH_DURATION_MS {
        return URGENT_STEADY_INTENSITY;
    }
    let phase = ((elapsed_ms % URGENT_CYCLE_MS) as f32) / (URGENT_CYCLE_MS as f32);
    let wave = 0.5 - 0.5 * (phase * std::f32::consts::TAU).cos();
    0.25 + 0.75 * wave
}

/// Returns `true` only while an urgent button is still in its finite pulsing window.
pub fn urgent_flash_is_animating(elapsed_ms: u64) -> bool {
    elapsed_ms < URGENT_FLASH_DURATION_MS
}

/// Tracks pinned taskbar apps currently launching so the clicked icon stays highlighted
/// until a matching Wayland toplevel opens or the fallback timeout expires.
#[derive(Debug, Clone, Default)]
pub struct PendingLaunches {
    entries: std::collections::HashMap<String, (std::time::Instant, u64)>,
    next_token: u64,
}

impl PendingLaunches {
    pub fn mark_launching(&mut self, app_id: &str, now: std::time::Instant) -> u64 {
        self.next_token = self.next_token.wrapping_add(1);
        let token = self.next_token;
        self.entries.insert(app_id.to_lowercase(), (now, token));
        token
    }

    pub fn clear_on_window_open(&mut self, app_id: &str) -> bool {
        self.entries.remove(&app_id.to_lowercase()).is_some()
    }

    pub fn clear_if_token_matches(&mut self, app_id: &str, token: u64) -> bool {
        let key = app_id.to_lowercase();
        if self.entries.get(&key).is_some_and(|&(_, t)| t == token) {
            self.entries.remove(&key);
            return true;
        }
        false
    }

    pub fn prune_expired(&mut self, now: std::time::Instant) -> bool {
        let before = self.entries.len();
        let limit = std::time::Duration::from_millis(LAUNCH_PENDING_TIMEOUT_MS);
        self.entries
            .retain(|_, (started, _)| now.saturating_duration_since(*started) < limit);
        self.entries.len() != before
    }

    pub fn is_launching(&self, app_id: &str, now: std::time::Instant) -> bool {
        let limit = std::time::Duration::from_millis(LAUNCH_PENDING_TIMEOUT_MS);
        self.entries
            .get(&app_id.to_lowercase())
            .is_some_and(|(started, _)| now.saturating_duration_since(*started) < limit)
    }
}

/// Smooth ease-out cubic decay factor `1.0 -> 0.0` over `REORDER_SNAP_DURATION_MS` (~175ms).
pub fn reorder_snap_remaining(elapsed_ms: u64) -> f32 {
    if elapsed_ms >= REORDER_SNAP_DURATION_MS {
        return 0.0;
    }
    let t = (elapsed_ms as f32) / (REORDER_SNAP_DURATION_MS as f32);
    let inv = (1.0 - t).clamp(0.0, 1.0);
    inv * inv * inv
}

#[cfg(test)]
mod tests {
    use aero_common::tasks_config::{load_tasks_config_from, save_tasks_config_to};
    use std::fs;

    use super::*;

    #[test]
    fn tasks_config_roundtrip() {
        let dir = std::env::temp_dir().join(format!("aero-tasks-cfg-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("aero-tasks.ron");

        let mut cfg = TasksConfig::default();
        assert_eq!(cfg.combine_mode, CombineMode::AlwaysCombine);

        cfg.combine_mode = CombineMode::CombineWhenFull;
        save_tasks_config_to(&cfg, &path).unwrap();
        assert_eq!(load_tasks_config_from(&path), cfg);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn combine_when_full_shrinks_gradually_before_collapsing_largest_group_first() {
        // Available width 900px, 2 unrunning pins (120px) + 5 groups (gap 8px) -> fixed = 128px.
        // Remaining for labeled slots = 772px.
        // Counts: [0, 0, 2, 3, 1] -> 6 open windows total -> 772 / 6 = 128.67px (>= 110px)!
        // Must shrink gradually (~128.7px) and NOT collapse ANY group yet!
        let plan = plan_taskbar_layout(
            CombineMode::CombineWhenFull,
            &[0, 0, 2, 3, 1],
            60.0,
            160.0,
            MIN_EXPANDED_BTN_W,
            2.0,
            900.0,
        );
        assert!(plan.labeled);
        assert_eq!(
            plan.collapsed_groups,
            vec![false, false, false, false, false]
        );
        assert!(
            (plan.button_width - 128.666).abs() < 0.2,
            "got {}",
            plan.button_width
        );

        // Now tighten available width to 720px -> fixed = 128px, rem = 592px.
        // 6 windows * 110px = 660px > 592px -> MUST collapse largest group first (index 3, count 3)!
        // After collapsing index 3: slots = 2 + 1 + 1 = 4 -> 592 / 4 = 148px (fits comfortably!).
        let plan2 = plan_taskbar_layout(
            CombineMode::CombineWhenFull,
            &[0, 0, 2, 3, 1],
            60.0,
            160.0,
            MIN_EXPANDED_BTN_W,
            2.0,
            720.0,
        );
        assert!(
            plan2.labeled,
            "collapsed groups in CombineWhenFull must stay labeled"
        );
        assert_eq!(
            plan2.collapsed_groups,
            vec![false, false, false, true, false]
        );
        assert!(
            (plan2.button_width - 148.0).abs() < 0.2,
            "got {}",
            plan2.button_width
        );

        // Tighten further to 520px -> fixed = 128px, rem = 392px.
        // 4 slots * 110px = 440px > 392px -> must ALSO collapse index 2 (count 2) -> 3 slots -> 130.67px.
        let plan3 = plan_taskbar_layout(
            CombineMode::CombineWhenFull,
            &[0, 0, 2, 3, 1],
            60.0,
            160.0,
            MIN_EXPANDED_BTN_W,
            2.0,
            520.0,
        );
        assert!(plan3.labeled);
        assert_eq!(
            plan3.collapsed_groups,
            vec![false, false, true, true, false]
        );
        assert!(
            (plan3.button_width - 130.666).abs() < 0.2,
            "got {}",
            plan3.button_width
        );
    }

    #[test]
    fn always_combine_stays_icon_only_and_never_combine_stays_expanded() {
        let always = plan_taskbar_layout(
            CombineMode::AlwaysCombine,
            &[0, 3, 2],
            60.0,
            160.0,
            MIN_EXPANDED_BTN_W,
            2.0,
            1600.0,
        );
        assert!(!always.labeled);
        assert_eq!(always.collapsed_groups, vec![true, true, true]);
        assert_eq!(always.button_width, 60.0);

        let never = plan_taskbar_layout(
            CombineMode::NeverCombine,
            &[0, 4, 4],
            60.0,
            160.0,
            MIN_EXPANDED_BTN_W,
            2.0,
            900.0,
        );
        assert!(never.labeled);
        assert_eq!(never.collapsed_groups, vec![false, false, false]);
        assert!(never.button_width >= HARD_MIN_LABELED_BTN_W && never.button_width < 110.0);
    }

    #[test]
    fn launch_urgent_and_reorder_curves_are_strictly_bounded() {
        assert_eq!(launch_flash_intensity(0), 0.0);
        assert!(launch_flash_intensity(110) >= 0.98);
        assert_eq!(launch_flash_intensity(LAUNCH_FLASH_DURATION_MS), 0.0);

        assert!(urgent_flash_is_animating(0));
        assert!(urgent_flash_intensity(400) > 0.95);
        assert!(!urgent_flash_is_animating(URGENT_FLASH_DURATION_MS));
        assert_eq!(
            urgent_flash_intensity(URGENT_FLASH_DURATION_MS),
            URGENT_STEADY_INTENSITY
        );
        assert_eq!(
            urgent_flash_intensity(URGENT_FLASH_DURATION_MS + 99_999),
            URGENT_STEADY_INTENSITY
        );

        assert_eq!(reorder_snap_remaining(0), 1.0);
        assert!(reorder_snap_remaining(75) > 0.0 && reorder_snap_remaining(75) < 0.2);
        assert_eq!(reorder_snap_remaining(REORDER_SNAP_DURATION_MS), 0.0);
    }

    #[test]
    fn dynamic_available_width_scales_across_monitor_widths_without_premature_shrink() {
        let pm = PanelMetrics::for_height(40);
        let w1920 = available_taskbar_width_px(Some(1920), &pm);
        let w2560 = available_taskbar_width_px(Some(2560), &pm);
        let w3840 = available_taskbar_width_px(Some(3840), &pm);

        assert!(w1920 > 1400.0 && w1920 < 1700.0, "1920px available={w1920}");
        assert!((w2560 - w1920 - 640.0).abs() < 0.01);
        assert!((w3840 - w2560 - 1280.0).abs() < 0.01);

        let counts9 = vec![1; 9];
        let plan1920 = plan_taskbar_layout(
            CombineMode::NeverCombine,
            &counts9,
            pm.task_compact_w,
            pm.task_expanded_w,
            MIN_EXPANDED_BTN_W,
            2.0,
            w1920,
        );
        assert_eq!(plan1920.button_width, pm.task_expanded_w);

        let counts12 = vec![1; 12];
        let plan1920_12 = plan_taskbar_layout(
            CombineMode::NeverCombine,
            &counts12,
            pm.task_compact_w,
            pm.task_expanded_w,
            MIN_EXPANDED_BTN_W,
            2.0,
            w1920,
        );
        let plan2560_12 = plan_taskbar_layout(
            CombineMode::NeverCombine,
            &counts12,
            pm.task_compact_w,
            pm.task_expanded_w,
            MIN_EXPANDED_BTN_W,
            2.0,
            w2560,
        );
        let plan3840_12 = plan_taskbar_layout(
            CombineMode::NeverCombine,
            &counts12,
            pm.task_compact_w,
            pm.task_expanded_w,
            MIN_EXPANDED_BTN_W,
            2.0,
            w3840,
        );
        assert!(plan1920_12.button_width < pm.task_expanded_w);
        assert_eq!(plan2560_12.button_width, pm.task_expanded_w);
        assert_eq!(plan3840_12.button_width, pm.task_expanded_w);
    }

    #[test]
    fn pending_launches_sets_and_clears_on_matching_window_open() {
        let mut pending = PendingLaunches::default();
        let t0 = std::time::Instant::now();

        assert!(!pending.is_launching("brave-browser", t0));
        pending.mark_launching("Brave-Browser", t0);
        assert!(pending.is_launching("brave-browser", t0));
        assert!(pending.is_launching("BRAVE-BROWSER", t0));

        // Unrelated window opening must not clear the pending pinned launch.
        assert!(!pending.clear_on_window_open("firefox"));
        assert!(pending.is_launching("brave-browser", t0));

        // Matching window opening clears the launch highlight immediately.
        assert!(pending.clear_on_window_open("brave-browser"));
        assert!(!pending.is_launching("brave-browser", t0));
    }

    #[test]
    fn pending_launches_clears_on_timeout_and_respects_relaunch_token() {
        let mut pending = PendingLaunches::default();
        let t0 = std::time::Instant::now();
        let token1 = pending.mark_launching("org.gnome.Nautilus", t0);

        let before_timeout = t0 + std::time::Duration::from_millis(LAUNCH_PENDING_TIMEOUT_MS - 1);
        assert!(pending.is_launching("org.gnome.nautilus", before_timeout));

        // Re-clicking updates the token; stale timeout from click 1 must not clear click 2.
        let t1 = t0 + std::time::Duration::from_millis(2_000);
        let token2 = pending.mark_launching("org.gnome.Nautilus", t1);
        assert_ne!(token1, token2);
        assert!(!pending.clear_if_token_matches("org.gnome.Nautilus", token1));
        assert!(pending.is_launching("org.gnome.Nautilus", t1));

        // Matching token clears it.
        assert!(pending.clear_if_token_matches("org.gnome.Nautilus", token2));
        assert!(!pending.is_launching("org.gnome.Nautilus", t1));

        // Timeout expiry also clears via prune_expired / is_launching.
        pending.mark_launching("steam", t0);
        let at_timeout = t0 + std::time::Duration::from_millis(LAUNCH_PENDING_TIMEOUT_MS);
        assert!(!pending.is_launching("steam", at_timeout));
        assert!(pending.prune_expired(at_timeout));
        assert!(!pending.prune_expired(at_timeout));
    }
}
