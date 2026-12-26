// SPDX-License-Identifier: GPL-3.0-only
use cosmic::iced::{Point, Rectangle};
use crate::catalog::CategoryId;

pub const DWELL_MS: u64 = 140;
pub const MIN_MOVEMENT_PX: f32 = 2.0;
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum HoverDecision { SwitchNow(CategoryId), Defer { cat: CategoryId, seq: u64 }, Ignore }

pub fn is_moving_toward_submenu(prev: Point, curr: Point, r: Rectangle) -> bool {
    let (dx, dy, right) = (curr.x - prev.x, curr.y - prev.y, r.x + r.width);
    if dx <= 0.0 || dx.hypot(dy) < MIN_MOVEMENT_PX || prev.x >= right { return false; }
    let (dist_x, slope) = ((right - prev.x).max(1.0), dy / dx);
    slope >= (r.y - prev.y) / dist_x && slope <= (r.y + r.height - prev.y) / dist_x
}

#[derive(Debug, Default)]
pub struct HoverAim { last_pos: Option<Point>, aim_anchor: Option<Point>, pending_category: Option<CategoryId>, dwell_seq: u64 }
impl HoverAim {
    pub fn reset(&mut self) { self.last_pos = None; self.aim_anchor = None; self.pending_category = None; }
    pub fn on_cursor_moved(&mut self, pos: Point, r: Rectangle) {
        if pos.x >= r.x + r.width || pos.x < r.x { self.aim_anchor = None; self.pending_category = None; }
        else if let Some(prev) = self.last_pos {
            if is_moving_toward_submenu(prev, pos, r) { self.aim_anchor = Some(pos); }
            else if (pos.y - prev.y).abs() >= MIN_MOVEMENT_PX && pos.x - prev.x <= 0.5 { self.aim_anchor = None; }
        }
        self.last_pos = Some(pos);
    }
    pub fn on_category_entered(&mut self, cat: CategoryId, active: CategoryId) -> HoverDecision {
        if cat == active { self.pending_category = None; return HoverDecision::Ignore; }
        if self.aim_anchor.is_some() { self.pending_category = Some(cat); self.dwell_seq += 1; HoverDecision::Defer { cat, seq: self.dwell_seq } }
        else { self.pending_category = None; HoverDecision::SwitchNow(cat) }
    }
    pub fn on_dwell_expired(&mut self, seq: u64) -> Option<CategoryId> {
        if seq != self.dwell_seq { return None; }
        self.aim_anchor = None; self.pending_category.take()
    }
}

pub const CATEGORY_EXPAND_HOVER_MS: u64 = 200;

