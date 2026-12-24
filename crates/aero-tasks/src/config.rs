// SPDX-License-Identifier: GPL-3.0-only
use std::collections::HashMap;
use std::time::{Duration, Instant};
use aero_common::panel::PanelMetrics;
pub use aero_common::tasks_config::{CombineMode, TasksConfig, load_tasks_config};

pub const MIN_EXPANDED_BTN_W: f32 = 110.0;
pub const HARD_MIN_LABELED_BTN_W: f32 = 72.0;
pub const LAUNCH_FLASH_DURATION_MS: u64 = 650;
pub const LAUNCH_PENDING_TIMEOUT_MS: u64 = 10_000;
pub const URGENT_FLASH_CYCLES: u64 = 6;
pub const URGENT_CYCLE_MS: u64 = 800;
pub const URGENT_FLASH_DURATION_MS: u64 = URGENT_FLASH_CYCLES * URGENT_CYCLE_MS;
pub const URGENT_STEADY_INTENSITY: f32 = 0.78;
pub const REORDER_SNAP_DURATION_MS: u64 = 175;
pub const TASK_WIDTH_ANIM_DURATION_MS: u64 = 180;

#[derive(Debug, Clone, PartialEq)]
pub struct TaskbarLayoutPlan { pub button_width: f32, pub collapsed_groups: Vec<bool>, pub labeled: bool }

pub fn available_taskbar_width_px(output_width_px: Option<u32>, pm: &PanelMetrics) -> f32 {
    let out_w = output_width_px.unwrap_or(1920).max(640) as f32;
    let right = pm.tray_slot_w * 2.0 + pm.clock_w + pm.show_desktop_w + if pm.small_icons { 126.0 } else { 150.0 };
    (out_w - pm.start_slot_w - right - 24.0).max(320.0)
}

pub fn plan_taskbar_layout(mode: CombineMode, counts: &[usize], compact_w: f32, max_w: f32, min_w: f32, gap: f32, avail: f32) -> TaskbarLayoutPlan {
    let n = counts.len();
    if n == 0 { return TaskbarLayoutPlan { button_width: max_w, collapsed_groups: Vec::new(), labeled: mode != CombineMode::AlwaysCombine }; }
    if mode == CombineMode::AlwaysCombine { return TaskbarLayoutPlan { button_width: compact_w, collapsed_groups: vec![true; n], labeled: false }; }
    let fixed = counts.iter().filter(|&&c| c == 0).count() as f32 * compact_w + n.saturating_sub(1) as f32 * gap;
    let mut col = vec![false; n];
    let slots = |col: &[bool]| -> usize { counts.iter().enumerate().map(|(i, &c)| if c == 0 { 0 } else if col[i] { 1 } else { c }).sum() };
    if mode == CombineMode::CombineWhenFull {
        loop {
            let s = slots(&col);
            if s == 0 || fixed + s as f32 * min_w <= avail { break; }
            let Some((idx, _)) = counts.iter().enumerate().filter(|&(i, &c)| !col[i] && c >= 2).max_by_key(|&(i, &c)| (c, i)) else { break };
            col[idx] = true;
        }
    }
    let s = slots(&col);
    let button_width = if s == 0 { max_w } else { ((avail - fixed) / s as f32).clamp(HARD_MIN_LABELED_BTN_W, max_w) };
    TaskbarLayoutPlan { button_width, collapsed_groups: col, labeled: true }
}

pub fn launch_flash_intensity(ms: u64) -> f32 {
    if ms >= LAUNCH_FLASH_DURATION_MS { return 0.0; }
    let t = ms as f32;
    if t < 110.0 { ((t / 110.0) * std::f32::consts::FRAC_PI_2).sin() }
    else { let r = (1.0 - (t - 110.0) / (LAUNCH_FLASH_DURATION_MS - 110) as f32).clamp(0.0, 1.0); r * r }
}
pub fn urgent_flash_intensity(ms: u64) -> f32 {
    if ms >= URGENT_FLASH_DURATION_MS { return URGENT_STEADY_INTENSITY; }
    let p = (ms % URGENT_CYCLE_MS) as f32 / URGENT_CYCLE_MS as f32;
    0.25 + 0.75 * (0.5 - 0.5 * (p * std::f32::consts::TAU).cos())
}
pub fn urgent_flash_is_animating(ms: u64) -> bool { ms < URGENT_FLASH_DURATION_MS }
pub fn reorder_snap_remaining(ms: u64) -> f32 {
    if ms >= REORDER_SNAP_DURATION_MS { return 0.0; }
    let inv = (1.0 - ms as f32 / REORDER_SNAP_DURATION_MS as f32).clamp(0.0, 1.0);
    inv * inv * inv
}
pub fn task_width_anim_progress(ms: u64) -> f32 {
    if ms >= TASK_WIDTH_ANIM_DURATION_MS { return 1.0; }
    let inv = (1.0 - ms as f32 / TASK_WIDTH_ANIM_DURATION_MS as f32).clamp(0.0, 1.0);
    1.0 - inv * inv * inv
}

