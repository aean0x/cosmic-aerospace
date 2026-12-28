// SPDX-License-Identifier: GPL-3.0-only
use std::time::{Duration, Instant};
use aero_common::animation::EasedTransition;
use aero_common::radial_glow::hot_track_x_norm;

pub const HOVER_GLOW_MS: u64 = 150;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HoverHit {
    pub slot_idx: usize,
    pub group_idx: usize,
    pub x_norm: f32,
}

/// One rendered task button's horizontal interval, built from the same visual
/// widths, closing ghosts, and reorder offsets the view uses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HoverSlotSpan {
    pub slot_idx: usize,
    pub group_idx: usize,
    pub x0: f32,
    pub x1: f32,
}

/// Map a pointer x-coordinate over the taskbar track to a hoverable slot.
/// Gaps between adjacent slots (group gaps and ghost tiles) belong to the nearer
/// slot, split at the center line, so moving between tasks never drops the glow.
pub fn hover_hit_test(x: f32, slots: &[HoverSlotSpan]) -> Option<HoverHit> {
    if !x.is_finite() { return None; }
    for (i, s) in slots.iter().enumerate() {
        if x < s.x0 { return None; }
        if x < s.x1 {
            let width = (s.x1 - s.x0).max(1.0);
            return Some(HoverHit {
                slot_idx: s.slot_idx,
                group_idx: s.group_idx,
                x_norm: hot_track_x_norm(x - s.x0, width),
            });
        }
        if let Some(next) = slots.get(i + 1) {
            let center = (s.x1 + next.x0) * 0.5;
            if x <= next.x0 {
                if x < center {
                    return Some(HoverHit { slot_idx: s.slot_idx, group_idx: s.group_idx, x_norm: 1.0 });
                }
                return Some(HoverHit { slot_idx: next.slot_idx, group_idx: next.group_idx, x_norm: 0.0 });
            }
        } else {
            return None;
        }
    }
    None
}

