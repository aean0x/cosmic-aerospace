// SPDX-License-Identifier: GPL-3.0-only

use std::collections::HashMap;
use std::time::Instant;

use crate::config::{REORDER_SNAP_DURATION_MS, reorder_snap_remaining};

/// Hysteresis margin (logical px) past a neighbour's horizontal centerpoint before
/// triggering a swap, preventing flip-flop oscillation from pointer jitter.
pub const SWAP_HYSTERESIS_PX: f32 = 4.0;

/// Minimum residual pixel offset worth running an ease-out snap animation.
pub const MIN_ANIM_OFFSET_PX: f32 = 0.5;

/// Active ease-out horizontal snap animation for a taskbar button group.
///
/// `offset_px` stores `visual_x_at_start - target_slot_x` so the group's visual x at
/// `now` is `target_slot_x + current_offset(now)`, decaying smoothly to `target_slot_x`
/// over `REORDER_SNAP_DURATION_MS`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReorderSnapAnim {
    pub offset_px: f32,
    pub started: Instant,
}

impl ReorderSnapAnim {
    pub fn new(offset_px: f32, started: Instant) -> Self {
        Self { offset_px, started }
    }

    pub fn elapsed_ms(&self, now: Instant) -> u64 {
        now.saturating_duration_since(self.started).as_millis() as u64
    }

    pub fn is_active(&self, now: Instant) -> bool {
        self.elapsed_ms(now) < REORDER_SNAP_DURATION_MS
    }

    pub fn current_offset(&self, now: Instant) -> f32 {
        self.offset_px * reorder_snap_remaining(self.elapsed_ms(now))
    }
}

/// Computes horizontal `(x0, x1)` logical slot spans from group widths and inter-group gap.
pub fn compute_group_spans(widths: &[f32], gap: f32) -> Vec<(f32, f32)> {
    let mut spans = Vec::with_capacity(widths.len());
    let mut x = 0.0_f32;
    for &w in widths {
        spans.push((x, x + w));
        x += w + gap;
    }
    spans
}

/// Returns the right edge of the last group span (`0.0` when empty).
pub fn spans_total_width(spans: &[(f32, f32)]) -> f32 {
    spans.last().map(|&(_, x1)| x1).unwrap_or(0.0)
}

/// 1:1 horizontal drag position (`pointer_x - grab_offset_x`), clamped strictly to
/// the taskbar button strip bounds `[0.0, (taskbar_right - dragged_w).max(0.0)]`.
pub fn clamped_drag_left(
    pointer_x: f32,
    grab_offset_x: f32,
    dragged_w: f32,
    taskbar_right: f32,
) -> f32 {
    let max_left = (taskbar_right - dragged_w).max(0.0);
    (pointer_x - grab_offset_x).clamp(0.0, max_left)
}

/// Caps hysteresis to a quarter of the neighbour's width so narrow buttons remain swappable.
fn effective_hysteresis(neighbour_w: f32, hysteresis_px: f32) -> f32 {
    hysteresis_px.max(0.0).min((neighbour_w * 0.25).max(0.0))
}

/// Evaluates whether the dragged group should swap with an immediate neighbour.
///
/// Direction is taken relative to the dragged group's current logical slot:
/// - Moving right (`drag_left > slot_x`): the dragged button's RIGHT edge crossing the
///   right neighbour's centerpoint + hysteresis triggers a swap right.
/// - Moving left (`drag_left < slot_x`): the dragged button's LEFT edge crossing the
///   left neighbour's centerpoint - hysteresis triggers a swap left.
///
/// The resulting forward/reverse deadband is `gap + 2 * hysteresis`, independent of
/// both the dragged button's width and the neighbour's width.
pub fn next_swap_target(
    spans: &[(f32, f32)],
    drag_idx: usize,
    drag_left: f32,
    hysteresis_px: f32,
) -> Option<usize> {
    let &(slot_x, slot_x1) = spans.get(drag_idx)?;
    let drag_w = slot_x1 - slot_x;
    let drag_right = drag_left + drag_w;

    if drag_left > slot_x && drag_idx + 1 < spans.len() {
        let (nx0, nx1) = spans[drag_idx + 1];
        let mid = 0.5 * (nx0 + nx1);
        let h = effective_hysteresis(nx1 - nx0, hysteresis_px);
        if drag_right > mid + h {
            return Some(drag_idx + 1);
        }
    } else if drag_left < slot_x && drag_idx > 0 {
        let (nx0, nx1) = spans[drag_idx - 1];
        let mid = 0.5 * (nx0 + nx1);
        let h = effective_hysteresis(nx1 - nx0, hysteresis_px);
        if drag_left < mid - h {
            return Some(drag_idx - 1);
        }
    }

    None
}

