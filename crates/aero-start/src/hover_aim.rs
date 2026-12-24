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
    #[test] fn entering_results_column_cancels_pending_switch() {
        let mut a = HoverAim::default();
        a.on_cursor_moved(Point::new(340.0, 100.0), rect()); a.on_cursor_moved(Point::new(360.0, 112.0), rect());
        let HoverDecision::Defer { seq, .. } = a.on_category_entered(CategoryId::Office, CategoryId::All) else { panic!() };
        a.on_cursor_moved(Point::new(385.0, 120.0), rect());
        assert_eq!(a.on_dwell_expired(seq), None);
    }
}
