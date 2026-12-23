// SPDX-License-Identifier: GPL-3.0-only

use std::collections::{HashMap, HashSet};
use std::os::fd::{FromRawFd, RawFd};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

use cctk::sctk::registry::{ProvidesRegistryState, RegistryState};
use cctk::sctk::reexports::{calloop, calloop_wayland_source::WaylandSource};
use cctk::toplevel_info::{ToplevelInfoHandler, ToplevelInfoState};
use cctk::toplevel_management::{ToplevelManagerHandler, ToplevelManagerState};
use cctk::wayland_client::{Connection, QueueHandle, WEnum, globals::registry_queue_init};
use cctk::wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1;
use cosmic_protocols::toplevel_info::v1::client::zcosmic_toplevel_handle_v1::{
    self, ZcosmicToplevelHandleV1,
};
use cosmic_protocols::toplevel_management::v1::client::zcosmic_toplevel_manager_v1;
use futures::{SinkExt, channel::mpsc};

/// Compositor settle grace window after issuing a Show Desktop set_minimized batch.
/// During this window, cosmic-comp may transiently transfer State::Activated to the next
/// window in the focus stack before processing its set_minimized request; ignoring those
/// transient activations prevents wiping minimized_by_us before the user's second click.
const MINIMIZE_SETTLE_GRACE: Duration = Duration::from_millis(350);

#[derive(Debug, Clone)]
pub enum ShowDesktopRequest {
    Toggle,
}

#[derive(Debug, Clone)]
pub enum ShowDesktopUpdate {
    Ready(calloop::channel::Sender<ShowDesktopRequest>),
    ShowingDesktop(bool),
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ToggleAction<H> {
    Noop,
    Minimize(Vec<H>),
    Restore(Vec<H>),
}

/// Tracks the exact set of windows minimized by Show Desktop so clicking a second time
/// restores those exact windows (authentic Windows 7 toggle behavior).
#[derive(Debug)]
pub(crate) struct ShowDesktopTracker<H> {
    minimized_by_us: Vec<(String, H)>,
    pending_minimize: HashSet<String>,
    minimized_at: Option<Instant>,
}

impl<H> Default for ShowDesktopTracker<H> {
    fn default() -> Self {
        Self {
            minimized_by_us: Vec::new(),
            pending_minimize: HashSet::new(),
            minimized_at: None,
        }
    }
}

impl<H: Clone> ShowDesktopTracker<H> {
    #[cfg(test)]
    pub fn is_showing_desktop(&self) -> bool {
        !self.minimized_by_us.is_empty()
    }

    pub fn toggle(&mut self, open_windows: Vec<(String, H)>, now: Instant) -> ToggleAction<H> {
        if !self.minimized_by_us.is_empty() {
            let handles = std::mem::take(&mut self.minimized_by_us)
                .into_iter()
                .map(|(_, h)| h)
                .collect();
            self.pending_minimize.clear();
            self.minimized_at = None;
            return ToggleAction::Restore(handles);
        }

        if open_windows.is_empty() {
            return ToggleAction::Noop;
        }

        self.pending_minimize.clear();
        for (id, _) in &open_windows {
            self.pending_minimize.insert(id.clone());
        }
        let handles = open_windows.iter().map(|(_, h)| h.clone()).collect();
        self.minimized_by_us = open_windows;
        self.minimized_at = Some(now);
        ToggleAction::Minimize(handles)
    }

    /// Processes a toplevel state update. Returns true if showing_desktop flipped to false.
    pub fn on_toplevel_updated(
        &mut self,
        id: &str,
        is_minimized: bool,
        is_activated: bool,
        now: Instant,
    ) -> bool {
        if is_minimized {
            self.pending_minimize.remove(id);
            return false;
        }

        if self.minimized_by_us.is_empty() || !is_activated {
            return false;
        }

        // Ignore transient focus handoffs while our minimize batch is still settling.
        if self.pending_minimize.contains(id) {
            return false;
        }
        if self
            .minimized_at
            .is_some_and(|t| now.saturating_duration_since(t) < MINIMIZE_SETTLE_GRACE)
        {
            return false;
        }

        self.minimized_by_us.clear();
        self.pending_minimize.clear();
        self.minimized_at = None;
        true
    }