/// Resolves zero, one, or multiple adjacent swaps for a fast pointer move without
/// oscillation, returning the dragged group's new logical index.
pub fn resolve_drag_swaps(
    widths: &[f32],
    gap: f32,
    drag_idx: usize,
    drag_left: f32,
    hysteresis_px: f32,
) -> usize {
    if drag_idx >= widths.len() || widths.len() < 2 {
        return drag_idx;
    }
    let mut cur_widths = widths.to_vec();
    let mut cur_idx = drag_idx;
    for _ in 0..widths.len() {
        let spans = compute_group_spans(&cur_widths, gap);
        let Some(next_idx) = next_swap_target(&spans, cur_idx, drag_left, hysteresis_px) else {
            break;
        };
        cur_widths.swap(cur_idx, next_idx);
        cur_idx = next_idx;
    }
    cur_idx
}

/// Computes the new animation offset needed to retarget a button smoothly from its
/// current visual position (`old_slot_x + old_current_offset_px`) to `new_slot_x`
/// with zero visual jump.
pub fn retarget_offset_px(old_slot_x: f32, old_current_offset_px: f32, new_slot_x: f32) -> f32 {
    (old_slot_x + old_current_offset_px) - new_slot_x
}

/// Retargets snap animations for every non-dragged group whose logical slot changed,
/// preserving exact current visual position across chained/reversed quick swaps.
/// Groups whose logical slot did not change keep any in-flight animation untouched.
pub fn retarget_displaced_anims(
    anims: &mut HashMap<String, ReorderSnapAnim>,
    keys_before: &[String],
    spans_before: &[(f32, f32)],
    keys_after: &[String],
    spans_after: &[(f32, f32)],
    dragged_key: &str,
    now: Instant,
) {
    for (key, &(new_x0, _)) in keys_after.iter().zip(spans_after.iter()) {
        if key == dragged_key {
            continue;
        }
        let Some(old_x0) = keys_before
            .iter()
            .zip(spans_before.iter())
            .find_map(|(k, &(x0, _))| (k == key).then_some(x0))
        else {
            continue;
        };
        if (new_x0 - old_x0).abs() < 0.01 {
            continue;
        }
        let old_cur_offset = anims.get(key).map(|a| a.current_offset(now)).unwrap_or(0.0);
        let new_offset = retarget_offset_px(old_x0, old_cur_offset, new_x0);
        if new_offset.abs() >= MIN_ANIM_OFFSET_PX {
            anims.insert(key.clone(), ReorderSnapAnim::new(new_offset, now));
        } else {
            anims.remove(key);
        }
    }
}

/// Starts a smooth ease-out settle animation on release from the dragged button's free
/// visual position into its final logical slot. Returns `true` when an animation started.
pub fn start_release_snap(
    anims: &mut HashMap<String, ReorderSnapAnim>,
    dragged_key: &str,
    drag_visual_x: f32,
    final_slot_x: f32,
    now: Instant,
) -> bool {
    let offset = drag_visual_x - final_slot_x;
    if offset.abs() >= MIN_ANIM_OFFSET_PX {
        anims.insert(dragged_key.to_string(), ReorderSnapAnim::new(offset, now));
        true
    } else {
        anims.remove(dragged_key);
        false
    }
}

