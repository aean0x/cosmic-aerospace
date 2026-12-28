// SPDX-License-Identifier: GPL-3.0-only
//! Most-recently-used window order and Alt-Tab selection model (pure logic, unit tested).

/// Direction of an Alt-Tab trigger or cycle step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir { Next, Prev }


/// Windows ordered most-recently-used first.
#[derive(Debug, Default, Clone)]
pub struct Mru { order: Vec<String> }

impl Mru {
    pub fn order(&self) -> &[String] { &self.order }

    /// Record a toplevel. Newly seen windows go to the front when activated, otherwise to the back.
    /// A window that becomes activated moves to the front.
    pub fn observe(&mut self, id: &str, activated: bool) {
        match self.order.iter().position(|x| x == id) {
            Some(_) => if activated { self.promote(id); },
            None => if activated { self.order.insert(0, id.to_string()); } else { self.order.push(id.to_string()); },
        }
    }

    /// Move a window to the front of the focus history. Newly seen windows are inserted at the front.
    pub fn promote(&mut self, id: &str) {
        if let Some(pos) = self.order.iter().position(|x| x == id) {
            if pos != 0 { let v = self.order.remove(pos); self.order.insert(0, v); }
        } else {
            self.order.insert(0, id.to_string());
        }
    }

    pub fn remove(&mut self, id: &str) { self.order.retain(|x| x != id); }
}

/// Initial selection when the switcher opens. Alt+Tab selects the previously used window (index 1),
/// or the only window when just one exists. Alt+Shift+Tab starts on the least recently used window.
pub fn initial_selection(len: usize, dir: Dir) -> usize {
    if len <= 1 { return 0; }
    match dir { Dir::Next => 1, Dir::Prev => len - 1 }
}

/// Step the selection with wrap-around.
pub fn cycle(selected: usize, len: usize, dir: Dir) -> usize {
    if len == 0 { return 0; }
    let step = match dir { Dir::Next => 1, Dir::Prev => -1 };
    (selected.min(len - 1) as i32 + step).rem_euclid(len as i32) as usize
}

/// Keep the selection on the same window after the window list changed (window closed), clamping to range.
pub fn reselect_after_change(previous: Option<&String>, windows: &[String], old_index: usize) -> usize {
    if let Some(p) = previous && let Some(i) = windows.iter().position(|s| s == p) { return i; }
    old_index.min(windows.len().saturating_sub(1))
}

/// Split `n` tiles into rows of at most `per_row`, balancing rows so the last row is not a lone tile
/// when it can be avoided (e.g. 8 tiles -> 4 + 4).
pub fn row_lengths(n: usize, per_row: usize) -> Vec<usize> {
    if n == 0 { return Vec::new(); }
    let per_row = per_row.max(1);
    let rows = n.div_ceil(per_row);
    let base = n / rows;
    let extra = n % rows;
    (0..rows).map(|r| base + usize::from(r < extra)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(m: &Mru) -> Vec<&str> { m.order().iter().map(String::as_str).collect() }

    #[test]
    fn mru_promotes_newly_activated_windows_to_front() {
        let mut m = Mru::default();
        m.observe("a", false);
        m.observe("b", false);
        m.observe("c", true);
        assert_eq!(ids(&m), ["c", "a", "b"]);
        m.observe("a", true);
        assert_eq!(ids(&m), ["a", "c", "b"]);
        m.observe("a", true);
        assert_eq!(ids(&m), ["a", "c", "b"], "repeat activation keeps order");
        m.observe("b", false);
        assert_eq!(ids(&m), ["a", "c", "b"], "inactive updates do not reorder");
    }

    #[test]
    fn alt_tab_toggles_the_two_most_recent_windows() {
        let mut m = Mru::default();
        m.observe("a", true);
        m.observe("b", false);
        assert_eq!(ids(&m), ["a", "b"]);
        // Alt+Tab selects the second window; committing promotes it to the front.
        let picked = m.order()[initial_selection(m.order().len(), Dir::Next)].clone();
        assert_eq!(picked, "b");
        m.promote(&picked);
        assert_eq!(ids(&m), ["b", "a"]);
        // The next Alt+Tab selects the first window, so repeated taps toggle.
        let picked = m.order()[initial_selection(m.order().len(), Dir::Next)].clone();
        assert_eq!(picked, "a");
        m.promote(&picked);
        assert_eq!(ids(&m), ["a", "b"]);
    }

    #[test]
    fn promoting_the_third_window_moves_it_to_front_and_keeps_history() {
        let mut m = Mru::default();
        for id in ["a", "b", "c"] { m.observe(id, id == "a"); }
        m.promote("c");
        assert_eq!(ids(&m), ["c", "a", "b"]);
        m.promote("c");
        assert_eq!(ids(&m), ["c", "a", "b"], "promoting the front window is a no-op");
        m.promote("new");
        assert_eq!(ids(&m), ["new", "c", "a", "b"], "an unknown window enters at the front");
    }

    #[test]
    fn mru_removes_closed_windows() {
        let mut m = Mru::default();
        for id in ["a", "b", "c"] { m.observe(id, false); }
        m.remove("b");
        assert_eq!(ids(&m), ["a", "c"]);
        m.remove("zz");
        assert_eq!(ids(&m), ["a", "c"]);
    }

    #[test]
    fn switcher_lists_only_real_windows() {
        let mut m = Mru::default();
        for id in ["a", "b"] { m.observe(id, false); }
        assert_eq!(ids(&m), ["a", "b"]);
        assert!(Mru::default().order().is_empty(), "no windows means nothing to show");
    }

    #[test]
    fn opening_forward_selects_previous_window_and_backward_selects_least_recent() {
        let n = 3;
        assert_eq!(initial_selection(n, Dir::Next), 1);
        assert_eq!(initial_selection(n, Dir::Prev), n - 1);
        assert_eq!(initial_selection(1, Dir::Next), 0, "single window: forward stays on it");
        assert_eq!(initial_selection(1, Dir::Prev), 0);
        assert_eq!(initial_selection(0, Dir::Next), 0);
    }

    #[test]
    fn cycling_wraps_around_in_both_directions() {
        assert_eq!(cycle(0, 4, Dir::Next), 1);
        assert_eq!(cycle(3, 4, Dir::Next), 0);
        assert_eq!(cycle(0, 4, Dir::Prev), 3);
        assert_eq!(cycle(2, 4, Dir::Prev), 1);
        assert_eq!(cycle(0, 0, Dir::Next), 0);
        assert_eq!(cycle(0, 1, Dir::Prev), 0);
    }

    #[test]
    fn selection_follows_its_slot_when_a_window_closes() {
        let before: Vec<String> = ["a", "b", "c"].iter().map(|s| s.to_string()).collect();
        let after: Vec<String> = ["a", "c"].iter().map(|s| s.to_string()).collect();
        assert_eq!(reselect_after_change(Some(&before[2]), &after, 2), 1);
        assert_eq!(reselect_after_change(Some(&before[1]), &after, 1), 1, "closed window falls back to clamped index");
        assert_eq!(reselect_after_change(Some(&before[0]), &after, 0), 0);
    }

    #[test]
    fn rows_wrap_after_seven_tiles_and_balance() {
        assert_eq!(row_lengths(0, 7), Vec::<usize>::new());
        assert_eq!(row_lengths(5, 7), vec![5]);
        assert_eq!(row_lengths(7, 7), vec![7]);
        assert_eq!(row_lengths(8, 7), vec![4, 4]);
        assert_eq!(row_lengths(9, 7), vec![5, 4]);
        assert_eq!(row_lengths(15, 7), vec![5, 5, 5]);
    }
}