    /// Processes a newly opened toplevel. If a non-minimized window opens after the minimize
    /// batch settled, abandon the restore list so the next click minimizes the new window.
    pub fn on_toplevel_opened(&mut self, is_minimized: bool, now: Instant) -> bool {
        if is_minimized || self.minimized_by_us.is_empty() {
            return false;
        }
        if self
            .minimized_at
            .is_some_and(|t| now.saturating_duration_since(t) < MINIMIZE_SETTLE_GRACE)
        {
            return false;
        }
        self.minimized_by_us.clear();
        self.pending_minimize.clear();
        self.minimized_at = None;
        true
    }

    /// Removes a closed toplevel from the restore list. Returns true if showing_desktop
    /// became false because no tracked windows remain.
    pub fn on_toplevel_closed(&mut self, id: &str) -> bool {
        let was_active = !self.minimized_by_us.is_empty();
        self.pending_minimize.remove(id);
        self.minimized_by_us.retain(|(wid, _)| wid != id);
        if was_active && self.minimized_by_us.is_empty() {
            self.minimized_at = None;
            true
        } else {
            false
        }
    }
}

struct AppData {
    exit: bool,
    tx: mpsc::Sender<ShowDesktopUpdate>,
    registry_state: RegistryState,
    toplevel_info_state: ToplevelInfoState,
    toplevel_manager_state: ToplevelManagerState,
    tracker: ShowDesktopTracker<ZcosmicToplevelHandleV1>,
    foreign_ids: HashMap<ExtForeignToplevelHandleV1, String>,
}

impl AppData {
    fn toggle_show_desktop(&mut self) {
        let manager = &self.toplevel_manager_state.manager;
        let open_windows: Vec<(String, ZcosmicToplevelHandleV1)> = self
            .toplevel_info_state
            .toplevels()
            .filter(|info| {
                !info
                    .state
                    .contains(&zcosmic_toplevel_handle_v1::State::Minimized)
            })
            .filter_map(|info| {
                info.cosmic_toplevel
                    .clone()
                    .map(|handle| (info.identifier.clone(), handle))
            })
            .collect();

        match self.tracker.toggle(open_windows, Instant::now()) {
            ToggleAction::Noop => {
                let _ = futures::executor::block_on(
                    self.tx.send(ShowDesktopUpdate::ShowingDesktop(false)),
                );
            }
            ToggleAction::Minimize(handles) => {
                for handle in handles {
                    manager.set_minimized(&handle);
                }
                let _ = futures::executor::block_on(
                    self.tx.send(ShowDesktopUpdate::ShowingDesktop(true)),
                );
            }
            ToggleAction::Restore(handles) => {
                for handle in handles {
                    manager.unset_minimized(&handle);
                }
                let _ = futures::executor::block_on(
                    self.tx.send(ShowDesktopUpdate::ShowingDesktop(false)),
                );
            }
        }
    }
}

impl ProvidesRegistryState for AppData {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    cctk::sctk::registry_handlers!();
}

impl ToplevelInfoHandler for AppData {
    fn toplevel_info_state(&mut self) -> &mut ToplevelInfoState {
        &mut self.toplevel_info_state
    }
    fn new_toplevel(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        toplevel: &ExtForeignToplevelHandleV1,
    ) {
        if let Some(info) = self.toplevel_info_state.info(toplevel) {
            self.foreign_ids
                .insert(toplevel.clone(), info.identifier.clone());
            let is_minimized = info
                .state
                .contains(&zcosmic_toplevel_handle_v1::State::Minimized);
            if self
                .tracker
                .on_toplevel_opened(is_minimized, Instant::now())
            {
                let _ = futures::executor::block_on(
                    self.tx.send(ShowDesktopUpdate::ShowingDesktop(false)),
                );
            }
        }
    }
    fn update_toplevel(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        toplevel: &ExtForeignToplevelHandleV1,
    ) {
        if let Some(info) = self.toplevel_info_state.info(toplevel) {
            self.foreign_ids
                .insert(toplevel.clone(), info.identifier.clone());
            let is_minimized = info
                .state
                .contains(&zcosmic_toplevel_handle_v1::State::Minimized);
            let is_activated = info
                .state
                .contains(&zcosmic_toplevel_handle_v1::State::Activated);
            if self.tracker.on_toplevel_updated(
                &info.identifier,
                is_minimized,
                is_activated,
                Instant::now(),
            ) {
                let _ = futures::executor::block_on(
                    self.tx.send(ShowDesktopUpdate::ShowingDesktop(false)),
                );
            }
        }
    }
    fn toplevel_closed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        toplevel: &ExtForeignToplevelHandleV1,
    ) {
        if let Some(id) = self.foreign_ids.remove(toplevel)
            && self.tracker.on_toplevel_closed(&id)
        {
            let _ = futures::executor::block_on(
                self.tx.send(ShowDesktopUpdate::ShowingDesktop(false)),
            );
        }
    }
}

