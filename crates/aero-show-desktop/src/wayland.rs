// SPDX-License-Identifier: GPL-3.0-only
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use cctk::sctk::reexports::{calloop, calloop_wayland_source::WaylandSource};
use cctk::sctk::registry::{ProvidesRegistryState, RegistryState};
use cctk::toplevel_info::{ToplevelInfoHandler, ToplevelInfoState};
use cctk::toplevel_management::{ToplevelManagerHandler, ToplevelManagerState};
use cctk::wayland_client::{Connection, QueueHandle, WEnum, globals::registry_queue_init};
use cctk::wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1;
use cosmic_protocols::toplevel_info::v1::client::zcosmic_toplevel_handle_v1::{self, ZcosmicToplevelHandleV1};
use cosmic_protocols::toplevel_management::v1::client::zcosmic_toplevel_manager_v1;
use futures::{SinkExt, channel::mpsc};

const MINIMIZE_SETTLE_GRACE: Duration = Duration::from_millis(350);

#[derive(Debug, Clone)]
pub enum ShowDesktopRequest { Toggle }
#[derive(Debug, Clone)]
pub enum ShowDesktopUpdate { Ready(calloop::channel::Sender<ShowDesktopRequest>), ShowingDesktop(bool) }
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ToggleAction<H> { Noop, Minimize(Vec<H>), Restore(Vec<H>) }

#[derive(Debug)]
pub(crate) struct ShowDesktopTracker<H> { minimized_by_us: Vec<(String, H)>, pending_minimize: HashSet<String>, minimized_at: Option<Instant> }
impl<H> Default for ShowDesktopTracker<H> {
    fn default() -> Self { Self { minimized_by_us: Vec::new(), pending_minimize: HashSet::new(), minimized_at: None } }
}
impl<H: Clone> ShowDesktopTracker<H> {
    #[cfg(test)] pub fn is_showing_desktop(&self) -> bool { !self.minimized_by_us.is_empty() }
    fn in_grace(&self, now: Instant) -> bool { self.minimized_at.is_some_and(|t| now.saturating_duration_since(t) < MINIMIZE_SETTLE_GRACE) }
    fn reset(&mut self) -> bool { self.minimized_by_us.clear(); self.pending_minimize.clear(); self.minimized_at = None; true }
    pub fn toggle(&mut self, open: Vec<(String, H)>, now: Instant) -> ToggleAction<H> {
        if !self.minimized_by_us.is_empty() {
            let hs = std::mem::take(&mut self.minimized_by_us).into_iter().map(|(_, h)| h).collect();
            self.pending_minimize.clear(); self.minimized_at = None;
            return ToggleAction::Restore(hs);
        }
        if open.is_empty() { return ToggleAction::Noop; }
        self.pending_minimize = open.iter().map(|(id, _)| id.clone()).collect();
        let hs = open.iter().map(|(_, h)| h.clone()).collect();
        self.minimized_by_us = open; self.minimized_at = Some(now);
        ToggleAction::Minimize(hs)
    }
    pub fn on_toplevel_updated(&mut self, id: &str, min: bool, act: bool, now: Instant) -> bool {
        if min { self.pending_minimize.remove(id); return false; }
        if self.minimized_by_us.is_empty() || !act || self.pending_minimize.contains(id) || self.in_grace(now) { return false; }
        self.reset()
    }
    pub fn on_toplevel_opened(&mut self, min: bool, now: Instant) -> bool {
        if min || self.minimized_by_us.is_empty() || self.in_grace(now) { false } else { self.reset() }
    }
    pub fn on_toplevel_closed(&mut self, id: &str) -> bool {
        let was = !self.minimized_by_us.is_empty();
        self.pending_minimize.remove(id);
        self.minimized_by_us.retain(|(wid, _)| wid != id);
        if was && self.minimized_by_us.is_empty() { self.minimized_at = None; true } else { false }
    }
}