#[derive(Debug, Clone, Default)]
pub struct PendingLaunches { entries: HashMap<String, (Instant, u64)>, next_token: u64 }
impl PendingLaunches {
    pub fn mark_launching(&mut self, id: &str, now: Instant) -> u64 { self.next_token = self.next_token.wrapping_add(1); self.entries.insert(id.to_lowercase(), (now, self.next_token)); self.next_token }
    pub fn clear_on_window_open(&mut self, id: &str) -> bool { self.entries.remove(&id.to_lowercase()).is_some() }
    pub fn clear_if_token_matches(&mut self, id: &str, tok: u64) -> bool {
        let k = id.to_lowercase();
        if self.entries.get(&k).is_some_and(|&(_, t)| t == tok) { self.entries.remove(&k); true } else { false }
    }
    pub fn prune_expired(&mut self, now: Instant) -> bool {
        let (n, lim) = (self.entries.len(), Duration::from_millis(LAUNCH_PENDING_TIMEOUT_MS));
        self.entries.retain(|_, (s, _)| now.saturating_duration_since(*s) < lim);
        self.entries.len() != n
    }
    pub fn is_launching(&self, id: &str, now: Instant) -> bool {
        self.entries.get(&id.to_lowercase()).is_some_and(|(s, _)| now.saturating_duration_since(*s) < Duration::from_millis(LAUNCH_PENDING_TIMEOUT_MS))
    }
}

