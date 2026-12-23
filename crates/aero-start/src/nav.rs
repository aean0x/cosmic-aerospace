// SPDX-License-Identifier: GPL-3.0-only

pub const CATEGORY_ROW_H: f32 = 30.0;
pub const RESULT_ROW_H_DESC: f32 = 46.0;
pub const RESULT_ROW_H_COMPACT: f32 = 38.0;
/// Right-column row height in "Compact list" mode (small icons, title only).
pub const RESULT_ROW_H_COMPACT_LIST: f32 = 24.0;
pub const SCROLL_MARGIN_PX: f32 = 10.0;
pub const PAGE_STEP: isize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FocusColumn {
    Sidebar,
    Categories,
    #[default]
    Results,
    PowerRail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NavCounts {
    pub sidebar: usize,
    pub categories: usize,
    pub results: usize,
    pub power_rail: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NavState {
    pub column: FocusColumn,
    pub sidebar_idx: usize,
    pub category_idx: usize,
    pub result_idx: usize,
    pub power_idx: usize,
}

impl NavState {
    pub fn reset_for_open(&mut self) {
        self.column = FocusColumn::Results;
        self.sidebar_idx = 0;
        self.category_idx = 0;
        self.result_idx = 0;
        self.power_idx = 0;
    }

    pub fn reset_for_search(&mut self) {
        self.column = FocusColumn::Results;
        self.result_idx = 0;
    }

    pub fn clamp(&mut self, counts: NavCounts) {
        self.sidebar_idx = clamp_index(self.sidebar_idx, counts.sidebar);
        self.category_idx = clamp_index(self.category_idx, counts.categories);
        self.result_idx = clamp_index(self.result_idx, counts.results);
        self.power_idx = clamp_index(self.power_idx, counts.power_rail);
    }

    /// Moves vertically within the focused column.
    /// - `wrap == true`: ArrowUp/ArrowDown wrap cleanly around the column boundaries.
    /// - `wrap == false`: PageUp/PageDown clamp to `[0, len - 1]`.
    /// - From `PowerRail`: `Up` enters bottom of `Sidebar`, `Down` enters top of `Sidebar`.
    pub fn move_vertical(&mut self, delta: isize, wrap: bool, counts: NavCounts) {
        self.clamp(counts);
        match self.column {
            FocusColumn::PowerRail => {
                if counts.sidebar > 0 {
                    self.column = FocusColumn::Sidebar;
                    self.sidebar_idx = if delta < 0 { counts.sidebar - 1 } else { 0 };
                }
            }
            FocusColumn::Sidebar => {
                self.sidebar_idx = step_index(self.sidebar_idx, counts.sidebar, delta, wrap);
            }
            FocusColumn::Categories => {
                self.category_idx = step_index(self.category_idx, counts.categories, delta, wrap);
            }
            FocusColumn::Results => {
                self.result_idx = step_index(self.result_idx, counts.results, delta, wrap);
            }
        }
    }

    pub fn move_home(&mut self, counts: NavCounts) {
        self.clamp(counts);
        match self.column {
            FocusColumn::Sidebar => self.sidebar_idx = 0,
            FocusColumn::Categories => self.category_idx = 0,
            FocusColumn::Results => self.result_idx = 0,
            FocusColumn::PowerRail => self.power_idx = 0,
        }
    }

    pub fn move_end(&mut self, counts: NavCounts) {
        self.clamp(counts);
        match self.column {
            FocusColumn::Sidebar => self.sidebar_idx = counts.sidebar.saturating_sub(1),
            FocusColumn::Categories => self.category_idx = counts.categories.saturating_sub(1),
            FocusColumn::Results => self.result_idx = counts.results.saturating_sub(1),
            FocusColumn::PowerRail => self.power_idx = counts.power_rail.saturating_sub(1),
        }
    }

    /// Moves horizontally across the Cinnamon 4-stop ring:
    /// `Sidebar <-> Categories <-> Results <-> PowerRail <-> Sidebar`.
    /// Disabled during search (`search_active == true`) so Left/Right edit the search input.
    /// Inside `PowerRail`, steps horizontally across buttons before exiting to the neighbor column.
    pub fn move_horizontal(&mut self, dir: isize, counts: NavCounts, search_active: bool) -> bool {
        if search_active || dir == 0 {
            return false;
        }
        self.clamp(counts);

        if self.column == FocusColumn::PowerRail && counts.power_rail > 0 {
            if dir > 0 && self.power_idx + 1 < counts.power_rail {
                self.power_idx += 1;
                return true;
            }
            if dir < 0 && self.power_idx > 0 {
                self.power_idx -= 1;
                return true;
            }
        }

        const RING: [FocusColumn; 4] = [
            FocusColumn::Sidebar,
            FocusColumn::Categories,
            FocusColumn::Results,
            FocusColumn::PowerRail,
        ];
        let start = RING
            .iter()
            .position(|&c| c == self.column)
            .unwrap_or(2);
        let step = if dir > 0 { 1isize } else { -1isize };

        for offset in 1..=RING.len() {
            let idx = (start as isize + step * offset as isize).rem_euclid(RING.len() as isize)
                as usize;
            let cand = RING[idx];
            let cand_len = match cand {
                FocusColumn::Sidebar => counts.sidebar,
                FocusColumn::Categories => counts.categories,
                FocusColumn::Results => counts.results,
                FocusColumn::PowerRail => counts.power_rail,
            };
            if cand_len > 0 {
                self.column = cand;
                if cand == FocusColumn::PowerRail {
                    self.power_idx = if dir > 0 {
                        0
                    } else {
                        counts.power_rail.saturating_sub(1)
                    };
                }
                self.clamp(counts);
                return true;
            }
        }
        false
    }
}

fn clamp_index(idx: usize, len: usize) -> usize {
    if len == 0 { 0 } else { idx.min(len - 1) }
}

fn step_index(idx: usize, len: usize, delta: isize, wrap: bool) -> usize {
    if len == 0 {
        return 0;
    }
    let len_i = len as isize;
    if wrap {
        (idx as isize + delta).rem_euclid(len_i) as usize
    } else {
        (idx as isize + delta).clamp(0, len_i - 1) as usize
    }
}

/// Computes the exact target vertical `AbsoluteOffset` needed to keep `[item_top, item_top + item_h]`
/// visible inside `[current_y, current_y + viewport_h]` with [`SCROLL_MARGIN_PX`] breathing room
/// (matching Cinnamon `_scrollToButton`, `applet.js:2549-2568`).
///
/// Returns `None` when the item is already comfortably visible so scrolling stays calm.
pub fn compute_scroll_offset(
    current_y: f32,
    viewport_h: f32,
    item_top: f32,
    item_h: f32,
    content_h: f32,
) -> Option<f32> {
    if viewport_h <= 0.0 || content_h <= viewport_h {
        return (current_y > 0.5).then_some(0.0);
    }
    let max_y = (content_h - viewport_h).max(0.0);
    let item_bot = item_top + item_h;

    if item_top < current_y + SCROLL_MARGIN_PX {
        let target = (item_top - SCROLL_MARGIN_PX).clamp(0.0, max_y);
        ((target - current_y).abs() > 0.5).then_some(target)
    } else if item_bot > current_y + viewport_h - SCROLL_MARGIN_PX {
        let target = (item_bot + SCROLL_MARGIN_PX - viewport_h).clamp(0.0, max_y);
        ((target - current_y).abs() > 0.5).then_some(target)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_counts() -> NavCounts {
        NavCounts {
            sidebar: 5,
            categories: 8,
            results: 20,
            power_rail: 6,
        }
    }

    #[test]
    fn vertical_wrap_and_page_clamping_across_columns() {
        let counts = sample_counts();
        let mut nav = NavState::default();
        nav.column = FocusColumn::Results;
        nav.result_idx = 0;

        // ArrowUp wraps to bottom
        nav.move_vertical(-1, true, counts);
        assert_eq!(nav.result_idx, 19);

        // ArrowDown wraps back to top
        nav.move_vertical(1, true, counts);
        assert_eq!(nav.result_idx, 0);

        // PageDown / PageUp clamp without wrapping
        nav.move_vertical(PAGE_STEP, false, counts);
        assert_eq!(nav.result_idx, 8);
        nav.move_vertical(PAGE_STEP * 4, false, counts);
        assert_eq!(nav.result_idx, 19);
        nav.move_vertical(-PAGE_STEP * 4, false, counts);
        assert_eq!(nav.result_idx, 0);

        // PowerRail Up jumps into Sidebar bottom
        nav.column = FocusColumn::PowerRail;
        nav.move_vertical(-1, true, counts);
        assert_eq!(nav.column, FocusColumn::Sidebar);
        assert_eq!(nav.sidebar_idx, 4);
    }

    #[test]
    fn horizontal_ring_wraps_skips_empty_and_steps_power_rail() {
        let counts = NavCounts {
            sidebar: 0,
            categories: 6,
            results: 10,
            power_rail: 3,
        };
        let mut nav = NavState::default();
        nav.column = FocusColumn::Categories;
        nav.category_idx = 2;

        assert!(nav.move_horizontal(1, counts, false));
        assert_eq!(nav.column, FocusColumn::Results);

        assert!(nav.move_horizontal(1, counts, false));
        assert_eq!(nav.column, FocusColumn::PowerRail);
        assert_eq!(nav.power_idx, 0);

        // Step across PowerRail buttons before exiting right (skipping empty Sidebar)
        assert!(nav.move_horizontal(1, counts, false));
        assert_eq!(nav.power_idx, 1);
        assert!(nav.move_horizontal(1, counts, false));
        assert_eq!(nav.power_idx, 2);
        assert!(nav.move_horizontal(1, counts, false));
        assert_eq!(nav.column, FocusColumn::Categories);
        assert_eq!(nav.category_idx, 2); // remembered index preserved
    }

    #[test]
    fn horizontal_navigation_disabled_during_search() {
        let counts = sample_counts();
        let mut nav = NavState::default();
        nav.column = FocusColumn::Results;
        assert!(!nav.move_horizontal(1, counts, true));
        assert!(!nav.move_horizontal(-1, counts, true));
        assert_eq!(nav.column, FocusColumn::Results);
    }

    #[test]
    fn compute_scroll_offset_applies_10px_margin_and_skips_visible_items() {
        // Viewport [0..300], item at [40..86] is already comfortably visible -> None
        assert_eq!(compute_scroll_offset(0.0, 300.0, 40.0, 46.0, 920.0), None);

        // Item below viewport [320..366] -> scroll down so bottom sits 10px above viewport end
        let down = compute_scroll_offset(0.0, 300.0, 320.0, 46.0, 920.0).unwrap();
        assert!((down - 76.0).abs() < 0.01);

        // Item above scrolled viewport (current_y = 200, item_top = 150) -> scroll up to 140
        let up = compute_scroll_offset(200.0, 300.0, 150.0, 46.0, 920.0).unwrap();
        assert!((up - 140.0).abs() < 0.01);

        // Content fits inside viewport -> reset to 0 only if scrolled
        assert_eq!(compute_scroll_offset(0.0, 300.0, 40.0, 46.0, 200.0), None);
        assert_eq!(compute_scroll_offset(20.0, 300.0, 40.0, 46.0, 200.0), Some(0.0));
    }
}
