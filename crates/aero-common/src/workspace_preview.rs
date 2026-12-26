// SPDX-License-Identifier: GPL-3.0-only
//! Layout and timing for the Superbar workspace preview popover (collapsed grid or uncollapsed
//! single row). Cards reuse the `aero-tasks` window-preview card proportions at 80 % size, without the
//! header strip: the workspace number and close button overlay the preview frame corners.

/// `aero-tasks` default preview thumbnail (see `aero-tasks/src/thumbnail.rs`).
pub const TASKS_PREVIEW_THUMB_W: f32 = 200.0;
pub const TASKS_PREVIEW_THUMB_H: f32 = 126.0;
const TASKS_HEADER_H: f32 = 20.0;
const TASKS_HEADER_SPACING: f32 = 5.0;
const TASKS_CARD_PAD: f32 = 5.0;
const TASKS_FRAME_BORDER: f32 = 1.0;
/// Workspace preview cards are 20 % smaller than the `aero-tasks` window preview cards.
pub const WORKSPACE_PREVIEW_SCALE: f32 = 0.80;
/// Hover dwell before the popover opens: collapsed icon vs. uncollapsed tile strip.
pub const COLLAPSED_HOVER_OPEN_MS: u64 = 200;
pub const UNCOLLAPSED_HOVER_OPEN_MS: u64 = 250;
/// Grace period after the pointer leaves the applet and the popover before it closes.
pub const POPOVER_CLOSE_GRACE_MS: u64 = 300;

/// `aero-tasks` preview card size (width, height) at its default thumbnail size.
pub fn tasks_preview_card_size() -> (f32, f32) {
    (TASKS_PREVIEW_THUMB_W + 2.0 * TASKS_FRAME_BORDER + 2.0 * TASKS_CARD_PAD,
     TASKS_HEADER_H + TASKS_HEADER_SPACING + TASKS_PREVIEW_THUMB_H + 2.0 * TASKS_FRAME_BORDER + 2.0 * TASKS_CARD_PAD)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorkspacePopoverLayout {
    pub cols: usize,
    pub rows: usize,
    pub card_w: f32,
    pub card_h: f32,
    pub thumb_w: f32,
    pub thumb_h: f32,
    pub gap: f32,
    pub pad: f32,
    pub popup_w: f32,
    pub popup_h: f32,
}

/// Grid columns for `count` workspaces: 1 for one, 2 for 2-4, 3 for 5-9, 4 for 10+.
pub fn grid_columns(count: usize) -> usize {
    match count { 0 | 1 => 1, 2..=4 => 2, 5..=9 => 3, _ => 4 }
}

/// Hover dwell before opening the preview popover for the current mode.
pub fn hover_open_delay_ms(collapsed: bool) -> u64 { if collapsed { COLLAPSED_HOVER_OPEN_MS } else { UNCOLLAPSED_HOVER_OPEN_MS } }

/// Layout of `count` workspace preview cards: a grid when `collapsed` (Hide Inactive), otherwise one row.
pub fn workspace_popover_layout(count: usize, collapsed: bool) -> WorkspacePopoverLayout {
    let count = count.max(1);
    let cols = if collapsed { grid_columns(count) } else { count };
    let rows = count.div_ceil(cols);
    let k = WORKSPACE_PREVIEW_SCALE;
    let (tw, th) = tasks_preview_card_size();
    let (card_w, card_h) = ((tw * k).round(), (th * k).round());
    let thumb_w = card_w - 2.0 * ((TASKS_FRAME_BORDER + TASKS_CARD_PAD) * k).round();
    // No header bar: the preview frame fills the whole card inside the padding and border.
    let thumb_h = card_h - 2.0 * ((TASKS_FRAME_BORDER + TASKS_CARD_PAD) * k).round();
    let gap = (TASKS_PREVIEW_THUMB_W * 0.075 * k).round().max(6.0);
    let pad = (TASKS_PREVIEW_THUMB_W * 0.08 * k).round().max(6.0);
    let popup_w = 2.0 * pad + cols as f32 * card_w + (cols as f32 - 1.0) * gap;
    let popup_h = 2.0 * pad + rows as f32 * card_h + (rows as f32 - 1.0) * gap;
    WorkspacePopoverLayout { cols, rows, card_w, card_h, thumb_w, thumb_h, gap, pad, popup_w, popup_h }
}

/// Right-click submenu label for a "workspaces visible" count choice (`0` follows the compositor).
pub fn visible_count_label(n: u32) -> String { format!("{n} visible") }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grid_columns_follow_workspace_count() {
        assert_eq!([1, 2, 4, 5, 6, 9, 10, 16].map(grid_columns), [1, 2, 2, 3, 3, 3, 4, 4]);
    }
    #[test]
    fn collapsed_grid_of_six_is_three_by_two_and_uncollapsed_is_one_row() {
        let g = workspace_popover_layout(6, true);
        assert_eq!((g.cols, g.rows), (3, 2));
        let r = workspace_popover_layout(6, false);
        assert_eq!((r.cols, r.rows), (6, 1));
        assert!(r.popup_w > g.popup_w && g.popup_h > r.popup_h);
        let four = workspace_popover_layout(4, true);
        assert_eq!((four.cols, four.rows), (2, 2));
    }
    #[test]
    fn cards_are_twenty_percent_smaller_than_tasks_preview_cards() {
        let (tw, th) = tasks_preview_card_size();
        let l = workspace_popover_layout(3, true);
        assert!((l.card_w / tw - 0.8).abs() < 0.01, "{} vs {tw}", l.card_w);
        assert!((l.card_h / th - 0.8).abs() < 0.01, "{} vs {th}", l.card_h);
        assert!(l.thumb_w < l.card_w && l.thumb_h < l.card_h);
        // Without the header strip the frame fills the card vertically, same inset as horizontally.
        assert!((l.card_w - l.thumb_w - (l.card_h - l.thumb_h)).abs() < 0.01);
    }
    #[test]
    fn visible_count_labels_read_x_visible() {
        assert_eq!([0, 2, 4, 8].map(visible_count_label), ["0 visible", "2 visible", "4 visible", "8 visible"]);
    }
    #[test]
    fn hover_open_delays_are_200ms_collapsed_and_250ms_uncollapsed() {
        assert_eq!((hover_open_delay_ms(true), hover_open_delay_ms(false)), (200, 250));
    }
}