#[cfg(test)]
mod tests {
    use aero_common::tasks_config::{load_tasks_config_from, save_tasks_config_to};
    use super::*;
    #[test]
    fn tasks_config_roundtrip() {
        let dir = std::env::temp_dir().join(format!("aero-tasks-cfg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (path, cfg) = (dir.join("aero-tasks.ron"), TasksConfig { combine_mode: CombineMode::CombineWhenFull });
        assert_eq!(TasksConfig::default().combine_mode, CombineMode::AlwaysCombine);
        save_tasks_config_to(&cfg, &path).unwrap();
        assert_eq!(load_tasks_config_from(&path), cfg);
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn combine_when_full_shrinks_gradually_before_collapsing_largest_group_first() {
        for (av, col, w) in [(900.0, [false, false, false, false, false], 128.666_f32), (720.0, [false, false, false, true, false], 148.0), (520.0, [false, false, true, true, false], 130.666)] {
            let p = plan_taskbar_layout(CombineMode::CombineWhenFull, &[0, 0, 2, 3, 1], 60.0, 160.0, MIN_EXPANDED_BTN_W, 2.0, av);
            assert!(p.labeled && p.collapsed_groups == col && (p.button_width - w).abs() < 0.2);
        }
    }
    #[test]
    fn always_combine_stays_icon_only_and_never_combine_stays_expanded() {
        let a = plan_taskbar_layout(CombineMode::AlwaysCombine, &[0, 3, 2], 60.0, 160.0, MIN_EXPANDED_BTN_W, 2.0, 1600.0);
        assert!(!a.labeled && a.collapsed_groups == [true, true, true] && a.button_width == 60.0);
        let n = plan_taskbar_layout(CombineMode::NeverCombine, &[0, 4, 4], 60.0, 160.0, MIN_EXPANDED_BTN_W, 2.0, 900.0);
        assert!(n.labeled && n.collapsed_groups == [false, false, false] && n.button_width >= HARD_MIN_LABELED_BTN_W && n.button_width < 110.0);
    }
    #[test]
    fn launch_urgent_and_reorder_curves_are_strictly_bounded() {
        assert!(launch_flash_intensity(0) == 0.0 && launch_flash_intensity(110) >= 0.98 && launch_flash_intensity(LAUNCH_FLASH_DURATION_MS) == 0.0);
        assert!(urgent_flash_is_animating(0) && urgent_flash_intensity(400) > 0.95 && !urgent_flash_is_animating(URGENT_FLASH_DURATION_MS));
        assert_eq!((urgent_flash_intensity(URGENT_FLASH_DURATION_MS), urgent_flash_intensity(URGENT_FLASH_DURATION_MS + 99_999)), (URGENT_STEADY_INTENSITY, URGENT_STEADY_INTENSITY));
        assert!(reorder_snap_remaining(0) == 1.0 && reorder_snap_remaining(75) > 0.0 && reorder_snap_remaining(75) < 0.2 && reorder_snap_remaining(REORDER_SNAP_DURATION_MS) == 0.0);
    }
    #[test]
    fn task_width_anim_progress_is_monotonic_ease_out_and_bounded() {
        let (p0, p_mid, p_done, p_past) = (
            task_width_anim_progress(0),
            task_width_anim_progress(TASK_WIDTH_ANIM_DURATION_MS / 2),
            task_width_anim_progress(TASK_WIDTH_ANIM_DURATION_MS),
            task_width_anim_progress(TASK_WIDTH_ANIM_DURATION_MS + 5_000),
        );
        assert_eq!(p0, 0.0);
        assert!(p_mid > 0.75 && p_mid < 1.0);
        assert_eq!(p_done, 1.0);
        assert_eq!(p_past, 1.0);
    }
    #[test]
    fn dynamic_available_width_scales_across_monitor_widths_without_premature_shrink() {
        let pm = PanelMetrics::for_height(40);
        let (w1, w2, w4) = (available_taskbar_width_px(Some(1920), &pm), available_taskbar_width_px(Some(2560), &pm), available_taskbar_width_px(Some(3840), &pm));
        assert!(w1 > 1400.0 && w1 < 1700.0 && (w2 - w1 - 640.0).abs() < 0.01 && (w4 - w2 - 1280.0).abs() < 0.01);
        let plan = |n: usize, w: f32| plan_taskbar_layout(CombineMode::NeverCombine, &vec![1; n], pm.task_compact_w, pm.task_expanded_w, MIN_EXPANDED_BTN_W, 2.0, w).button_width;
        assert!(plan(9, w1) == pm.task_expanded_w && plan(12, w1) < pm.task_expanded_w && plan(12, w2) == pm.task_expanded_w && plan(12, w4) == pm.task_expanded_w);
    }
    #[test]
    fn pending_launches_sets_and_clears_on_matching_window_open() {
        let (mut p, t0) = (PendingLaunches::default(), Instant::now());
        assert!(!p.is_launching("brave-browser", t0));
        p.mark_launching("Brave-Browser", t0);
        assert!(p.is_launching("brave-browser", t0) && p.is_launching("BRAVE-BROWSER", t0) && !p.clear_on_window_open("firefox") && p.clear_on_window_open("brave-browser") && !p.is_launching("brave-browser", t0));
    }
    #[test]
    fn pending_launches_clears_on_timeout_and_respects_relaunch_token() {
        let (mut p, t0) = (PendingLaunches::default(), Instant::now());
        let tok1 = p.mark_launching("org.gnome.Nautilus", t0);
        assert!(p.is_launching("org.gnome.nautilus", t0 + Duration::from_millis(LAUNCH_PENDING_TIMEOUT_MS - 1)));
        let t1 = t0 + Duration::from_millis(2_000);
        let tok2 = p.mark_launching("org.gnome.Nautilus", t1);
        assert!(tok1 != tok2 && !p.clear_if_token_matches("org.gnome.Nautilus", tok1) && p.clear_if_token_matches("org.gnome.Nautilus", tok2) && !p.is_launching("org.gnome.Nautilus", t1));
        p.mark_launching("steam", t0);
        let at_to = t0 + Duration::from_millis(LAUNCH_PENDING_TIMEOUT_MS);
        assert!(!p.is_launching("steam", at_to) && p.prune_expired(at_to) && !p.prune_expired(at_to));
    }
}
