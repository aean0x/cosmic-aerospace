// SPDX-License-Identifier: GPL-3.0-only
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::time::{Duration, Instant};

use crate::config::{urgent_flash_intensity, urgent_flash_is_animating};

/// Correlation window between a workspace transitioning to `State::Urgent`
/// and a toplevel being newly added or updating its title/non-focus state.
pub const URGENCY_ATTRIBUTION_WINDOW_MS: u64 = 1_500;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WindowStateFlags {
    pub active: bool,
    pub minimized: bool,
    pub maximized: bool,
    pub fullscreen: bool,
    pub sticky: bool,
}

impl WindowStateFlags {
    fn non_active_bits(self) -> (bool, bool, bool, bool) {
        (self.minimized, self.maximized, self.fullscreen, self.sticky)
    }
}

#[derive(Debug, Clone)]
pub struct WindowObservation<W> {
    pub title: String,
    pub flags: WindowStateFlags,
    pub workspaces: HashSet<W>,
}

#[derive(Debug, Clone)]
struct WindowSnapshot<W> {
    title: String,
    flags: WindowStateFlags,
    workspaces: HashSet<W>,
    /// Timestamp of the last attention-correlated change while inactive
    /// (newly added window, title change, non-focus state change, or entering a workspace).
    last_attention_signal: Option<Instant>,
}

#[derive(Debug, Clone)]
struct WorkspaceUrgentEpisode<H> {
    id: u64,
    /// `Some(t)` when the workspace transitioned to urgent after initial sync;
    /// `None` if it was already flagged urgent during startup enumeration.
    started_at: Option<Instant>,
    /// Toplevel handles already focused/cleared during this episode.
    dismissed: HashSet<H>,
}

#[derive(Debug, Clone)]
struct UrgentEntry<W> {
    started_at: Instant,
    workspace: W,
    episode_id: u64,
}

/// Per-toplevel urgency tracker that correlates workspace-level `ext_workspace::State::Urgent`
/// transitions with specific toplevels rather than marking every window on a workspace.
#[derive(Debug, Clone)]
pub struct UrgencyTracker<W, H> {
    urgent_workspaces: HashMap<W, WorkspaceUrgentEpisode<H>>,
    active_urgent: HashMap<H, UrgentEntry<W>>,
    known_windows: HashMap<H, WindowSnapshot<W>>,
    next_episode_id: u64,
}

impl<W, H> Default for UrgencyTracker<W, H> {
    fn default() -> Self {
        Self {
            urgent_workspaces: HashMap::new(),
            active_urgent: HashMap::new(),
            known_windows: HashMap::new(),
            next_episode_id: 1,
        }
    }
}

impl<W: Eq + Hash + Clone, H: Eq + Hash + Clone> UrgencyTracker<W, H> {
    fn within_window(now: Instant, then: Instant) -> bool {
        now.saturating_duration_since(then) <= Duration::from_millis(URGENCY_ATTRIBUTION_WINDOW_MS)
    }

    pub fn on_workspaces_updated(&mut self, urgent_ws: &HashSet<W>, initial_sync_done: bool, now: Instant) {
        // 1. Clear workspaces whose urgent flag was cleared by the compositor,
        //    and clear any toplevel urgency attributed to those workspaces.
        self.urgent_workspaces.retain(|w, _| urgent_ws.contains(w));
        self.active_urgent.retain(|_, entry| self.urgent_workspaces.contains_key(&entry.workspace));

        // 2. Start a new episode only for workspaces newly entering `urgent_ws`.
        for w in urgent_ws {
            if self.urgent_workspaces.contains_key(w) {
                continue;
            }
            let episode_id = self.next_episode_id;
            self.next_episode_id = self.next_episode_id.wrapping_add(1);
            let started_at = initial_sync_done.then_some(now);
            self.urgent_workspaces.insert(
                w.clone(),
                WorkspaceUrgentEpisode { id: episode_id, started_at, dismissed: HashSet::new() },
            );
            if !initial_sync_done {
                continue;
            }
            // Attribute to inactive window(s) on this workspace that just had a plausible
            // attention-correlated event (newly added or title/non-focus state change).
            let mut attributed = Vec::new();
            for (h, snap) in &self.known_windows {
                if !snap.flags.active
                    && snap.workspaces.contains(w)
                    && snap.last_attention_signal.is_some_and(|ts| Self::within_window(now, ts))
                {
                    attributed.push(h.clone());
                }
            }
            for h in attributed {
                if let Some(snap) = self.known_windows.get_mut(&h) {
                    snap.last_attention_signal = None;
                }
                self.active_urgent.insert(
                    h,
                    UrgentEntry { started_at: now, workspace: w.clone(), episode_id },
                );
            }
        }
    }

