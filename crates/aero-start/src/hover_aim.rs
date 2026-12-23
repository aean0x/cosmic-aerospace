// SPDX-License-Identifier: GPL-3.0-only

use cosmic::iced::{Point, Rectangle};

use crate::catalog::CategoryId;

/// One-shot dwell delay before committing a deferred category hover switch if the user
/// stops moving diagonally inside the trajectory cone.
pub const DWELL_MS: u64 = 140;

/// Minimum pointer step (logical px) required to classify movement direction
/// (matches Cinnamon `MIN_MOVEMENT = 2`, `applet.js:2076`).
pub const MIN_MOVEMENT_PX: f32 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoverDecision {
    SwitchNow(CategoryId),
    Defer { cat: CategoryId, seq: u64 },
    Ignore,
}

/// Returns `true` when pointer movement from `prev` to `curr` heads rightward into the
/// triangle cone spanning from `prev` to the top-right and bottom-right corners of
/// Column 2 (`cat_rect`), indicating diagonal transit toward Column 3 (Applications).
pub fn is_moving_toward_submenu(prev: Point, curr: Point, cat_rect: Rectangle) -> bool {
    let dx = curr.x - prev.x;
    let dy = curr.y - prev.y;
    if dx <= 0.0 || dx.hypot(dy) < MIN_MOVEMENT_PX {
        return false;
    }
    let cat_right = cat_rect.x + cat_rect.width;
    if prev.x >= cat_right {
        return false;
    }
    let dist_x = (cat_right - prev.x).max(1.0);
    let slope_top = (cat_rect.y - prev.y) / dist_x;
    let slope_bot = ((cat_rect.y + cat_rect.height) - prev.y) / dist_x;
    let move_slope = dy / dx;
    move_slope >= slope_top && move_slope <= slope_bot
}

/// Event-driven Wayland menu-aim guard: zero continuous polling timers.
/// Suppresses accidental category switches while moving diagonally from Col 2 to Col 3,
/// while switching immediately on vertical movement or after a single 140ms dwell stop.
#[derive(Debug, Default)]
pub struct HoverAim {
    last_pos: Option<Point>,
    aim_anchor: Option<Point>,
    pending_category: Option<CategoryId>,
    dwell_seq: u64,
}

impl HoverAim {
    pub fn reset(&mut self) {
        self.last_pos = None;
        self.aim_anchor = None;
        self.pending_category = None;
    }

    pub fn on_cursor_moved(&mut self, pos: Point, cat_rect: Rectangle) {
        let cat_right = cat_rect.x + cat_rect.width;
        if pos.x >= cat_right || pos.x < cat_rect.x {
            // Pointer exited Column 2 into Results or Sidebar: cancel any pending switch.
            self.aim_anchor = None;
            self.pending_category = None;
            self.last_pos = Some(pos);
            return;
        }

        if let Some(prev) = self.last_pos {
            let dx = pos.x - prev.x;
            let dy = pos.y - prev.y;
            if is_moving_toward_submenu(prev, pos, cat_rect) {
                self.aim_anchor = Some(pos);
            } else if dy.abs() >= MIN_MOVEMENT_PX && dx <= 0.5 {
                // Deliberate vertical movement inside Column 2: disarm cone immediately.
                self.aim_anchor = None;
            }
        }
        self.last_pos = Some(pos);
    }

    pub fn on_category_entered(
        &mut self,
        cat: CategoryId,
        active_cat: CategoryId,
    ) -> HoverDecision {
        if cat == active_cat {
            self.pending_category = None;
            return HoverDecision::Ignore;
        }
        if self.aim_anchor.is_some() {
            self.pending_category = Some(cat);
            self.dwell_seq += 1;
            HoverDecision::Defer {
                cat,
                seq: self.dwell_seq,
            }
        } else {
            self.pending_category = None;
            HoverDecision::SwitchNow(cat)
        }
    }

    pub fn on_dwell_expired(&mut self, seq: u64) -> Option<CategoryId> {
        if seq != self.dwell_seq {
            return None;
        }
        self.aim_anchor = None;
        self.pending_category.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cat_rect() -> Rectangle {
        Rectangle {
            x: 200.0,
            y: 10.0,
            width: 168.0,
            height: 400.0,
        }
    }

    #[test]
    fn diagonal_move_toward_results_arms_cone_and_defers_category_switch() {
        let mut aim = HoverAim::default();
        let rect = cat_rect();

        // Start inside Col 2 and move diagonally down-right toward Col 3.
        aim.on_cursor_moved(Point::new(260.0, 100.0), rect);
        aim.on_cursor_moved(Point::new(280.0, 115.0), rect);

        match aim.on_category_entered(CategoryId::Graphics, CategoryId::Accessories) {
            HoverDecision::Defer { cat, seq } => {
                assert_eq!(cat, CategoryId::Graphics);
                assert_eq!(seq, 1);
            }
            other => panic!("expected Defer during diagonal transit, got {other:?}"),
        }
    }

    #[test]
    fn vertical_move_disarms_cone_and_switches_immediately() {
        let mut aim = HoverAim::default();
        let rect = cat_rect();

        // Arm cone via diagonal move, then move straight down vertically.
        aim.on_cursor_moved(Point::new(260.0, 100.0), rect);
        aim.on_cursor_moved(Point::new(275.0, 110.0), rect);
        aim.on_cursor_moved(Point::new(275.0, 130.0), rect);

        assert_eq!(
            aim.on_category_entered(CategoryId::Internet, CategoryId::Accessories),
            HoverDecision::SwitchNow(CategoryId::Internet)
        );
    }

    #[test]
    fn dwell_timeout_commits_pending_category_only_for_matching_seq() {
        let mut aim = HoverAim::default();
        let rect = cat_rect();

        aim.on_cursor_moved(Point::new(250.0, 100.0), rect);
        aim.on_cursor_moved(Point::new(270.0, 112.0), rect);
        let HoverDecision::Defer { seq: seq1, .. } =
            aim.on_category_entered(CategoryId::Games, CategoryId::All)
        else {
            panic!("expected Defer");
        };
        let HoverDecision::Defer { seq: seq2, .. } =
            aim.on_category_entered(CategoryId::Office, CategoryId::All)
        else {
            panic!("expected second Defer");
        };

        assert_eq!(aim.on_dwell_expired(seq1), None);
        assert_eq!(aim.on_dwell_expired(seq2), Some(CategoryId::Office));
    }

    #[test]
    fn entering_results_column_cancels_pending_switch() {
        let mut aim = HoverAim::default();
        let rect = cat_rect();

        aim.on_cursor_moved(Point::new(340.0, 100.0), rect);
        aim.on_cursor_moved(Point::new(360.0, 112.0), rect);
        let HoverDecision::Defer { seq, .. } =
            aim.on_category_entered(CategoryId::Office, CategoryId::All)
        else {
            panic!("expected Defer");
        };

        // Cross right edge (x = 368) into Column 3.
        aim.on_cursor_moved(Point::new(385.0, 120.0), rect);
        assert_eq!(aim.on_dwell_expired(seq), None);
    }
}