impl ToplevelManagerHandler for AppData {
    fn toplevel_manager_state(&mut self) -> &mut ToplevelManagerState {
        &mut self.toplevel_manager_state
    }
    fn capabilities(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: Vec<WEnum<zcosmic_toplevel_manager_v1::ZcosmicToplelevelManagementCapabilitiesV1>>,
    ) {
    }
}

cctk::sctk::delegate_registry!(AppData);
cctk::delegate_toplevel_info!(AppData);
cctk::delegate_toplevel_manager!(AppData);

pub fn subscription() -> cosmic::iced::Subscription<ShowDesktopUpdate> {
    cosmic::iced::Subscription::run(worker)
}

fn worker() -> impl futures::Stream<Item = ShowDesktopUpdate> {
    cosmic::iced::stream::channel(32, |mut tx: mpsc::Sender<ShowDesktopUpdate>| async move {
        let (calloop_tx, calloop_rx) = calloop::channel::channel();
        let _ = tx.send(ShowDesktopUpdate::Ready(calloop_tx)).await;
        std::thread::spawn(move || run_event_loop(tx, calloop_rx));
        futures::future::pending::<()>().await;
    })
}

fn connect_host_wayland() -> Option<Connection> {
    if let Ok(fd_str) = std::env::var("X_PRIVILEGED_WAYLAND_SOCKET")
        && let Ok(fd) = fd_str.parse::<RawFd>()
    {
        let stream = unsafe { UnixStream::from_raw_fd(fd) };
        if let Ok(conn) = Connection::from_socket(stream) {
            return Some(conn);
        }
    }
    Connection::connect_to_env().ok()
}

