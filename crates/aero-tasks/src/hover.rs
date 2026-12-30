// SPDX-License-Identifier: GPL-3.0-only
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};
use aero_common::animation::EasedTransition;
use aero_common::radial_glow::hot_track_x_norm;
use cosmic::iced::window;

pub const HOVER_GLOW_MS: u64 = 150;
/// Upper bound on taskbar hover redraws. The panel-hosted applet's frame
/// callbacks are not reliably vblank-throttled on every compositor backend, so
/// the glow animation must cap its own cadence instead of spinning on frames.
pub const HOVER_FRAME_MS: u64 = 16;
/// Fade-only ticks run at 30 Hz. Pointer tracking and motion coalescing stay on
/// `HOVER_FRAME_MS`; once the pointer is stationary the opacity fade needs fewer
/// redraws and drops taskbar CPU during warm-up/cool-down.
pub const HOVER_ANIM_FRAME_MS: u64 = 32;

pub fn hover_frame_ms(pointer_fast: bool) -> u64 {
    if pointer_fast { HOVER_FRAME_MS } else { HOVER_ANIM_FRAME_MS }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HoverInputSample {
    pub x: Option<f32>,
    pub left: bool,
}

/// Coalesces raw pointer motion into the 60 Hz hover frame tick.
/// The first move of a burst requests an immediate redraw; later moves only
/// mark the track dirty and are consumed by the next timer tick.
#[derive(Debug, Default)]
pub struct HoverPointerTrack {
    main_window: Option<window::Id>,
    zone: Option<(f32, f32)>,
    in_zone: bool,
    x: Option<f32>,
    left: bool,
    dirty: bool,
    watching: bool,
    fast: bool,
}

impl HoverPointerTrack {
    pub fn set_zone(&mut self, zone: Option<(f32, f32)>) { self.zone = zone; }

    fn queue(&mut self, x: Option<f32>, left: bool) -> bool {
        self.x = x;
        self.left = left;
        self.dirty = true;
        let wake = !self.watching || !self.fast;
        self.fast = true;
        if wake {
            self.watching = true;
            true
        } else {
            false
        }
    }

    pub fn record_motion(&mut self, id: window::Id, x: f32) -> bool {
        if self.main_window != Some(id) || !x.is_finite() { return false; }
        let in_zone = self.zone.is_some_and(|(x0, x1)| x >= x0 && x <= x1);
        if !in_zone {
            if !self.in_zone { return false; }
            self.in_zone = false;
            return self.queue(None, true);
        }
        self.in_zone = true;
        self.queue(Some(x), false)
    }

    pub fn record_leave(&mut self, id: window::Id) -> bool {
        if self.main_window != Some(id) { return false; }
        let was_active = self.in_zone || self.has_pending();
        self.in_zone = false;
        if !was_active { return false; }
        self.queue(None, true)
    }

    pub fn take_pending(&mut self) -> Option<HoverInputSample> {
        if !self.dirty { return None; }
        self.dirty = false;
        let sample = HoverInputSample { x: self.x, left: std::mem::take(&mut self.left) };
        Some(sample)
    }

    pub fn has_pending(&self) -> bool { self.left || self.dirty }
    pub fn stop_watching(&mut self) { self.watching = false; self.fast = false; }
    pub fn mark_quiet(&mut self) { self.fast = false; }
    pub fn reset_pointer(&mut self) {
        self.in_zone = false;
        self.x = None;
        self.left = false;
        self.dirty = false;
        self.watching = false;
        self.fast = false;
    }
}

static HOVER_POINTER: LazyLock<Mutex<HoverPointerTrack>> = LazyLock::new(Default::default);

pub fn set_main_window(id: Option<window::Id>) {
    if let Some(id) = id && let Ok(mut track) = HOVER_POINTER.lock() { track.main_window = Some(id); }
}
pub fn set_zone(zone: Option<(f32, f32)>) {
    if let Ok(mut track) = HOVER_POINTER.lock() { track.set_zone(zone); }
}
pub fn is_main_window(id: window::Id) -> bool {
    HOVER_POINTER.lock().map_or(false, |t| t.main_window == Some(id))
}
pub fn record_motion(id: window::Id, x: f32) -> bool {
    HOVER_POINTER.lock().map_or(false, |mut t| t.record_motion(id, x))
}
pub fn record_leave(id: window::Id) -> bool {
    HOVER_POINTER.lock().map_or(false, |mut t| t.record_leave(id))
}
pub fn take_pending() -> Option<HoverInputSample> {
    HOVER_POINTER.lock().ok()?.take_pending()
}
pub fn has_pending() -> bool {
    HOVER_POINTER.lock().map_or(false, |t| t.has_pending())
}
pub fn stop_watching() {
    if let Ok(mut track) = HOVER_POINTER.lock() { track.stop_watching(); }
}
pub fn mark_quiet() {
    if let Ok(mut track) = HOVER_POINTER.lock() { track.mark_quiet(); }
}
pub fn reset_pointer() {
    if let Ok(mut track) = HOVER_POINTER.lock() { track.reset_pointer(); }
}

/// Coalesces raw pointer motion during taskbar drag-to-reorder so high-polling-rate mice
/// update drag position at the 60 Hz animation cadence instead of firing per raw event.
#[derive(Debug, Default)]
pub struct DragPointerTrack {
    latest: Option<(window::Id, f32)>,
    armed: bool,
}

impl DragPointerTrack {
    pub fn record(&mut self, id: window::Id, x: f32) -> bool {
        if !x.is_finite() { return false; }
        self.latest = Some((id, x));
        if !self.armed {
            self.armed = true;
            true
        } else {
            false
        }
    }
    pub fn take(&mut self) -> Option<(window::Id, f32)> { self.latest.take() }
    pub fn disarm(&mut self) { self.armed = false; }
    pub fn reset(&mut self) { self.latest = None; self.armed = false; }
}

static DRAG_POINTER: LazyLock<Mutex<DragPointerTrack>> = LazyLock::new(Default::default);

pub fn record_drag_motion(id: window::Id, x: f32) -> bool {
    DRAG_POINTER.lock().map_or(false, |mut t| t.record(id, x))
}
pub fn take_drag_motion() -> Option<(window::Id, f32)> {
    DRAG_POINTER.lock().ok()?.take()
}
pub fn disarm_drag_motion() {
    if let Ok(mut t) = DRAG_POINTER.lock() { t.disarm(); }
}
pub fn reset_drag_motion() {
    if let Ok(mut t) = DRAG_POINTER.lock() { t.reset(); }
}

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
    fn pointer_track_coalesces_motion_and_leaves() {
        let id = window::Id::unique();
        let other = window::Id::unique();
        let mut track = HoverPointerTrack::default();
        track.main_window = Some(id);
        track.set_zone(Some((0.0, 100.0)));
        assert!(!track.record_motion(other, 10.0));
        assert!(track.record_motion(id, 10.0));
        assert!(!track.record_motion(id, 11.0));
        assert!(track.has_pending());
        assert_eq!(track.take_pending(), Some(HoverInputSample { x: Some(11.0), left: false }));
        assert!(!track.has_pending());
        // Consuming input must not disarm the watch; the next tick stays bounded.
        assert!(track.watching);
        assert_eq!(track.take_pending(), None);
        assert!(!track.record_motion(id, 12.0));
        // A fade-only quiet tick slows the timer, then a new motion wakes it immediately.
        track.mark_quiet();
        assert!(track.watching);
        assert!(track.record_motion(id, 13.0));
        assert_eq!(track.take_pending(), Some(HoverInputSample { x: Some(13.0), left: false }));
        track.stop_watching();
        // Crossing out of the task strip queues one leave and ignores the rest.
        assert!(track.record_motion(id, 200.0));
        assert_eq!(track.take_pending(), Some(HoverInputSample { x: None, left: true }));
        assert!(!track.record_motion(id, 201.0));
        assert!(!track.has_pending());
        track.stop_watching();
        assert!(track.record_motion(id, 20.0));
        assert_eq!(track.take_pending(), Some(HoverInputSample { x: Some(20.0), left: false }));
        track.stop_watching();
        assert!(track.record_leave(id));
        assert_eq!(track.take_pending(), Some(HoverInputSample { x: None, left: true }));
        assert!(!track.has_pending());
        track.stop_watching();
        assert!(!track.record_leave(id));
    }

    #[test]
    fn hover_frame_interval_keeps_pointer_fast_and_fade_slow() {
        assert_eq!(hover_frame_ms(true), HOVER_FRAME_MS);
        assert_eq!(hover_frame_ms(false), HOVER_ANIM_FRAME_MS);
        assert!(HOVER_ANIM_FRAME_MS > HOVER_FRAME_MS);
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

    #[test]
    fn drag_pointer_track_coalesces_until_consumed_or_disarmed() {
        let id = window::Id::unique();
        let mut drag = DragPointerTrack::default();
        assert!(drag.record(id, 10.0));
        assert!(!drag.record(id, 15.0));
        assert!(!drag.record(id, 22.0));
        assert_eq!(drag.take(), Some((id, 22.0)));
        assert_eq!(drag.take(), None);
        // Still armed while dragging: subsequent moves coalesce for the 60 Hz tick.
        assert!(!drag.record(id, 30.0));
        assert_eq!(drag.take(), Some((id, 30.0)));
        drag.disarm();
        assert!(drag.record(id, 35.0));
        drag.reset();
        assert_eq!(drag.take(), None);
    }
}