    pub fn on_window_upsert(&mut self, handle: H, obs: WindowObservation<W>, initial_sync_done: bool, now: Instant) {
        if obs.flags.active {
            // Focused/activated: reliably clear urgency and dismiss for all currently
            // urgent episodes covering this window's workspaces so focus loss later
            // cannot re-mark it from the same episode.
            if let Some(entry) = self.active_urgent.remove(&handle)
                && let Some(ep) = self.urgent_workspaces.get_mut(&entry.workspace)
                && ep.id == entry.episode_id
            {
                ep.dismissed.insert(handle.clone());
            }
            for w in &obs.workspaces {
                if let Some(ep) = self.urgent_workspaces.get_mut(w) {
                    ep.dismissed.insert(handle.clone());
                }
            }
            self.known_windows.insert(
                handle,
                WindowSnapshot {
                    title: obs.title,
                    flags: obs.flags,
                    workspaces: obs.workspaces,
                    last_attention_signal: None,
                },
            );
            return;
        }

        // If this window was urgent for a workspace it is no longer on, drop that stale entry.
        if let Some(entry) = self.active_urgent.get(&handle)
            && !obs.workspaces.contains(&entry.workspace)
        {
            self.active_urgent.remove(&handle);
        }

        let is_attention_signal = if !initial_sync_done {
            false
        } else {
            match self.known_windows.get(&handle) {
                None => true, // Newly added inactive toplevel after startup.
                Some(prev) => {
                    prev.title != obs.title
                        || prev.flags.non_active_bits() != obs.flags.non_active_bits()
                        || obs.workspaces.iter().any(|w| !prev.workspaces.contains(w))
                }
            }
        };

        let mut next_signal = if is_attention_signal { Some(now) } else {
            self.known_windows
                .get(&handle)
                .and_then(|p| p.last_attention_signal)
                .filter(|&ts| Self::within_window(now, ts))
        };

        if is_attention_signal {
            // Check if any workspace this window is on just became urgent (same attribution window)
            // and this handle has not already been dismissed during that episode.
            let matching_ep = obs.workspaces.iter().find_map(|w| {
                let ep = self.urgent_workspaces.get(w)?;
                let started = ep.started_at?;
                (!ep.dismissed.contains(&handle) && Self::within_window(now, started))
                    .then(|| (w.clone(), ep.id))
            });
            if let Some((w, episode_id)) = matching_ep {
                self.active_urgent
                    .entry(handle.clone())
                    .or_insert(UrgentEntry { started_at: now, workspace: w, episode_id });
                next_signal = None;
            }
        }

        self.known_windows.insert(
            handle,
            WindowSnapshot {
                title: obs.title,
                flags: obs.flags,
                workspaces: obs.workspaces,
                last_attention_signal: next_signal,
            },
        );
    }

    pub fn on_window_removed(&mut self, handle: &H) {
        self.active_urgent.remove(handle);
        self.known_windows.remove(handle);
        for ep in self.urgent_workspaces.values_mut() {
            ep.dismissed.remove(handle);
        }
    }

    #[cfg(test)]
    pub fn is_window_urgent(&self, handle: &H) -> bool {
        self.active_urgent.contains_key(handle)
    }

    pub fn window_urgent_intensity(&self, handle: &H, now: Instant) -> f32 {
        self.active_urgent.get(handle).map_or(0.0, |entry| {
            urgent_flash_intensity(now.saturating_duration_since(entry.started_at).as_millis() as u64)
        })
    }