fn run_event_loop(
    tx: mpsc::Sender<ShowDesktopUpdate>,
    rx: calloop::channel::Channel<ShowDesktopRequest>,
) {
    let Some(conn) = connect_host_wayland() else {
        tracing::error!("aero-show-desktop: failed to connect to host Wayland display");
        return;
    };
    let Ok((globals, event_queue)) = registry_queue_init(&conn) else {
        tracing::error!("aero-show-desktop: failed to init Wayland registry");
        return;
    };
    let Ok(mut event_loop) = calloop::EventLoop::<AppData>::try_new() else {
        return;
    };
    let qh = event_queue.handle();
    let handle = event_loop.handle();
    if WaylandSource::new(conn.clone(), event_queue)
        .insert(handle.clone())
        .is_err()
    {
        return;
    }

    if handle
        .insert_source(rx, |event, (), state| match event {
            calloop::channel::Event::Msg(ShowDesktopRequest::Toggle) => {
                state.toggle_show_desktop();
            }
            calloop::channel::Event::Closed => {
                state.exit = true;
            }
        })
        .is_err()
    {
        return;
    }

    let registry_state = RegistryState::new(&globals);
    let mut app_data = AppData {
        exit: false,
        tx,
        toplevel_info_state: ToplevelInfoState::new(&registry_state, &qh),
        toplevel_manager_state: ToplevelManagerState::new(&registry_state, &qh),
        registry_state,
        tracker: ShowDesktopTracker::default(),
        foreign_ids: HashMap::new(),
    };

    while !app_data.exit {
        if event_loop.dispatch(None, &mut app_data).is_err() {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_minimizes_then_restores_exact_windows_despite_transient_activations() {
        let mut tracker = ShowDesktopTracker::<u32>::default();
        let t0 = Instant::now();

        let action = tracker.toggle(
            vec![("w1".into(), 1), ("w2".into(), 2), ("w3".into(), 3)],
            t0,
        );
        assert_eq!(action, ToggleAction::Minimize(vec![1, 2, 3]));
        assert!(tracker.is_showing_desktop());

        // Compositor processes w1 minimize and transiently activates w2 before w2 minimizes
        assert!(!tracker.on_toplevel_updated("w1", true, false, t0 + Duration::from_millis(5)));
        assert!(!tracker.on_toplevel_updated("w2", false, true, t0 + Duration::from_millis(10)));
        assert!(!tracker.on_toplevel_updated("w2", true, false, t0 + Duration::from_millis(15)));
        assert!(!tracker.on_toplevel_updated("w3", false, true, t0 + Duration::from_millis(20)));
        assert!(!tracker.on_toplevel_updated("w3", true, false, t0 + Duration::from_millis(25)));
        assert!(tracker.is_showing_desktop());

        // Second click restores those exact 3 windows
        let restore = tracker.toggle(Vec::new(), t0 + Duration::from_millis(500));
        assert_eq!(restore, ToggleAction::Restore(vec![1, 2, 3]));
        assert!(!tracker.is_showing_desktop());
    }

    #[test]
    fn user_activating_window_after_settle_resets_toggle_to_minimize() {
        let mut tracker = ShowDesktopTracker::<u32>::default();
        let t0 = Instant::now();

        assert_eq!(
            tracker.toggle(vec![("w1".into(), 1), ("w2".into(), 2)], t0),
            ToggleAction::Minimize(vec![1, 2])
        );
        assert!(!tracker.on_toplevel_updated("w1", true, false, t0 + Duration::from_millis(10)));
        assert!(!tracker.on_toplevel_updated("w2", true, false, t0 + Duration::from_millis(15)));

        // After settle grace, user manually restores/activates w2
        let cleared = tracker.on_toplevel_updated(
            "w2",
            false,
            true,
            t0 + MINIMIZE_SETTLE_GRACE + Duration::from_millis(50),
        );
        assert!(cleared);
        assert!(!tracker.is_showing_desktop());

        // Next Show Desktop click minimizes the currently open window w2
        let next = tracker.toggle(
            vec![("w2".into(), 2)],
            t0 + MINIMIZE_SETTLE_GRACE + Duration::from_millis(200),
        );
        assert_eq!(next, ToggleAction::Minimize(vec![2]));
    }

    #[test]
    fn closing_tracked_windows_prunes_restore_list() {
        let mut tracker = ShowDesktopTracker::<u32>::default();
        let t0 = Instant::now();

        tracker.toggle(vec![("w1".into(), 1), ("w2".into(), 2)], t0);
        assert!(!tracker.on_toplevel_closed("w1"));
        assert!(tracker.is_showing_desktop());

        // Second click restores only the surviving window w2
        assert_eq!(
            tracker.toggle(Vec::new(), t0 + Duration::from_secs(1)),
            ToggleAction::Restore(vec![2])
        );

        // If all tracked windows close, showing_desktop resets automatically
        tracker.toggle(vec![("w3".into(), 3)], t0 + Duration::from_secs(2));
        assert!(tracker.on_toplevel_closed("w3"));
        assert!(!tracker.is_showing_desktop());
    }
}