/// Reconciles groups with the persisted pins order while preserving the exact
/// active-session slots of any unpinned groups (including unpinned groups dragged
/// between pinned groups).
pub fn reconcile_pinned_slots<T, FKey, FPin>(
    groups: &mut [T],
    pins: &[String],
    mut key_of: FKey,
    mut is_pinned: FPin,
) where
    FKey: FnMut(&T) -> &str,
    FPin: FnMut(&T) -> bool,
{
    let mut pinned_slots: Vec<usize> = Vec::new();
    for (idx, g) in groups.iter().enumerate() {
        if is_pinned(g) {
            pinned_slots.push(idx);
        }
    }
    if pinned_slots.len() <= 1 {
        return;
    }

    let mut desired: Vec<(usize, usize)> = pinned_slots
        .iter()
        .enumerate()
        .map(|(orig_pos, &slot_idx)| {
            let key = key_of(&groups[slot_idx]);
            let rank = pins
                .iter()
                .position(|p| p.eq_ignore_ascii_case(key))
                .unwrap_or(usize::MAX);
            (rank, orig_pos)
        })
        .collect();
    desired.sort_by_key(|&(rank, orig_pos)| (rank, orig_pos));

    let mut perm: Vec<usize> = desired.into_iter().map(|(_, orig_pos)| orig_pos).collect();
    let mut visited = vec![false; perm.len()];
    for start in 0..perm.len() {
        if visited[start] || perm[start] == start {
            visited[start] = true;
            continue;
        }
        let mut cur = start;
        visited[cur] = true;
        while perm[cur] != start {
            let next = perm[cur];
            groups.swap(pinned_slots[cur], pinned_slots[next]);
            cur = next;
            visited[cur] = true;
        }
        perm[cur] = cur;
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const GAP: f32 = 2.0;

    fn keys(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn clamped_drag_left_tracks_pointer_1_to_1_within_taskbar_bounds() {
        // 3 compact 60px buttons with 2px gaps -> total width 184px; max_left = 124px.
        let total_w = 184.0;
        let btn_w = 60.0;
        let grab_offset = 22.0;

        // Exact 1:1 tracking inside bounds.
        assert_eq!(clamped_drag_left(72.0, grab_offset, btn_w, total_w), 50.0);
        assert_eq!(clamped_drag_left(73.25, grab_offset, btn_w, total_w), 51.25);

        // Clamps strictly to left and right taskbar bounds.
        assert_eq!(clamped_drag_left(10.0, grab_offset, btn_w, total_w), 0.0);
        assert_eq!(clamped_drag_left(300.0, grab_offset, btn_w, total_w), 124.0);

        // Single button cannot leave slot 0.
        assert_eq!(clamped_drag_left(90.0, 15.0, 60.0, 60.0), 0.0);
    }

    #[test]
    fn leading_edge_past_neighbour_centerpoint_triggers_swap_both_directions() {
        // Equal widths: [60, 60, 60], gap 2 -> spans [(0, 60), (62, 122), (124, 184)].
        let widths = [60.0, 60.0, 60.0];
        let spans = compute_group_spans(&widths, GAP);

        // Dragging slot 0 right: neighbour 1 centerpoint = 92, threshold = 92 + 4 = 96.
        // Right edge at 96.0 (drag_left = 36.0) does not cross strict `>`; 36.1 crosses.
        assert_eq!(next_swap_target(&spans, 0, 35.0, SWAP_HYSTERESIS_PX), None);
        assert_eq!(next_swap_target(&spans, 0, 36.0, SWAP_HYSTERESIS_PX), None);
        assert_eq!(
            next_swap_target(&spans, 0, 36.1, SWAP_HYSTERESIS_PX),
            Some(1)
        );

        // Dragging slot 2 left: neighbour 1 centerpoint = 92, threshold = 92 - 4 = 88.
        // Left edge at 88.0 does not cross strict `<`; 87.9 crosses.
        assert_eq!(next_swap_target(&spans, 2, 89.0, SWAP_HYSTERESIS_PX), None);
        assert_eq!(next_swap_target(&spans, 2, 88.0, SWAP_HYSTERESIS_PX), None);
        assert_eq!(
            next_swap_target(&spans, 2, 87.9, SWAP_HYSTERESIS_PX),
            Some(1)
        );
    }

    #[test]
    fn unequal_widths_use_leading_edge_and_preserve_deadband() {
        // Narrow (60) followed by Wide (160): spans [(0, 60), (62, 222)], mid_B = 142.
        let narrow_wide = [60.0, 160.0];
        let spans = compute_group_spans(&narrow_wide, GAP);
        // Right edge crosses 142 + 4 = 146 when drag_left > 86.
        assert_eq!(next_swap_target(&spans, 0, 85.9, SWAP_HYSTERESIS_PX), None);
        assert_eq!(
            next_swap_target(&spans, 0, 86.1, SWAP_HYSTERESIS_PX),
            Some(1)
        );

        // After swap -> [160, 60]: spans [(0, 160), (162, 222)], mid_B = 80.
        // At drag_left = 86.1 (right after swap), left edge is well above 80 - 4 = 76!
        let swapped = [160.0, 60.0];
        let swapped_spans = compute_group_spans(&swapped, GAP);
        assert_eq!(
            next_swap_target(&swapped_spans, 1, 86.1, SWAP_HYSTERESIS_PX),
            None
        );
        assert_eq!(
            next_swap_target(&swapped_spans, 1, 76.1, SWAP_HYSTERESIS_PX),
            None
        );
        assert_eq!(
            next_swap_target(&swapped_spans, 1, 75.9, SWAP_HYSTERESIS_PX),
            Some(0)
        );

        // Wide (160) dragging right past Narrow (60): spans [(0, 160), (162, 222)], mid_B = 192.
        // Right edge (drag_left + 160) crosses 192 + 4 = 196 when drag_left > 36.
        assert_eq!(
            next_swap_target(&swapped_spans, 0, 35.9, SWAP_HYSTERESIS_PX),
            None
        );
        assert_eq!(
            next_swap_target(&swapped_spans, 0, 36.1, SWAP_HYSTERESIS_PX),
            Some(1)
        );

        // After swap -> [60, 160]: mid_B = 30, left threshold = 26 -> deadband is still 10px!
        assert_eq!(next_swap_target(&spans, 1, 36.1, SWAP_HYSTERESIS_PX), None);
        assert_eq!(next_swap_target(&spans, 1, 26.1, SWAP_HYSTERESIS_PX), None);
        assert_eq!(
            next_swap_target(&spans, 1, 25.9, SWAP_HYSTERESIS_PX),
            Some(0)
        );
    }

    #[test]
    fn hysteresis_prevents_flip_flop_on_threshold_jitter() {
        let mut widths = vec![60.0, 60.0, 60.0];
        let mut drag_idx = 0;

        // Cross right threshold for slot 1 (drag_left > 36.0).
        let target = resolve_drag_swaps(&widths, GAP, drag_idx, 36.5, SWAP_HYSTERESIS_PX);
        assert_eq!(target, 1);
        widths.swap(drag_idx, target);
        drag_idx = target;

        // Jitter back and forth around the threshold within the 10px deadband (26.0..=36.0).
        for jitter_x in [36.0, 34.5, 32.0, 30.0, 28.0, 26.1, 35.9] {
            let next = resolve_drag_swaps(&widths, GAP, drag_idx, jitter_x, SWAP_HYSTERESIS_PX);
            assert_eq!(
                next, 1,
                "jitter at x={jitter_x} must not flip back to slot 0"
            );
        }

        // Only moving decisively past left threshold (< 26.0) swaps back to slot 0.
        let back = resolve_drag_swaps(&widths, GAP, drag_idx, 25.5, SWAP_HYSTERESIS_PX);
        assert_eq!(back, 0);
        widths.swap(drag_idx, back);
        drag_idx = back;

        // Jitter right inside the deadband must not flip back to slot 1.
        for jitter_x in [26.0, 29.0, 33.0, 35.9] {
            let next = resolve_drag_swaps(&widths, GAP, drag_idx, jitter_x, SWAP_HYSTERESIS_PX);
            assert_eq!(
                next, 0,
                "jitter at x={jitter_x} must not flip back to slot 1"
            );
        }
    }

    #[test]
    fn fast_drag_resolves_multiple_swaps_in_one_step() {
        // 4 equal buttons: [(0,60), (62,122), (124,184), (186,246)].
        let widths = [60.0, 60.0, 60.0, 60.0];
        // Jump drag_left all the way to 186.0 (rightmost slot) in a single motion event.
        assert_eq!(
            resolve_drag_swaps(&widths, GAP, 0, 186.0, SWAP_HYSTERESIS_PX),
            3
        );
        // Jump from rightmost slot 3 all the way to 0.0 in a single motion event.
        assert_eq!(
            resolve_drag_swaps(&widths, GAP, 3, 0.0, SWAP_HYSTERESIS_PX),
            0
        );
    }

    #[test]
    fn retargeting_mid_flight_preserves_exact_visual_position_across_quick_swaps() {
        let t0 = Instant::now();
        let mut anims: HashMap<String, ReorderSnapAnim> = HashMap::new();
        let widths_abc = [60.0, 60.0, 60.0];

        // Swap 1 at t0: [a, b, c] -> [b, a, c] (dragging "a" right past "b").
        let k0 = keys(&["a", "b", "c"]);
        let s0 = compute_group_spans(&widths_abc, GAP);
        let k1 = keys(&["b", "a", "c"]);
        let s1 = compute_group_spans(&widths_abc, GAP);
        retarget_displaced_anims(&mut anims, &k0, &s0, &k1, &s1, "a", t0);

        // "b" moved from 62 -> 0, so at t0 visual_x must still be 62.0; "c" untouched.
        assert!(!anims.contains_key("a"));
        assert!(!anims.contains_key("c"));
        let b_anim = anims.get("b").expect("b must animate");
        assert!((s1[0].0 + b_anim.current_offset(t0) - 62.0).abs() < 1e-4);

        // Mid-flight at t1 = t0 + 50ms: record b's exact visual_x before reversing.
        let t1 = t0 + Duration::from_millis(50);
        let b_visual_before = s1[0].0 + anims["b"].current_offset(t1);
        assert!(b_visual_before > 0.0 && b_visual_before < 62.0);

        // Swap 2 at t1 (quick reversal): [b, a, c] -> [a, b, c].
        retarget_displaced_anims(&mut anims, &k1, &s1, &k0, &s0, "a", t1);

        // Immediately at t1, b's visual_x must match b_visual_before with ZERO jump!
        let b_visual_after = s0[1].0 + anims["b"].current_offset(t1);
        assert!(
            (b_visual_after - b_visual_before).abs() < 1e-4,
            "retarget jumped: before={b_visual_before}, after={b_visual_after}"
        );

        // Halfway through the new curve b moves strictly closer to its new slot (62.0).
        let t2 = t1 + Duration::from_millis(REORDER_SNAP_DURATION_MS / 2);
        let b_visual_mid = s0[1].0 + anims["b"].current_offset(t2);
        assert!(b_visual_mid > b_visual_before && b_visual_mid < 62.0);

        // At completion, b settles cleanly at 62.0 and animation ends.
        let t_done = t1 + Duration::from_millis(REORDER_SNAP_DURATION_MS);
        assert!(!anims["b"].is_active(t_done));
        assert_eq!(anims["b"].current_offset(t_done), 0.0);
    }

    #[test]
    fn quick_forward_chain_leaves_unrelated_in_flight_neighbours_undisturbed() {
        let t0 = Instant::now();
        let mut anims: HashMap<String, ReorderSnapAnim> = HashMap::new();
        let widths = [60.0, 60.0, 60.0];

        // Swap 1 at t0: [a, b, c] -> [b, a, c]
        let k0 = keys(&["a", "b", "c"]);
        let s0 = compute_group_spans(&widths, GAP);
        let k1 = keys(&["b", "a", "c"]);
        let s1 = compute_group_spans(&widths, GAP);
        retarget_displaced_anims(&mut anims, &k0, &s0, &k1, &s1, "a", t0);
        let b_started = anims["b"].started;

        // Swap 2 at t1 = t0 + 35ms: [b, a, c] -> [b, c, a]
        let t1 = t0 + Duration::from_millis(35);
        let k2 = keys(&["b", "c", "a"]);
        let s2 = compute_group_spans(&widths, GAP);
        retarget_displaced_anims(&mut anims, &k1, &s1, &k2, &s2, "a", t1);

        // "b" did not move in swap 2 -> its animation was NOT restarted.
        assert_eq!(anims["b"].started, b_started);
        // "c" moved from 124 -> 62 -> starts smoothly at visual_x = 124.0.
        assert!((s2[1].0 + anims["c"].current_offset(t1) - 124.0).abs() < 1e-4);
    }

    #[test]
    fn release_snap_eases_from_free_pointer_x_to_final_slot() {
        let t0 = Instant::now();
        let mut anims: HashMap<String, ReorderSnapAnim> = HashMap::new();

        // Released at visual x = 94.0 with final slot at 62.0 -> animates +32.0 -> 0.0.
        assert!(start_release_snap(&mut anims, "a", 94.0, 62.0, t0));
        assert!((62.0 + anims["a"].current_offset(t0) - 94.0).abs() < 1e-4);
        let t_done = t0 + Duration::from_millis(REORDER_SNAP_DURATION_MS);
        assert_eq!(anims["a"].current_offset(t_done), 0.0);

        // Released within sub-pixel threshold -> no animation scheduled.
        assert!(!start_release_snap(&mut anims, "a", 62.2, 62.0, t0));
        assert!(!anims.contains_key("a"));
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    struct MockGroup {
        app_id: String,
        pinned: bool,
        windows: usize,
    }

    fn mg(app_id: &str, pinned: bool, windows: usize) -> MockGroup {
        MockGroup {
            app_id: app_id.to_string(),
            pinned,
            windows,
        }
    }

    fn ids(groups: &[MockGroup]) -> Vec<&str> {
        groups.iter().map(|g| g.app_id.as_str()).collect()
    }

    fn persisted_pins(groups: &[MockGroup]) -> Vec<String> {
        groups
            .iter()
            .filter(|g| g.pinned)
            .map(|g| g.app_id.clone())
            .collect()
    }

    #[test]
    fn dragging_unpinned_between_pinned_holds_slot_across_sync() {
        let mut groups = vec![mg("pin-a", true, 1), mg("pin-b", true, 0), mg("unpin-x", false, 1)];
        let pins = persisted_pins(&groups);
        assert_eq!(pins, vec!["pin-a", "pin-b"]);

        let moved = groups.remove(2);
        groups.insert(1, moved);
        assert_eq!(ids(&groups), vec!["pin-a", "unpin-x", "pin-b"]);

        let pins_after = persisted_pins(&groups);
        assert_eq!(pins_after, vec!["pin-a", "pin-b"]);

        reconcile_pinned_slots(&mut groups, &pins_after, |g| g.app_id.as_str(), |g| g.pinned);
        assert_eq!(ids(&groups), vec!["pin-a", "unpin-x", "pin-b"]);
    }

    #[test]
    fn dragging_pinned_around_inserted_unpinned_updates_pins_cleanly() {
        let mut groups = vec![
            mg("pin-a", true, 1),
            mg("unpin-x", false, 1),
            mg("pin-b", true, 1),
            mg("pin-c", true, 0),
        ];

        let moved = groups.remove(3);
        groups.insert(0, moved);
        let pins_after = persisted_pins(&groups);
        assert_eq!(pins_after, vec!["pin-c", "pin-a", "pin-b"]);

        reconcile_pinned_slots(&mut groups, &pins_after, |g| g.app_id.as_str(), |g| g.pinned);
        assert_eq!(ids(&groups), vec!["pin-c", "pin-a", "unpin-x", "pin-b"]);

        let external_pins = vec!["pin-b".into(), "pin-c".into(), "pin-a".into()];
        reconcile_pinned_slots(&mut groups, &external_pins, |g| g.app_id.as_str(), |g| g.pinned);
        assert_eq!(ids(&groups), vec!["pin-b", "pin-c", "unpin-x", "pin-a"]);
    }

    #[test]
    fn closing_interleaved_unpinned_forgets_position_without_altering_pins() {
        let mut groups = vec![
            mg("pin-a", true, 1),
            mg("unpin-x", false, 1),
            mg("pin-b", true, 1),
        ];
        let pins_before = persisted_pins(&groups);

        groups[1].windows = 0;
        groups.retain(|g| g.pinned || g.windows > 0);
        assert_eq!(ids(&groups), vec!["pin-a", "pin-b"]);
        assert_eq!(persisted_pins(&groups), pins_before);

        groups.push(mg("unpin-x", false, 1));
        assert_eq!(ids(&groups), vec!["pin-a", "pin-b", "unpin-x"]);
    }
}