/// Anchor rectangle for a group popup: the full group span so the popup centers on
/// the task group's total width, including expanded multi-window groups.
pub fn group_preview_anchor((x0, x1): (f32, f32)) -> (i32, i32) {
    (x0.round() as i32, ((x1 - x0).round() as i32).max(1))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HoverGlow {
    pub slot_idx: usize,
    pub x_norm: f32,
    pub progress: EasedTransition,
}

#[derive(Debug, Default)]
pub struct HoverGlowState {
    active_slot: Option<usize>,
    glows: Vec<HoverGlow>,
}

impl HoverGlowState {
    fn new_glow(slot_idx: usize, x_norm: f32, now: Instant) -> HoverGlow {
        let mut progress = EasedTransition::new(Duration::from_millis(HOVER_GLOW_MS));
        progress.retarget(1.0, now);
        HoverGlow { slot_idx, x_norm, progress }
    }

    /// Track the active slot. Returns true when the active slot changed (hover entered).
    pub fn hover(&mut self, slot_idx: usize, x_norm: f32, now: Instant) -> bool {
        let entered = self.active_slot != Some(slot_idx);
        if entered {
            for g in &mut self.glows {
                if g.slot_idx != slot_idx { g.progress.retarget(0.0, now); }
            }
            self.active_slot = Some(slot_idx);
            if let Some(g) = self.glows.iter_mut().find(|g| g.slot_idx == slot_idx) {
                g.x_norm = x_norm;
                g.progress.retarget(1.0, now);
            } else {
                self.glows.push(Self::new_glow(slot_idx, x_norm, now));
            }
        } else if let Some(g) = self.glows.iter_mut().find(|g| g.slot_idx == slot_idx) {
            g.x_norm = x_norm;
            if g.progress.to < 0.5 { g.progress.retarget(1.0, now); }
        }
        entered
    }

    /// Begin the cool-down animation for every visible glow.
    pub fn clear(&mut self, now: Instant) {
        self.active_slot = None;
        for g in &mut self.glows { g.progress.retarget(0.0, now); }
    }

    pub fn clear_all(&mut self) {
        self.active_slot = None;
        self.glows.clear();
    }

    pub fn tick(&mut self, now: Instant) {
        for g in &mut self.glows {
            let (p, done) = g.progress.eval(now);
            g.progress.current = p;
            if done {
                g.progress.started = None;
                g.progress.current = g.progress.to;
                g.progress.from = g.progress.to;
            }
        }
        self.glows.retain(|g| g.progress.is_animating() || g.progress.current > 0.001);
    }

    pub fn is_animating(&self) -> bool { self.glows.iter().any(|g| g.progress.is_animating()) }

    /// Current `(x_norm, progress)` for a slot, or `None` when its glow is fully gone.
    pub fn sample(&self, slot_idx: usize, now: Instant) -> Option<(f32, f32)> {
        let g = self.glows.iter().find(|g| g.slot_idx == slot_idx)?;
        let (p, _) = g.progress.eval(now);
        (p > 0.001).then_some((g.x_norm, p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(slot_idx: usize, group_idx: usize, x0: f32, x1: f32) -> HoverSlotSpan {
        HoverSlotSpan { slot_idx, group_idx, x0, x1 }
    }

    #[test]
    fn gaps_transfer_at_center_line_and_never_drop_glow() {
        let slots = [slot(0, 0, 0.0, 100.0), slot(1, 1, 102.0, 202.0)];
        assert_eq!(hover_hit_test(-1.0, &slots), None);
        assert_eq!(hover_hit_test(0.0, &slots).unwrap(), HoverHit { slot_idx: 0, group_idx: 0, x_norm: 0.0 });
        assert_eq!(hover_hit_test(50.0, &slots).unwrap().x_norm, 0.5);
        assert_eq!(hover_hit_test(100.0, &slots).unwrap(), HoverHit { slot_idx: 0, group_idx: 0, x_norm: 1.0 });
        assert_eq!(hover_hit_test(100.9, &slots).unwrap(), HoverHit { slot_idx: 0, group_idx: 0, x_norm: 1.0 });
        assert_eq!(hover_hit_test(101.0, &slots).unwrap(), HoverHit { slot_idx: 1, group_idx: 1, x_norm: 0.0 });
        assert_eq!(hover_hit_test(101.1, &slots).unwrap(), HoverHit { slot_idx: 1, group_idx: 1, x_norm: 0.0 });
        assert_eq!(hover_hit_test(102.0, &slots).unwrap(), HoverHit { slot_idx: 1, group_idx: 1, x_norm: 0.0 });
        assert_eq!(hover_hit_test(150.0, &slots).unwrap().slot_idx, 1);
        assert_eq!(hover_hit_test(202.0, &slots), None);
        assert_eq!(hover_hit_test(250.0, &slots), None);
    }

    #[test]
    fn expanded_group_maps_each_tile_and_ghost_gap_to_neighbors() {
        // Two live tiles in group 0, then a closing ghost tile, then tile 3.
        let slots = [
            slot(0, 0, 0.0, 100.0),
            slot(1, 0, 100.0, 200.0),
            slot(2, 0, 260.0, 360.0),
            slot(3, 1, 362.0, 462.0),
        ];
        let left = hover_hit_test(50.0, &slots).unwrap();
        assert_eq!((left.slot_idx, left.group_idx, left.x_norm), (0, 0, 0.5));
        let second = hover_hit_test(150.0, &slots).unwrap();
        assert_eq!((second.slot_idx, second.group_idx, second.x_norm), (1, 0, 0.5));
        // Adjacent tiles transfer exactly at their shared edge.
        assert_eq!(hover_hit_test(100.0, &slots).unwrap(), HoverHit { slot_idx: 1, group_idx: 0, x_norm: 0.0 });
        // The 60px closing-ghost gap transfers on its center line, never dropping.
        assert_eq!(hover_hit_test(200.0, &slots).unwrap(), HoverHit { slot_idx: 1, group_idx: 0, x_norm: 1.0 });
        assert_eq!(hover_hit_test(229.9, &slots).unwrap(), HoverHit { slot_idx: 1, group_idx: 0, x_norm: 1.0 });
        assert_eq!(hover_hit_test(230.0, &slots).unwrap(), HoverHit { slot_idx: 2, group_idx: 0, x_norm: 0.0 });
        assert_eq!(hover_hit_test(260.0, &slots).unwrap(), HoverHit { slot_idx: 2, group_idx: 0, x_norm: 0.0 });
        // Group gap center line transfers to the next group.
        assert_eq!(hover_hit_test(360.9, &slots).unwrap(), HoverHit { slot_idx: 2, group_idx: 0, x_norm: 1.0 });
        assert_eq!(hover_hit_test(361.0, &slots).unwrap(), HoverHit { slot_idx: 3, group_idx: 1, x_norm: 0.0 });
        assert_eq!(hover_hit_test(362.0, &slots).unwrap(), HoverHit { slot_idx: 3, group_idx: 1, x_norm: 0.0 });
    }

    #[test]
    fn preview_anchor_centers_on_group_total_width() {
        for span in [(0.0, 200.0), (102.0, 202.0), (50.0, 210.0)] {
            let (ax, bw) = group_preview_anchor(span);
            let center = ax as f32 + bw as f32 * 0.5;
            let expected = (span.0 + span.1) * 0.5;
            assert!((center - expected).abs() <= 0.75, "center {center} != {expected}");
            assert!(bw >= 1);
        }
    }

    #[test]
    fn glow_warms_from_origin_then_cools_back_over_150ms() {
        let t0 = Instant::now();
        let mut state = HoverGlowState::default();
        assert!(state.hover(0, 0.0, t0));
        assert!(state.is_animating());
        assert!((state.sample(0, t0).map_or(0.0, |v| v.1)).abs() < 0.01);
        let mid = t0 + Duration::from_millis(75);
        let p_mid = state.sample(0, mid).unwrap().1;
        assert!(p_mid > 0.4 && p_mid < 1.0);
        state.tick(mid);
        let end = t0 + Duration::from_millis(HOVER_GLOW_MS);
        state.tick(end);
        assert_eq!(state.sample(0, end), Some((0.0, 1.0)));
        assert!(!state.is_animating());

        // Movement within the active slot tracks x without restarting the glow.
        assert!(!state.hover(0, 0.5, end));
        assert_eq!(state.sample(0, end), Some((0.5, 1.0)));

        // Leaving cools the glow back toward its current x over 150ms.
        state.clear(end);
        assert!(state.is_animating());
        let cool_mid = state.sample(0, end + Duration::from_millis(75)).unwrap().1;
        assert!(cool_mid > 0.05 && cool_mid < 1.0);
        state.tick(end + Duration::from_millis(HOVER_GLOW_MS));
        assert_eq!(state.sample(0, end + Duration::from_millis(HOVER_GLOW_MS)), None);
        assert!(!state.is_animating());
    }

    #[test]
    fn slot_transfer_warms_new_and_cools_old_simultaneously() {
        let t0 = Instant::now();
        let mut state = HoverGlowState::default();
        state.hover(0, 1.0, t0);
        state.tick(t0 + Duration::from_millis(HOVER_GLOW_MS));
        let t1 = t0 + Duration::from_millis(HOVER_GLOW_MS);
        assert!(state.hover(1, 0.0, t1));
        let mid = t1 + Duration::from_millis(75);
        let old = state.sample(0, mid).unwrap().1;
        let new = state.sample(1, mid).unwrap().1;
        assert!(old > 0.0 && old < 1.0, "old glow should be cooling: {old}");
        assert!(new > 0.0 && new < 1.0, "new glow should be warming: {new}");
        state.tick(t1 + Duration::from_millis(HOVER_GLOW_MS));
        assert_eq!(state.sample(0, t1 + Duration::from_millis(HOVER_GLOW_MS)), None);
        assert_eq!(state.sample(1, t1 + Duration::from_millis(HOVER_GLOW_MS)), Some((0.0, 1.0)));
    }
}