struct AppData {
    exit: bool, tx: mpsc::Sender<ShowDesktopUpdate>, registry_state: RegistryState,
    toplevel_info_state: ToplevelInfoState, toplevel_manager_state: ToplevelManagerState,
    tracker: ShowDesktopTracker<ZcosmicToplevelHandleV1>, foreign_ids: HashMap<ExtForeignToplevelHandleV1, String>,
}
impl AppData {
    fn emit(&mut self, active: bool) { let _ = futures::executor::block_on(self.tx.send(ShowDesktopUpdate::ShowingDesktop(active))); }
    fn toggle(&mut self) {
        let open: Vec<_> = self.toplevel_info_state.toplevels()
            .filter(|i| !i.state.contains(&zcosmic_toplevel_handle_v1::State::Minimized))
            .filter_map(|i| i.cosmic_toplevel.clone().map(|h| (i.identifier.clone(), h))).collect();
        match self.tracker.toggle(open, Instant::now()) {
            ToggleAction::Noop => self.emit(false),
            ToggleAction::Minimize(hs) => { for h in hs { self.toplevel_manager_state.manager.set_minimized(&h); } self.emit(true); }
            ToggleAction::Restore(hs) => { for h in hs { self.toplevel_manager_state.manager.unset_minimized(&h); } self.emit(false); }
        }
    }
}
impl ProvidesRegistryState for AppData { fn registry(&mut self) -> &mut RegistryState { &mut self.registry_state } cctk::sctk::registry_handlers!(); }
impl ToplevelInfoHandler for AppData {
    fn toplevel_info_state(&mut self) -> &mut ToplevelInfoState { &mut self.toplevel_info_state }
    fn new_toplevel(&mut self, _: &Connection, _: &QueueHandle<Self>, t: &ExtForeignToplevelHandleV1) {
        if let Some(i) = self.toplevel_info_state.info(t) {
            self.foreign_ids.insert(t.clone(), i.identifier.clone());
            if self.tracker.on_toplevel_opened(i.state.contains(&zcosmic_toplevel_handle_v1::State::Minimized), Instant::now()) { self.emit(false); }
        }
    }
    fn update_toplevel(&mut self, _: &Connection, _: &QueueHandle<Self>, t: &ExtForeignToplevelHandleV1) {
        if let Some(i) = self.toplevel_info_state.info(t) {
            self.foreign_ids.insert(t.clone(), i.identifier.clone());
            let (min, act) = (i.state.contains(&zcosmic_toplevel_handle_v1::State::Minimized), i.state.contains(&zcosmic_toplevel_handle_v1::State::Activated));
            if self.tracker.on_toplevel_updated(&i.identifier, min, act, Instant::now()) { self.emit(false); }
        }
    }
    fn toplevel_closed(&mut self, _: &Connection, _: &QueueHandle<Self>, t: &ExtForeignToplevelHandleV1) {
        if let Some(id) = self.foreign_ids.remove(t) && self.tracker.on_toplevel_closed(&id) { self.emit(false); }
    }
}
impl ToplevelManagerHandler for AppData {
    fn toplevel_manager_state(&mut self) -> &mut ToplevelManagerState { &mut self.toplevel_manager_state }
    fn capabilities(&mut self, _: &Connection, _: &QueueHandle<Self>, _: Vec<WEnum<zcosmic_toplevel_manager_v1::ZcosmicToplelevelManagementCapabilitiesV1>>) {}
}
cctk::sctk::delegate_registry!(AppData);
cctk::delegate_toplevel_info!(AppData);
cctk::delegate_toplevel_manager!(AppData);

pub fn subscription() -> cosmic::iced::Subscription<ShowDesktopUpdate> {
    cosmic::iced::Subscription::run(|| {
        cosmic::iced::stream::channel(32, |mut tx: mpsc::Sender<ShowDesktopUpdate>| async move {
            let (ctx, crx) = calloop::channel::channel();
            let _ = tx.send(ShowDesktopUpdate::Ready(ctx)).await;
            std::thread::spawn(move || run_event_loop(tx, crx));
            futures::future::pending::<()>().await;
        })
    })
}