    pub fn group_urgent_intensity<'a>(&self, handles: impl IntoIterator<Item = &'a H>, now: Instant) -> f32
    where
        H: 'a,
    {
        handles
            .into_iter()
            .map(|h| self.window_urgent_intensity(h, now))
            .fold(0.0_f32, f32::max)
    }

    pub fn any_animating(&self, now: Instant) -> bool {
        self.active_urgent.values().any(|entry| {
            urgent_flash_is_animating(now.saturating_duration_since(entry.started_at).as_millis() as u64)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{URGENT_FLASH_DURATION_MS, URGENT_STEADY_INTENSITY};

    fn ws(ids: &[u32]) -> HashSet<u32> {
        ids.iter().copied().collect()
    }

    fn obs(title: &str, active: bool, workspaces: &[u32]) -> WindowObservation<u32> {
        WindowObservation {
            title: title.to_string(),
            flags: WindowStateFlags { active, ..Default::default() },
            workspaces: ws(workspaces),
        }
    }

    #[test]
    fn regression_one_app_triggering_workspace_urgency_does_not_mark_unrelated_tasks_and_focus_clears_permanently() {
        let mut tr: UrgencyTracker<u32, u32> = UrgencyTracker::default();
        let t0 = Instant::now();

        // Startup enumeration: Terminal (1, active), Browser (2, inactive), Files (3, inactive) on ws 10.
        tr.on_window_upsert(1, obs("Terminal", true, &[10]), false, t0);
        tr.on_window_upsert(2, obs("Firefox", false, &[10]), false, t0);
        tr.on_window_upsert(3, obs("Files", false, &[10]), false, t0);
        tr.on_workspaces_updated(&ws(&[]), false, t0);

        // User launches ISO Image Writer (handle 4): arrives inactive, then compositor flags ws 10 urgent.
        let t1 = t0 + Duration::from_secs(5);
        tr.on_window_upsert(4, obs("ISO Image Writer", false, &[10]), true, t1);
        let t2 = t1 + Duration::from_millis(25);
        tr.on_workspaces_updated(&ws(&[10]), true, t2);

        // ONLY ISO Image Writer is urgent; unrelated windows 1, 2, 3 must stay non-urgent.
        assert!(tr.is_window_urgent(&4));
        assert!(!tr.is_window_urgent(&1));
        assert!(!tr.is_window_urgent(&2));
        assert!(!tr.is_window_urgent(&3));

        // User focuses ISO Image Writer (ws 10 remains urgent in cosmic-comp!).
        let t3 = t2 + Duration::from_millis(300);
        tr.on_window_upsert(1, obs("Terminal", false, &[10]), true, t3);
        tr.on_window_upsert(4, obs("ISO Image Writer", true, &[10]), true, t3);
        assert!(!tr.is_window_urgent(&4));
        assert!(!tr.is_window_urgent(&1));

        // User navigates away back to Terminal while ws 10 STILL has State::Urgent set.
        // ISO Image Writer MUST NOT revert back to orange, and unrelated tasks must stay clean.
        let t4 = t3 + Duration::from_millis(300);
        tr.on_window_upsert(4, obs("ISO Image Writer", false, &[10]), true, t4);
        tr.on_window_upsert(1, obs("Terminal", true, &[10]), true, t4);
        tr.on_workspaces_updated(&ws(&[10]), true, t4);
        assert!(!tr.is_window_urgent(&4));
        assert!(!tr.is_window_urgent(&1));
        assert!(!tr.is_window_urgent(&2));
        assert!(!tr.is_window_urgent(&3));
    }

    #[test]
    fn workspace_urgent_arriving_before_new_toplevel_attributes_only_the_new_window() {
        let mut tr: UrgencyTracker<u32, u32> = UrgencyTracker::default();
        let t0 = Instant::now();

        tr.on_window_upsert(1, obs("Terminal", true, &[10]), false, t0);
        tr.on_window_upsert(2, obs("Firefox", false, &[10]), false, t0);
        tr.on_workspaces_updated(&ws(&[]), false, t0);

        // Compositor emits workspace urgent first; no unchanged window should be marked.
        let t1 = t0 + Duration::from_secs(3);
        tr.on_workspaces_updated(&ws(&[10]), true, t1);
        assert!(!tr.is_window_urgent(&1));
        assert!(!tr.is_window_urgent(&2));

        // 40 ms later, the new inactive window arrives and is attributed.
        let t2 = t1 + Duration::from_millis(40);
        tr.on_window_upsert(5, obs("ISO Image Writer", false, &[10]), true, t2);
        assert!(tr.is_window_urgent(&5));
        assert!(!tr.is_window_urgent(&1));
        assert!(!tr.is_window_urgent(&2));
    }

    #[test]
    fn title_change_on_inactive_window_attributes_only_that_toplevel_not_siblings() {
        let mut tr: UrgencyTracker<u32, u32> = UrgencyTracker::default();
        let t0 = Instant::now();

        // Two windows of the same app (or empty app_id), handles 10 and 11, plus active window 1.
        tr.on_window_upsert(1, obs("Editor", true, &[1]), false, t0);
        tr.on_window_upsert(10, obs("Chat - General", false, &[1]), false, t0);
        tr.on_window_upsert(11, obs("Chat - Random", false, &[1]), false, t0);
        tr.on_workspaces_updated(&ws(&[]), false, t0);

        let t1 = t0 + Duration::from_secs(4);
        tr.on_window_upsert(10, obs("(1) Chat - General", false, &[1]), true, t1);
        tr.on_workspaces_updated(&ws(&[1]), true, t1 + Duration::from_millis(20));

        assert!(tr.is_window_urgent(&10));
        assert!(!tr.is_window_urgent(&11));
        assert!(!tr.is_window_urgent(&1));
        // Group intensity checks own windows only.
        assert!(tr.group_urgent_intensity(&[10, 11], t1 + Duration::from_millis(420)) > 0.5);
        assert_eq!(tr.group_urgent_intensity(&[11], t1 + Duration::from_millis(420)), 0.0);
    }

    #[test]
    fn clears_on_compositor_workspace_clear_and_allows_new_episode_later() {
        let mut tr: UrgencyTracker<u32, u32> = UrgencyTracker::default();
        let t0 = Instant::now();

        tr.on_window_upsert(1, obs("Editor", true, &[1]), false, t0);
        tr.on_window_upsert(2, obs("Chat", false, &[1]), false, t0);
        tr.on_workspaces_updated(&ws(&[]), false, t0);

        // Episode 1.
        let t1 = t0 + Duration::from_secs(2);
        tr.on_window_upsert(2, obs("(1) Chat", false, &[1]), true, t1);
        tr.on_workspaces_updated(&ws(&[1]), true, t1 + Duration::from_millis(10));
        assert!(tr.is_window_urgent(&2));

        // Compositor clears workspace urgent -> urgency clears immediately.
        let t2 = t1 + Duration::from_secs(1);
        tr.on_workspaces_updated(&ws(&[]), true, t2);
        assert!(!tr.is_window_urgent(&2));
        assert!(!tr.any_animating(t2));

        // Episode 2: workspace becomes urgent again with a new attention event -> marks again.
        let t3 = t2 + Duration::from_secs(5);
        tr.on_window_upsert(2, obs("(2) Chat", false, &[1]), true, t3);
        tr.on_workspaces_updated(&ws(&[1]), true, t3 + Duration::from_millis(10));
        assert!(tr.is_window_urgent(&2));
    }

    #[test]
    fn clears_on_close_and_preserves_flash_timing() {
        let mut tr: UrgencyTracker<u32, u32> = UrgencyTracker::default();
        let t0 = Instant::now();

        tr.on_window_upsert(1, obs("Editor", true, &[1]), false, t0);
        tr.on_workspaces_updated(&ws(&[]), false, t0);

        let t1 = t0 + Duration::from_secs(2);
        tr.on_window_upsert(7, obs("Dialog", false, &[1]), true, t1);
        tr.on_workspaces_updated(&ws(&[1]), true, t1 + Duration::from_millis(5));

        let t_flash = t1 + Duration::from_millis(5);
        assert!(tr.any_animating(t_flash));
        assert!(tr.window_urgent_intensity(&7, t_flash + Duration::from_millis(400)) > 0.95);

        // After flash cycles finish, animation subscription stops while steady orange persists.
        let t_steady = t_flash + Duration::from_millis(URGENT_FLASH_DURATION_MS);
        assert!(!tr.any_animating(t_steady));
        assert_eq!(tr.window_urgent_intensity(&7, t_steady), URGENT_STEADY_INTENSITY);

        // Closing the window clears urgency completely.
        tr.on_window_removed(&7);
        assert!(!tr.is_window_urgent(&7));
        assert_eq!(tr.window_urgent_intensity(&7, t_steady), 0.0);
    }

    #[test]
    fn startup_urgent_workspace_does_not_mark_existing_or_later_windows() {
        let mut tr: UrgencyTracker<u32, u32> = UrgencyTracker::default();
        let t0 = Instant::now();

        tr.on_window_upsert(1, obs("Existing", false, &[1]), false, t0);
        tr.on_workspaces_updated(&ws(&[1]), false, t0);
        assert!(!tr.is_window_urgent(&1));

        // Even a new inactive window arriving right after startup does not inherit the pre-startup flag.
        let t1 = t0 + Duration::from_millis(100);
        tr.on_window_upsert(2, obs("Later", false, &[1]), true, t1);
        assert!(!tr.is_window_urgent(&2));
    }
}