/// Pending 200 ms hover-over auto-expand of a category row.
/// Every cancel or restart bumps the sequence, so a timer started earlier can never fire late.
#[derive(Debug, Default)]
pub struct CategoryHoverExpand { pending: Option<CategoryId>, seq: u64 }
impl CategoryHoverExpand {
    pub fn cancel(&mut self) { self.pending = None; self.seq = self.seq.wrapping_add(1); }
    /// Pointer entered a category. Returns the timer seq to arm, or None when the drawer is already expanded
    /// or "Switch categories on hover" is off (the 200 ms auto-expand follows that setting).
    pub fn on_enter(&mut self, cat: CategoryId, drawer_expanded: bool, hover_enabled: bool) -> Option<u64> {
        self.cancel();
        if drawer_expanded || !hover_enabled { return None; }
        self.pending = Some(cat);
        Some(self.seq)
    }
    /// Pointer left a category. Ignored when another category has since been entered.
    pub fn on_leave(&mut self, cat: CategoryId) { if self.pending == Some(cat) { self.cancel(); } }
    /// Timer elapsed. Returns the category to expand only if it is still the pending one.
    pub fn on_timeout(&mut self, seq: u64) -> Option<CategoryId> {
        if seq != self.seq { return None; }
        self.pending.take()
    }
    #[cfg(test)]
    pub fn pending(&self) -> Option<CategoryId> { self.pending }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rect() -> Rectangle { Rectangle { x: 200.0, y: 10.0, width: 168.0, height: 400.0 } }
    #[test] fn diagonal_move_toward_results_arms_cone_and_defers_category_switch() {
        let mut a = HoverAim::default();
        a.on_cursor_moved(Point::new(260.0, 100.0), rect()); a.on_cursor_moved(Point::new(280.0, 115.0), rect());
        assert_eq!(a.on_category_entered(CategoryId::Graphics, CategoryId::Accessories), HoverDecision::Defer { cat: CategoryId::Graphics, seq: 1 });
    }
    #[test] fn vertical_move_disarms_cone_and_switches_immediately() {
        let mut a = HoverAim::default();
        for p in [(260.0, 100.0), (275.0, 110.0), (275.0, 130.0)] { a.on_cursor_moved(Point::new(p.0, p.1), rect()); }
        assert_eq!(a.on_category_entered(CategoryId::Internet, CategoryId::Accessories), HoverDecision::SwitchNow(CategoryId::Internet));
    }
    #[test] fn dwell_timeout_commits_pending_category_only_for_matching_seq() {
        let mut a = HoverAim::default();
        a.on_cursor_moved(Point::new(250.0, 100.0), rect()); a.on_cursor_moved(Point::new(270.0, 112.0), rect());
        let HoverDecision::Defer { seq: s1, .. } = a.on_category_entered(CategoryId::Games, CategoryId::All) else { panic!() };
        let HoverDecision::Defer { seq: s2, .. } = a.on_category_entered(CategoryId::Office, CategoryId::All) else { panic!() };
        assert_eq!((a.on_dwell_expired(s1), a.on_dwell_expired(s2)), (None, Some(CategoryId::Office)));
    }
    #[test] fn hover_expand_arms_200ms_and_fires_once_for_collapsed_drawer() {
        assert_eq!(CATEGORY_EXPAND_HOVER_MS, 200);
        let mut h = CategoryHoverExpand::default();
        let seq = h.on_enter(CategoryId::Games, false, true).expect("armed");
        assert_eq!(h.pending(), Some(CategoryId::Games));
        assert_eq!(h.on_timeout(seq), Some(CategoryId::Games));
        assert_eq!(h.on_timeout(seq), None);
    }
    #[test] fn hover_expand_does_not_arm_when_switch_categories_on_hover_is_off() {
        let mut h = CategoryHoverExpand::default();
        assert_eq!(h.on_enter(CategoryId::Games, false, false), None);
        assert_eq!(h.pending(), None);
        // Turning the setting off while a timer is pending drops it, so the stale timer cannot expand.
        let seq = h.on_enter(CategoryId::Games, false, true).unwrap();
        assert_eq!(h.on_enter(CategoryId::Office, false, false), None);
        assert_eq!((h.on_timeout(seq), h.pending()), (None, None));
    }
    #[test] fn hover_expand_is_noop_when_drawer_already_expanded() {
        let mut h = CategoryHoverExpand::default();
        assert_eq!(h.on_enter(CategoryId::Games, true, true), None);
        assert_eq!(h.pending(), None);
    }
    #[test] fn leaving_category_cancels_pending_hover_expand() {
        let mut h = CategoryHoverExpand::default();
        let seq = h.on_enter(CategoryId::Games, false, true).unwrap();
        h.on_leave(CategoryId::Games);
        assert_eq!(h.on_timeout(seq), None);
    }
    #[test] fn moving_to_another_category_restarts_timer_and_stale_leave_is_ignored() {
        let mut h = CategoryHoverExpand::default();
        let s1 = h.on_enter(CategoryId::Games, false, true).unwrap();
        let s2 = h.on_enter(CategoryId::Office, false, true).unwrap();
        h.on_leave(CategoryId::Games);
        assert_ne!(s1, s2);
        assert_eq!(h.on_timeout(s1), None);
        assert_eq!(h.pending(), Some(CategoryId::Office));
        assert_eq!(h.on_timeout(s2), Some(CategoryId::Office));
    }
    #[test] fn closing_menu_or_entering_search_cancels_pending_hover_expand() {
        let mut h = CategoryHoverExpand::default();
        let seq = h.on_enter(CategoryId::Internet, false, true).unwrap();
        h.cancel();
        assert_eq!((h.on_timeout(seq), h.pending()), (None, None));
    }
    #[test] fn entering_results_column_cancels_pending_switch() {
        let mut a = HoverAim::default();
        a.on_cursor_moved(Point::new(340.0, 100.0), rect()); a.on_cursor_moved(Point::new(360.0, 112.0), rect());
        let HoverDecision::Defer { seq, .. } = a.on_category_entered(CategoryId::Office, CategoryId::All) else { panic!() };
        a.on_cursor_moved(Point::new(385.0, 120.0), rect());
        assert_eq!(a.on_dwell_expired(seq), None);
    }
}
