// SPDX-License-Identifier: GPL-3.0-only
//! Most-recently-used window order and Alt-Tab selection model (pure logic, unit tested).

/// Direction of an Alt-Tab trigger or cycle step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir { Next, Prev }

/// One entry in the switcher row: a window (by stable toplevel identifier) or the right-end Desktop tile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Slot { Window(String), Desktop }

/// Windows ordered most-recently-used first.
#[derive(Debug, Default, Clone)]
pub struct Mru { order: Vec<String> }

impl Mru {
    pub fn order(&self) -> &[String] { &self.order }

    /// Record a toplevel. Newly seen windows go to the front when activated, otherwise to the back.
    /// A window that becomes activated moves to the front.
    pub fn observe(&mut self, id: &str, activated: bool) {
        match self.order.iter().position(|x| x == id) {
            Some(pos) => if activated && pos != 0 { let v = self.order.remove(pos); self.order.insert(0, v); },
            None => if activated { self.order.insert(0, id.to_string()); } else { self.order.push(id.to_string()); },
        }
    }

    pub fn remove(&mut self, id: &str) { self.order.retain(|x| x != id); }
}

/// Switcher contents: MRU windows followed by the Desktop tile.
pub fn slots(order: &[String]) -> Vec<Slot> {
    order.iter().cloned().map(Slot::Window).chain(std::iter::once(Slot::Desktop)).collect()
}

/// Initial selection when the switcher opens. Alt+Tab selects the previously used window (index 1),
/// or the Desktop tile when only one window exists. Alt+Shift+Tab starts on the last slot (Desktop).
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

/// Keep the selection on the same slot after the slot list changed (window closed), clamping to range.
pub fn reselect_after_change(previous: Option<&Slot>, slots: &[Slot], old_index: usize) -> usize {
    if let Some(p) = previous && let Some(i) = slots.iter().position(|s| s == p) { return i; }
    old_index.min(slots.len().saturating_sub(1))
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
    fn mru_removes_closed_windows() {
        let mut m = Mru::default();
        for id in ["a", "b", "c"] { m.observe(id, false); }
        m.remove("b");
        assert_eq!(ids(&m), ["a", "c"]);
        m.remove("zz");
        assert_eq!(ids(&m), ["a", "c"]);
    }

    #[test]
    fn desktop_tile_is_always_at_the_right_end() {
        let s = slots(&["a".into(), "b".into()]);
        assert_eq!(s, vec![Slot::Window("a".into()), Slot::Window("b".into()), Slot::Desktop]);
        assert_eq!(slots(&[]), vec![Slot::Desktop]);
    }

    #[test]
    fn opening_forward_selects_previous_window_and_backward_selects_desktop() {
        let list = slots(&["cur".into(), "prev".into(), "old".into()]);
        let n = list.len();
        assert_eq!(initial_selection(n, Dir::Next), 1);
        assert_eq!(initial_selection(n, Dir::Prev), n - 1);
        assert_eq!(list[n - 1], Slot::Desktop);
        let one = slots(&["only".into()]).len();
        assert_eq!(initial_selection(one, Dir::Next), 1, "single window: forward lands on Desktop");
        assert_eq!(initial_selection(one, Dir::Prev), 1);
        assert_eq!(initial_selection(1, Dir::Next), 0);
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
        let before = slots(&["a".into(), "b".into(), "c".into()]);
        let after = slots(&["a".into(), "c".into()]);
        assert_eq!(reselect_after_change(Some(&before[2]), &after, 2), 1);
        assert_eq!(reselect_after_change(Some(&before[1]), &after, 1), 1, "closed slot falls back to clamped index");
        assert_eq!(reselect_after_change(Some(&Slot::Desktop), &after, 3), 2);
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
