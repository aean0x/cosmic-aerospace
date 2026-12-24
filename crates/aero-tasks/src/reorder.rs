// SPDX-License-Identifier: GPL-3.0-only
use std::collections::HashMap;
use std::hash::Hash;
use std::time::Instant;
use crate::config::{
    REORDER_SNAP_DURATION_MS, TASK_WIDTH_ANIM_DURATION_MS,
    reorder_snap_remaining, task_width_anim_progress,
};

pub const SWAP_HYSTERESIS_PX: f32 = 4.0;
pub const MIN_ANIM_OFFSET_PX: f32 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReorderSnapAnim { pub offset_px: f32, pub started: Instant }
impl ReorderSnapAnim {
    pub fn new(offset_px: f32, started: Instant) -> Self { Self { offset_px, started } }
    pub fn elapsed_ms(&self, now: Instant) -> u64 { now.saturating_duration_since(self.started).as_millis() as u64 }
    pub fn is_active(&self, now: Instant) -> bool { self.elapsed_ms(now) < REORDER_SNAP_DURATION_MS }
    pub fn current_offset(&self, now: Instant) -> f32 { self.offset_px * reorder_snap_remaining(self.elapsed_ms(now)) }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TaskWidthAnim {
    pub from_w: f32,
    pub to_w: f32,
    pub started: Instant,
}
impl TaskWidthAnim {
    pub fn new(from_w: f32, to_w: f32, started: Instant) -> Self { Self { from_w, to_w, started } }
    pub fn elapsed_ms(&self, now: Instant) -> u64 { now.saturating_duration_since(self.started).as_millis() as u64 }
    pub fn is_active(&self, now: Instant) -> bool { self.elapsed_ms(now) < TASK_WIDTH_ANIM_DURATION_MS }
    pub fn progress(&self, now: Instant) -> f32 { task_width_anim_progress(self.elapsed_ms(now)) }
    pub fn current_width(&self, now: Instant) -> f32 { (self.from_w + (self.to_w - self.from_w) * self.progress(now)).max(0.0) }
    pub fn current_width_to(&self, target_w: f32, now: Instant) -> f32 { (self.from_w + (target_w - self.from_w) * self.progress(now)).max(0.0) }
    pub fn gap_factor(&self, now: Instant) -> f32 {
        let t = self.progress(now);
        if self.from_w <= 0.01 && self.to_w > 0.01 { t }
        else if self.to_w <= 0.01 && self.from_w > 0.01 { 1.0 - t }
        else { 1.0 }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum GroupAnimKind {
    NewGroup,
    PinExpand { compact_w: f32 },
    PinCollapse { compact_w: f32, label: String, was_active: bool },
}

#[derive(Debug, Clone, PartialEq)]
pub struct GroupWidthAnim {
    pub kind: GroupAnimKind,
    pub anim: TaskWidthAnim,
}

#[derive(Debug, Clone)]
pub struct ClosingTileGhost {
    pub slot_pos: usize,
    pub label: String,
    pub was_active: bool,
    pub from_w: f32,
    pub anim: TaskWidthAnim,
}

#[derive(Debug, Clone)]
pub struct ClosingGroupGhost {
    pub app_key: String,
    pub group_pos: usize,
    pub icon_name: String,
    pub dominant_rgb: [u8; 3],
    pub label: Option<String>,
    pub was_active: bool,
    pub grouped_sliver: bool,
    pub from_w: f32,
    pub anim: TaskWidthAnim,
}

#[derive(Debug, Clone)]
pub struct TaskAnimState<H> {
    group_anims: HashMap<String, GroupWidthAnim>,
    tile_expand_anims: HashMap<H, TaskWidthAnim>,
    closing_tiles: HashMap<String, Vec<ClosingTileGhost>>,
    closing_groups: Vec<ClosingGroupGhost>,
}

impl<H> Default for TaskAnimState<H> {
    fn default() -> Self {
        Self {
            group_anims: HashMap::new(),
            tile_expand_anims: HashMap::new(),
            closing_tiles: HashMap::new(),
            closing_groups: Vec::new(),
        }
    }
}

impl<H: Eq + Hash + Clone> TaskAnimState<H> {
    pub fn is_empty(&self) -> bool {
        self.group_anims.is_empty()
            && self.tile_expand_anims.is_empty()
            && self.closing_tiles.is_empty()
            && self.closing_groups.is_empty()
    }
    pub fn prune_finished(&mut self, now: Instant) {
        self.group_anims.retain(|_, a| a.anim.is_active(now));
        self.tile_expand_anims.retain(|_, a| a.is_active(now));
        self.closing_tiles.retain(|_, v| {
            v.retain(|g| g.anim.is_active(now));
            !v.is_empty()
        });
        self.closing_groups.retain(|g| g.anim.is_active(now));
    }
    pub fn clear(&mut self) {
        self.group_anims.clear();
        self.tile_expand_anims.clear();
        self.closing_tiles.clear();
        self.closing_groups.clear();
    }
    pub fn clear_closing_ghosts(&mut self) {
        self.closing_tiles.clear();
        self.closing_groups.clear();
    }
    pub fn group_anim(&self, key: &str) -> Option<&GroupWidthAnim> { self.group_anims.get(key) }
    pub fn remove_group_anim(&mut self, key: &str) { self.group_anims.remove(key); }
    pub fn start_new_group_expand(&mut self, key: String, target_w: f32, now: Instant) {
        self.closing_tiles.remove(&key);
        self.group_anims.insert(key, GroupWidthAnim { kind: GroupAnimKind::NewGroup, anim: TaskWidthAnim::new(0.0, target_w, now) });
    }
    pub fn start_pin_expand(&mut self, key: String, from_w: f32, compact_w: f32, target_w: f32, now: Instant) {
        self.closing_tiles.remove(&key);
        self.group_anims.insert(key, GroupWidthAnim { kind: GroupAnimKind::PinExpand { compact_w }, anim: TaskWidthAnim::new(from_w, target_w, now) });
    }
    pub fn start_pin_collapse(&mut self, key: String, from_w: f32, compact_w: f32, label: String, was_active: bool, now: Instant) {
        self.closing_tiles.remove(&key);
        self.group_anims.insert(
            key,
            GroupWidthAnim {
                kind: GroupAnimKind::PinCollapse { compact_w, label, was_active },
                anim: TaskWidthAnim::new(from_w, compact_w, now),
            },
        );
    }
    pub fn start_tile_expand(&mut self, handle: H, target_w: f32, now: Instant) {
        self.tile_expand_anims.insert(handle, TaskWidthAnim::new(0.0, target_w, now));
    }
    pub fn remove_tile_expand(&mut self, handle: &H) { self.tile_expand_anims.remove(handle); }
    pub fn is_tile_animating(&self, handle: &H, now: Instant) -> bool {
        self.tile_expand_anims.get(handle).is_some_and(|a| a.is_active(now))
    }
    pub fn tile_current_width(&self, handle: &H, target_w: f32, now: Instant) -> f32 {
        self.tile_expand_anims
            .get(handle)
            .filter(|a| a.is_active(now))
            .map_or(target_w, |a| a.current_width_to(target_w, now))
    }
    pub fn insert_closing_tile(&mut self, app_key: String, removed_live_idx: usize, ghost: ClosingTileGhost) {
        let list = self.closing_tiles.entry(app_key).or_default();
        let insert_at = list.iter().take_while(|g| g.slot_pos <= removed_live_idx).count();
        for g in &mut list[insert_at..] {
            g.slot_pos = g.slot_pos.saturating_sub(1);
        }
        list.insert(insert_at, ghost);
    }
    pub fn clear_closing_tiles_for(&mut self, app_key: &str) { self.closing_tiles.remove(app_key); }
    pub fn closing_tiles_for(&self, app_key: &str, now: Instant) -> Vec<&ClosingTileGhost> {
        self.closing_tiles
            .get(app_key)
            .map_or_else(Vec::new, |v| v.iter().filter(|g| g.anim.is_active(now)).collect())
    }
    pub fn insert_closing_group(&mut self, removed_group_idx: usize, ghost: ClosingGroupGhost) {
        let insert_at = self.closing_groups.iter().take_while(|g| g.group_pos <= removed_group_idx).count();
        for g in &mut self.closing_groups[insert_at..] {
            g.group_pos = g.group_pos.saturating_sub(1);
        }
        self.closing_groups.insert(insert_at, ghost);
    }
    pub fn closing_groups(&self) -> &[ClosingGroupGhost] { &self.closing_groups }
}

pub fn needs_anim_tick<H: Eq + Hash + Clone>(is_dragging: bool, reorder_anims_empty: bool, task_anims: &TaskAnimState<H>) -> bool {
    is_dragging || !reorder_anims_empty || !task_anims.is_empty()
}

#[cfg(test)]
pub fn compute_visual_spans(items: &[(f32, f32)], gap: f32) -> (Vec<(f32, f32)>, f32) {
    let mut x = 0.0_f32;
    let spans = items
        .iter()
        .map(|&(w, gf)| {
            let s = (x, x + w);
            x += w + gap * gf.clamp(0.0, 1.0);
            s
        })
        .collect();
    (spans, x)
}

pub fn compute_group_spans(widths: &[f32], gap: f32) -> Vec<(f32, f32)> {
    let mut x = 0.0_f32;
    widths.iter().map(|&w| { let s = (x, x + w); x += w + gap; s }).collect()
}
pub fn spans_total_width(spans: &[(f32, f32)]) -> f32 { spans.last().map_or(0.0, |&(_, x1)| x1) }
pub fn clamped_drag_left(px: f32, grab: f32, w: f32, right: f32) -> f32 { (px - grab).clamp(0.0, (right - w).max(0.0)) }

pub fn next_swap_target(spans: &[(f32, f32)], drag_idx: usize, drag_left: f32, hyst: f32) -> Option<usize> {
    let &(sx, sx1) = spans.get(drag_idx)?;
    let (ni, edge, right) = if drag_left > sx && drag_idx + 1 < spans.len() { (drag_idx + 1, drag_left + (sx1 - sx), true) }
        else if drag_left < sx && drag_idx > 0 { (drag_idx - 1, drag_left, false) }
        else { return None };
    let (nx0, nx1) = spans[ni];
    let (mid, h) = (0.5 * (nx0 + nx1), hyst.max(0.0).min(((nx1 - nx0) * 0.25).max(0.0)));
    ((right && edge > mid + h) || (!right && edge < mid - h)).then_some(ni)
}

pub fn resolve_drag_swaps(widths: &[f32], gap: f32, drag_idx: usize, drag_left: f32, hyst: f32) -> usize {
    if drag_idx >= widths.len() || widths.len() < 2 { return drag_idx; }
    let (mut cur, mut idx) = (widths.to_vec(), drag_idx);
    for _ in 0..widths.len() {
        let Some(next) = next_swap_target(&compute_group_spans(&cur, gap), idx, drag_left, hyst) else { break };
        cur.swap(idx, next);
        idx = next;
    }
    idx
}

pub fn retarget_offset_px(old_x: f32, old_off: f32, new_x: f32) -> f32 { (old_x + old_off) - new_x }

pub fn retarget_displaced_anims(anims: &mut HashMap<String, ReorderSnapAnim>, kb: &[String], sb: &[(f32, f32)], ka: &[String], sa: &[(f32, f32)], drag_k: &str, now: Instant) {
    for (k, &(nx0, _)) in ka.iter().zip(sa) {
        if k == drag_k { continue; }
        let Some(ox0) = kb.iter().zip(sb).find_map(|(bk, &(x0, _))| (bk == k).then_some(x0)) else { continue };
        if (nx0 - ox0).abs() < 0.01 { continue; }
        let off = retarget_offset_px(ox0, anims.get(k).map_or(0.0, |a| a.current_offset(now)), nx0);
        if off.abs() >= MIN_ANIM_OFFSET_PX { anims.insert(k.clone(), ReorderSnapAnim::new(off, now)); } else { anims.remove(k); }
    }
}

pub fn start_release_snap(anims: &mut HashMap<String, ReorderSnapAnim>, key: &str, vis_x: f32, slot_x: f32, now: Instant) -> bool {
    let off = vis_x - slot_x;
    if off.abs() >= MIN_ANIM_OFFSET_PX { anims.insert(key.to_string(), ReorderSnapAnim::new(off, now)); true } else { anims.remove(key); false }
}

pub fn reconcile_pinned_slots<T>(groups: &mut [T], pins: &[String], mut key_of: impl FnMut(&T) -> &str, mut is_pinned: impl FnMut(&T) -> bool) {
    let slots: Vec<usize> = groups.iter().enumerate().filter_map(|(i, g)| is_pinned(g).then_some(i)).collect();
    if slots.len() <= 1 { return; }
    let mut desired: Vec<_> = slots.iter().enumerate().map(|(pos, &si)| {
        let k = key_of(&groups[si]);
        (pins.iter().position(|p| p.eq_ignore_ascii_case(k)).unwrap_or(usize::MAX), pos)
    }).collect();
    desired.sort_by_key(|&x| x);
    let mut perm: Vec<usize> = desired.into_iter().map(|(_, p)| p).collect();
    let mut vis = vec![false; perm.len()];
    for s in 0..perm.len() {
        if vis[s] || perm[s] == s { vis[s] = true; continue; }
        let mut cur = s;
        vis[cur] = true;
        while perm[cur] != s { let nx = perm[cur]; groups.swap(slots[cur], slots[nx]); cur = nx; vis[cur] = true; }
        perm[cur] = cur;
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;
    use super::*;
    const GAP: f32 = 2.0;
    fn keys(ns: &[&str]) -> Vec<String> { ns.iter().map(|s| (*s).into()).collect() }
    #[derive(Clone)] struct MG { id: String, pinned: bool, wins: usize }
    fn mg(id: &str, pinned: bool, wins: usize) -> MG { MG { id: id.into(), pinned, wins } }
    fn ids(gs: &[MG]) -> Vec<&str> { gs.iter().map(|g| g.id.as_str()).collect() }
    fn p_pins(gs: &[MG]) -> Vec<String> { gs.iter().filter(|g| g.pinned).map(|g| g.id.clone()).collect() }

    #[test] fn clamped_drag_left_tracks_pointer_1_to_1_within_taskbar_bounds() {
        for (px, g, w, r, want) in [(72.0, 22.0, 60.0, 184.0, 50.0), (73.25, 22.0, 60.0, 184.0, 51.25), (10.0, 22.0, 60.0, 184.0, 0.0), (300.0, 22.0, 60.0, 184.0, 124.0), (90.0, 15.0, 60.0, 60.0, 0.0)] {
            assert_eq!(clamped_drag_left(px, g, w, r), want);
        }
    }
    #[test] fn leading_edge_past_neighbour_centerpoint_triggers_swap_both_directions() {
        let s = compute_group_spans(&[60.0; 3], GAP);
        for (i, x, w) in [(0, 35.0, None), (0, 36.0, None), (0, 36.1, Some(1)), (2, 89.0, None), (2, 88.0, None), (2, 87.9, Some(1))] { assert_eq!(next_swap_target(&s, i, x, SWAP_HYSTERESIS_PX), w); }
    }
    #[test] fn unequal_widths_use_leading_edge_and_preserve_deadband() {
        let (nw, wn) = (compute_group_spans(&[60.0, 160.0], GAP), compute_group_spans(&[160.0, 60.0], GAP));
        for (sp, i, x, w) in [(&nw, 0, 85.9, None), (&nw, 0, 86.1, Some(1)), (&wn, 1, 86.1, None), (&wn, 1, 76.1, None), (&wn, 1, 75.9, Some(0)), (&wn, 0, 35.9, None), (&wn, 0, 36.1, Some(1)), (&nw, 1, 36.1, None), (&nw, 1, 26.1, None), (&nw, 1, 25.9, Some(0))] {
            assert_eq!(next_swap_target(sp, i, x, SWAP_HYSTERESIS_PX), w);
        }
    }
    #[test] fn hysteresis_prevents_flip_flop_on_threshold_jitter() {
        let (mut w, mut i) = (vec![60.0; 3], 0);
        let t = resolve_drag_swaps(&w, GAP, i, 36.5, SWAP_HYSTERESIS_PX);
        assert_eq!(t, 1); w.swap(i, t); i = t;
        for x in [36.0, 34.5, 32.0, 30.0, 28.0, 26.1, 35.9] { assert_eq!(resolve_drag_swaps(&w, GAP, i, x, SWAP_HYSTERESIS_PX), 1); }
        let b = resolve_drag_swaps(&w, GAP, i, 25.5, SWAP_HYSTERESIS_PX);
        assert_eq!(b, 0); w.swap(i, b); i = b;
        for x in [26.0, 29.0, 33.0, 35.9] { assert_eq!(resolve_drag_swaps(&w, GAP, i, x, SWAP_HYSTERESIS_PX), 0); }
    }
    #[test] fn fast_drag_resolves_multiple_swaps_in_one_step() {
        assert_eq!((resolve_drag_swaps(&[60.0; 4], GAP, 0, 186.0, SWAP_HYSTERESIS_PX), resolve_drag_swaps(&[60.0; 4], GAP, 3, 0.0, SWAP_HYSTERESIS_PX)), (3, 0));
    }
    #[test] fn retargeting_mid_flight_preserves_exact_visual_position_across_quick_swaps() {
        let (t0, mut a, s, k0, k1) = (Instant::now(), HashMap::new(), compute_group_spans(&[60.0; 3], GAP), keys(&["a", "b", "c"]), keys(&["b", "a", "c"]));
        retarget_displaced_anims(&mut a, &k0, &s, &k1, &s, "a", t0);
        assert!(!a.contains_key("a") && !a.contains_key("c") && (s[0].0 + a["b"].current_offset(t0) - 62.0).abs() < 1e-4);
        let t1 = t0 + Duration::from_millis(50);
        let bb = s[0].0 + a["b"].current_offset(t1);
        retarget_displaced_anims(&mut a, &k1, &s, &k0, &s, "a", t1);
        let bm = s[1].0 + a["b"].current_offset(t1 + Duration::from_millis(REORDER_SNAP_DURATION_MS / 2));
        let td = t1 + Duration::from_millis(REORDER_SNAP_DURATION_MS);
        assert!(bb > 0.0 && bb < 62.0 && (s[1].0 + a["b"].current_offset(t1) - bb).abs() < 1e-4 && bm > bb && bm < 62.0 && !a["b"].is_active(td) && a["b"].current_offset(td) == 0.0);
    }
    #[test] fn quick_forward_chain_leaves_unrelated_in_flight_neighbours_undisturbed() {
        let (t0, mut a, s, k0, k1, k2) = (Instant::now(), HashMap::new(), compute_group_spans(&[60.0; 3], GAP), keys(&["a", "b", "c"]), keys(&["b", "a", "c"]), keys(&["b", "c", "a"]));
        retarget_displaced_anims(&mut a, &k0, &s, &k1, &s, "a", t0);
        let (bs, t1) = (a["b"].started, t0 + Duration::from_millis(35));
        retarget_displaced_anims(&mut a, &k1, &s, &k2, &s, "a", t1);
        assert!(a["b"].started == bs && (s[1].0 + a["c"].current_offset(t1) - 124.0).abs() < 1e-4);
    }
    #[test] fn release_snap_eases_from_free_pointer_x_to_final_slot() {
        let (t0, mut a) = (Instant::now(), HashMap::new());
        assert!(start_release_snap(&mut a, "a", 94.0, 62.0, t0) && (62.0 + a["a"].current_offset(t0) - 94.0).abs() < 1e-4);
        assert!(a["a"].current_offset(t0 + Duration::from_millis(REORDER_SNAP_DURATION_MS)) == 0.0 && !start_release_snap(&mut a, "a", 62.2, 62.0, t0) && !a.contains_key("a"));
    }
    #[test] fn dragging_unpinned_between_pinned_holds_slot_across_sync() {
        let mut gs = vec![mg("pin-a", true, 1), mg("pin-b", true, 0), mg("unpin-x", false, 1)];
        let m = gs.remove(2); gs.insert(1, m);
        let pins = p_pins(&gs);
        reconcile_pinned_slots(&mut gs, &pins, |g| &g.id, |g| g.pinned);
        assert_eq!((pins, ids(&gs)), (keys(&["pin-a", "pin-b"]), vec!["pin-a", "unpin-x", "pin-b"]));
    }
    #[test] fn dragging_pinned_around_inserted_unpinned_updates_pins_cleanly() {
        let mut gs = vec![mg("pin-a", true, 1), mg("unpin-x", false, 1), mg("pin-b", true, 1), mg("pin-c", true, 0)];
        let m = gs.remove(3); gs.insert(0, m);
        let pins = p_pins(&gs);
        reconcile_pinned_slots(&mut gs, &pins, |g| &g.id, |g| g.pinned);
        assert_eq!((pins, ids(&gs)), (keys(&["pin-c", "pin-a", "pin-b"]), vec!["pin-c", "pin-a", "unpin-x", "pin-b"]));
        reconcile_pinned_slots(&mut gs, &keys(&["pin-b", "pin-c", "pin-a"]), |g| &g.id, |g| g.pinned);
        assert_eq!(ids(&gs), vec!["pin-b", "pin-c", "unpin-x", "pin-a"]);
    }
    #[test] fn closing_interleaved_unpinned_forgets_position_without_altering_pins() {
        let mut gs = vec![mg("pin-a", true, 1), mg("unpin-x", false, 1), mg("pin-b", true, 1)];
        let before = p_pins(&gs);
        gs[1].wins = 0; gs.retain(|g| g.pinned || g.wins > 0);
        assert_eq!((ids(&gs), p_pins(&gs)), (vec!["pin-a", "pin-b"], before));
        gs.push(mg("unpin-x", false, 1));
        assert_eq!(ids(&gs), vec!["pin-a", "pin-b", "unpin-x"]);
    }

    #[test] fn launch_expand_interpolates_from_zero_and_slides_neighbors_without_jumps() {
        let t0 = Instant::now();
        let mut st: TaskAnimState<u32> = TaskAnimState::default();
        st.start_new_group_expand("kitty".into(), 160.0, t0);
        let anim = st.group_anim("kitty").unwrap().anim;

        // At t = 0: new item occupies 0 width and 0 gap, so neighbor at index 2 does not jump.
        let (s0, _) = compute_visual_spans(&[(60.0, 1.0), (anim.current_width_to(160.0, t0), anim.gap_factor(t0)), (160.0, 1.0)], GAP);
        assert_eq!(s0[1], (62.0, 62.0));
        assert_eq!(s0[2].0, 62.0);

        // Mid-flight: expanding smoothly left-to-right; neighbor follows exact animated width + gap.
        let tm = t0 + Duration::from_millis(TASK_WIDTH_ANIM_DURATION_MS / 2);
        let wm = anim.current_width_to(160.0, tm);
        let gm = anim.gap_factor(tm);
        assert!(wm > 120.0 && wm < 160.0 && gm > 0.75 && gm < 1.0);
        let (sm, _) = compute_visual_spans(&[(60.0, 1.0), (wm, gm), (160.0, 1.0)], GAP);
        assert!((sm[2].0 - (62.0 + wm + GAP * gm)).abs() < 1e-4);

        // At completion: exact full width and full gap; prune removes it cleanly.
        let td = t0 + Duration::from_millis(TASK_WIDTH_ANIM_DURATION_MS);
        assert!(!anim.is_active(td));
        assert_eq!(anim.current_width_to(160.0, td), 160.0);
        assert_eq!(anim.gap_factor(td), 1.0);
        st.prune_finished(td);
        assert!(st.is_empty());
    }

    #[test] fn close_collapse_interpolates_to_zero_and_drops_ghost_on_completion() {
        let t0 = Instant::now();
        let mut st: TaskAnimState<u32> = TaskAnimState::default();
        st.insert_closing_group(1, ClosingGroupGhost {
            app_key: "firefox".into(), group_pos: 1, icon_name: "firefox".into(), dominant_rgb: [255, 128, 0],
            label: Some("Firefox".into()), was_active: true, grouped_sliver: false, from_w: 160.0,
            anim: TaskWidthAnim::new(160.0, 0.0, t0),
        });
        let g = &st.closing_groups()[0];

        // At t = 0: matches exact pre-close width and gap (zero jump on close).
        let (s0, _) = compute_visual_spans(&[(60.0, 1.0), (g.anim.current_width(t0), g.anim.gap_factor(t0)), (160.0, 1.0)], GAP);
        assert_eq!(s0[1], (62.0, 222.0));
        assert_eq!(s0[2].0, 224.0);

        // Mid-flight: smoothly collapses toward 0 and pulls right neighbor left.
        let tm = t0 + Duration::from_millis(TASK_WIDTH_ANIM_DURATION_MS / 2);
        let wm = g.anim.current_width(tm);
        let gm = g.anim.gap_factor(tm);
        assert!(wm > 0.0 && wm < 40.0 && gm > 0.0 && gm < 0.25);
        let (sm, _) = compute_visual_spans(&[(60.0, 1.0), (wm, gm), (160.0, 1.0)], GAP);
        assert!((sm[2].0 - (62.0 + wm + GAP * gm)).abs() < 1e-4);

        // At completion: reaches 0 width + 0 gap (matches post-drop neighbor x = 62.0) and drops ghost.
        let td = t0 + Duration::from_millis(TASK_WIDTH_ANIM_DURATION_MS);
        let (sd, _) = compute_visual_spans(&[(60.0, 1.0), (g.anim.current_width(td), g.anim.gap_factor(td)), (160.0, 1.0)], GAP);
        assert_eq!(sd[2].0, 62.0);
        st.prune_finished(td);
        assert!(st.closing_groups().is_empty() && st.is_empty());
    }

    #[test] fn pin_compact_to_labeled_expand_and_collapse_interpolates_without_jump() {
        let t0 = Instant::now();
        let mut st: TaskAnimState<u32> = TaskAnimState::default();
        st.start_pin_expand("brave".into(), 60.0, 60.0, 160.0, t0);
        let exp = st.group_anim("brave").unwrap().anim;
        assert_eq!(exp.current_width_to(160.0, t0), 60.0);
        assert_eq!(exp.gap_factor(t0), 1.0);

        let t_mid = t0 + Duration::from_millis(TASK_WIDTH_ANIM_DURATION_MS / 2);
        let w_mid = exp.current_width_to(160.0, t_mid);
        assert!(w_mid > 130.0 && w_mid < 160.0);

        // Reversing mid-flight into collapse starts from exact current width (no jump).
        st.start_pin_collapse("brave".into(), w_mid, 60.0, "Brave".into(), true, t_mid);
        let col = st.group_anim("brave").unwrap().anim;
        assert!((col.current_width_to(60.0, t_mid) - w_mid).abs() < 1e-4);
        assert_eq!(col.gap_factor(t_mid), 1.0);
        let t_done = t_mid + Duration::from_millis(TASK_WIDTH_ANIM_DURATION_MS);
        assert_eq!(col.current_width_to(60.0, t_done), 60.0);
        st.prune_finished(t_done);
        assert!(st.is_empty());
    }

    #[test] fn multi_window_group_closing_tile_preserves_order_and_collapses_only_removed_tile() {
        let t0 = Instant::now();
        let mut st: TaskAnimState<u32> = TaskAnimState::default();
        // Group has 3 tiles [W0, W1, W2]; close W2 (index 2), then W1 (index 1).
        st.insert_closing_tile("code".into(), 2, ClosingTileGhost {
            slot_pos: 2, label: "W2".into(), was_active: false, from_w: 160.0, anim: TaskWidthAnim::new(160.0, 0.0, t0),
        });
        let t1 = t0 + Duration::from_millis(30);
        st.insert_closing_tile("code".into(), 1, ClosingTileGhost {
            slot_pos: 1, label: "W1".into(), was_active: true, from_w: 160.0, anim: TaskWidthAnim::new(160.0, 0.0, t1),
        });
        let ghosts = st.closing_tiles_for("code", t1);
        assert_eq!(ghosts.len(), 2);
        assert_eq!((ghosts[0].label.as_str(), ghosts[0].slot_pos), ("W1", 1));
        assert_eq!((ghosts[1].label.as_str(), ghosts[1].slot_pos), ("W2", 1));
        // Live tile W0 remains full width while removed tiles collapse independently.
        assert_eq!(st.tile_current_width(&0, 160.0, t1), 160.0);
        assert!(ghosts[1].anim.current_width(t1) < ghosts[0].anim.current_width(t1));
    }

    #[test] fn animation_subscription_stops_completely_when_idle() {
        let t0 = Instant::now();
        let mut st: TaskAnimState<u32> = TaskAnimState::default();
        assert!(!needs_anim_tick(false, true, &st));

        st.start_tile_expand(42, 160.0, t0);
        assert!(needs_anim_tick(false, true, &st));

        let t_mid = t0 + Duration::from_millis(TASK_WIDTH_ANIM_DURATION_MS / 2);
        st.prune_finished(t_mid);
        assert!(needs_anim_tick(false, true, &st));

        let t_done = t0 + Duration::from_millis(TASK_WIDTH_ANIM_DURATION_MS);
        st.prune_finished(t_done);
        assert!(st.is_empty());
        assert!(!needs_anim_tick(false, true, &st));
        // Still ticks if reorder snap or drag is active.
        assert!(needs_anim_tick(true, true, &st));
        assert!(needs_anim_tick(false, false, &st));
    }
}