fn run_event_loop(tx: mpsc::Sender<ShowDesktopUpdate>, rx: calloop::channel::Channel<ShowDesktopRequest>) {
    let Some(conn) = aero_common::connect_privileged_wayland() else { tracing::error!("aero-show-desktop: Wayland connect failed"); return; };
    let Ok((globals, eq)) = registry_queue_init(&conn) else { tracing::error!("aero-show-desktop: Wayland registry failed"); return; };
    let Ok(mut el) = calloop::EventLoop::<AppData>::try_new() else { return };
    let (qh, h) = (eq.handle(), el.handle());
    if WaylandSource::new(conn, eq).insert(h.clone()).is_err() || h.insert_source(rx, |ev, (), st| match ev {
        calloop::channel::Event::Msg(ShowDesktopRequest::Toggle) => st.toggle(),
        calloop::channel::Event::Closed => st.exit = true,
    }).is_err() { return; }
    let registry_state = RegistryState::new(&globals);
    let mut app_data = AppData {
        exit: false, tx, toplevel_info_state: ToplevelInfoState::new(&registry_state, &qh),
        toplevel_manager_state: ToplevelManagerState::new(&registry_state, &qh),
        registry_state, tracker: ShowDesktopTracker::default(), foreign_ids: HashMap::new(),
    };
    while !app_data.exit && el.dispatch(None, &mut app_data).is_ok() {}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn toggle_minimizes_then_restores_exact_windows_despite_transient_activations() {
        let (mut tr, t0) = (ShowDesktopTracker::<u32>::default(), Instant::now());
        assert_eq!(tr.toggle(vec![("w1".into(), 1), ("w2".into(), 2), ("w3".into(), 3)], t0), ToggleAction::Minimize(vec![1, 2, 3]));
        for (id, min, act, ms) in [("w1", true, false, 5), ("w2", false, true, 10), ("w2", true, false, 15), ("w3", false, true, 20), ("w3", true, false, 25)] {
            assert!(!tr.on_toplevel_updated(id, min, act, t0 + Duration::from_millis(ms)));
        }
        assert!(tr.is_showing_desktop() && tr.toggle(Vec::new(), t0 + Duration::from_millis(500)) == ToggleAction::Restore(vec![1, 2, 3]) && !tr.is_showing_desktop());
    }
    #[test]
    fn user_activating_window_after_settle_resets_toggle_to_minimize() {
        let (mut tr, t0) = (ShowDesktopTracker::<u32>::default(), Instant::now());
        assert_eq!(tr.toggle(vec![("w1".into(), 1), ("w2".into(), 2)], t0), ToggleAction::Minimize(vec![1, 2]));
        assert!(!tr.on_toplevel_updated("w1", true, false, t0 + Duration::from_millis(10)) && !tr.on_toplevel_updated("w2", true, false, t0 + Duration::from_millis(15)));
        assert!(tr.on_toplevel_updated("w2", false, true, t0 + MINIMIZE_SETTLE_GRACE + Duration::from_millis(50)) && !tr.is_showing_desktop());
        assert_eq!(tr.toggle(vec![("w2".into(), 2)], t0 + MINIMIZE_SETTLE_GRACE + Duration::from_millis(200)), ToggleAction::Minimize(vec![2]));
    }
    #[test]
    fn closing_tracked_windows_prunes_restore_list() {
        let (mut tr, t0) = (ShowDesktopTracker::<u32>::default(), Instant::now());
        tr.toggle(vec![("w1".into(), 1), ("w2".into(), 2)], t0);
        assert!(!tr.on_toplevel_closed("w1") && tr.is_showing_desktop() && tr.toggle(Vec::new(), t0 + Duration::from_secs(1)) == ToggleAction::Restore(vec![2]));
        tr.toggle(vec![("w3".into(), 3)], t0 + Duration::from_secs(2));
        assert!(tr.on_toplevel_closed("w3") && !tr.is_showing_desktop());
    }
}
