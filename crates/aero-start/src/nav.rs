// SPDX-License-Identifier: GPL-3.0-only
pub const CATEGORY_ROW_H: f32 = 30.0;
pub const RESULT_ROW_H_DESC: f32 = 46.0;
pub const RESULT_ROW_H_COMPACT: f32 = 38.0;
pub const RESULT_ROW_H_COMPACT_LIST: f32 = 24.0;
pub const SCROLL_MARGIN_PX: f32 = 10.0;
pub const PAGE_STEP: isize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)] pub enum FocusColumn { Sidebar, Categories, #[default] Results, PowerRail }
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub struct NavCounts { pub sidebar: usize, pub categories: usize, pub results: usize, pub power_rail: usize }
impl NavCounts { fn len(self, c: FocusColumn) -> usize { match c { FocusColumn::Sidebar => self.sidebar, FocusColumn::Categories => self.categories, FocusColumn::Results => self.results, FocusColumn::PowerRail => self.power_rail } } }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NavState { pub column: FocusColumn, pub sidebar_idx: usize, pub category_idx: usize, pub result_idx: usize, pub power_idx: usize }
fn clamp_i(i: usize, len: usize) -> usize { if len == 0 { 0 } else { i.min(len - 1) } }
impl NavState {
    pub fn reset_for_open(&mut self) { *self = Self::default(); }
    pub fn reset_for_search(&mut self) { self.column = FocusColumn::Results; self.result_idx = 0; }
    pub fn clamp(&mut self, c: NavCounts) { self.sidebar_idx = clamp_i(self.sidebar_idx, c.sidebar); self.category_idx = clamp_i(self.category_idx, c.categories); self.result_idx = clamp_i(self.result_idx, c.results); self.power_idx = clamp_i(self.power_idx, c.power_rail); }
    fn idx_mut(&mut self) -> &mut usize { match self.column { FocusColumn::Sidebar => &mut self.sidebar_idx, FocusColumn::Categories => &mut self.category_idx, FocusColumn::Results => &mut self.result_idx, FocusColumn::PowerRail => &mut self.power_idx } }
    pub fn move_vertical(&mut self, d: isize, wrap: bool, c: NavCounts) {
        self.clamp(c);
        if self.column == FocusColumn::PowerRail { if c.sidebar > 0 { self.column = FocusColumn::Sidebar; self.sidebar_idx = if d < 0 { c.sidebar - 1 } else { 0 }; } return; }
        let len = c.len(self.column);
        if len > 0 { let i = self.idx_mut(); *i = if wrap { (*i as isize + d).rem_euclid(len as isize) as usize } else { (*i as isize + d).clamp(0, len as isize - 1) as usize }; }
    }
    pub fn move_home(&mut self, c: NavCounts) { self.clamp(c); *self.idx_mut() = 0; }
    pub fn move_end(&mut self, c: NavCounts) { self.clamp(c); let l = c.len(self.column); *self.idx_mut() = l.saturating_sub(1); }
    pub fn move_horizontal(&mut self, dir: isize, c: NavCounts, sa: bool) -> bool {
        if sa || dir == 0 { return false; }
        self.clamp(c);
        if self.column == FocusColumn::PowerRail && c.power_rail > 0 {
            if dir > 0 && self.power_idx + 1 < c.power_rail { self.power_idx += 1; return true; }
            if dir < 0 && self.power_idx > 0 { self.power_idx -= 1; return true; }
        }
        const RING: [FocusColumn; 4] = [FocusColumn::Sidebar, FocusColumn::Categories, FocusColumn::Results, FocusColumn::PowerRail];
        let (st, step) = (RING.iter().position(|&x| x == self.column).unwrap_or(2) as isize, if dir > 0 { 1 } else { -1 });
        for o in 1..=4isize {
            let cand = RING[(st + step * o).rem_euclid(4) as usize];
            if c.len(cand) > 0 {
                self.column = cand;
                if cand == FocusColumn::PowerRail { self.power_idx = if dir > 0 { 0 } else { c.power_rail.saturating_sub(1) }; }
                self.clamp(c); return true;
            }
        }
        false
    }
}

pub fn compute_scroll_offset(cy: f32, vp: f32, top: f32, ih: f32, ch: f32) -> Option<f32> {
    if vp <= 0.0 || ch <= vp { return (cy > 0.5).then_some(0.0); }
    let my = (ch - vp).max(0.0);
    let t = if top < cy + SCROLL_MARGIN_PX { (top - SCROLL_MARGIN_PX).clamp(0.0, my) }
        else if top + ih > cy + vp - SCROLL_MARGIN_PX { (top + ih + SCROLL_MARGIN_PX - vp).clamp(0.0, my) } else { return None };
    ((t - cy).abs() > 0.5).then_some(t)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> NavCounts { NavCounts { sidebar: 5, categories: 8, results: 20, power_rail: 6 } }
    #[test] fn vertical_wrap_and_page_clamping_across_columns() {
        let (c, mut n) = (sample(), NavState::default());
        n.move_vertical(-1, true, c); assert_eq!(n.result_idx, 19); n.move_vertical(1, true, c); assert_eq!(n.result_idx, 0);
        n.move_vertical(PAGE_STEP, false, c); assert_eq!(n.result_idx, 8); n.move_vertical(PAGE_STEP * 4, false, c); assert_eq!(n.result_idx, 19);
        n.move_vertical(-PAGE_STEP * 4, false, c); assert_eq!(n.result_idx, 0);
        n.column = FocusColumn::PowerRail; n.move_vertical(-1, true, c); assert_eq!((n.column, n.sidebar_idx), (FocusColumn::Sidebar, 4));
    }
    #[test] fn horizontal_ring_wraps_skips_empty_and_steps_power_rail() {
        let (c, mut n) = (NavCounts { sidebar: 0, categories: 6, results: 10, power_rail: 3 }, NavState { column: FocusColumn::Categories, category_idx: 2, ..Default::default() });
        assert!(n.move_horizontal(1, c, false) && n.column == FocusColumn::Results && n.move_horizontal(1, c, false) && (n.column, n.power_idx) == (FocusColumn::PowerRail, 0));
        assert!(n.move_horizontal(1, c, false) && n.power_idx == 1 && n.move_horizontal(1, c, false) && n.power_idx == 2 && n.move_horizontal(1, c, false) && (n.column, n.category_idx) == (FocusColumn::Categories, 2));
    }
    #[test] fn horizontal_navigation_disabled_during_search() {
        let (c, mut n) = (sample(), NavState::default());
        assert!(!n.move_horizontal(1, c, true) && !n.move_horizontal(-1, c, true) && n.column == FocusColumn::Results);
    }
    #[test] fn compute_scroll_offset_applies_10px_margin_and_skips_visible_items() {
        assert!(compute_scroll_offset(0.0, 300.0, 40.0, 46.0, 920.0).is_none() && (compute_scroll_offset(0.0, 300.0, 320.0, 46.0, 920.0).unwrap() - 76.0).abs() < 0.01 && (compute_scroll_offset(200.0, 300.0, 150.0, 46.0, 920.0).unwrap() - 140.0).abs() < 0.01 && compute_scroll_offset(0.0, 300.0, 40.0, 46.0, 200.0).is_none() && compute_scroll_offset(20.0, 300.0, 40.0, 46.0, 200.0) == Some(0.0));
    }
}
