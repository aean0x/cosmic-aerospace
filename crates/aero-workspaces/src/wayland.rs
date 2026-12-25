// SPDX-License-Identifier: GPL-3.0-only
use std::time::Duration;

use cctk::sctk::output::{OutputHandler, OutputState};
use cctk::sctk::reexports::{calloop, calloop_wayland_source::WaylandSource};
use cctk::sctk::registry::{ProvidesRegistryState, RegistryState};
use cctk::wayland_client::protocol::wl_output::WlOutput;
use cctk::wayland_client::{Connection, Proxy, QueueHandle, globals::registry_queue_init};
use cctk::wayland_protocols::ext::workspace::v1::client::ext_workspace_handle_v1::{self, ExtWorkspaceHandleV1};
use cctk::workspace::{WorkspaceHandler, WorkspaceState};
use cosmic_protocols::workspace::v2::client::zcosmic_workspace_handle_v2::State as CosmicState;
use futures::{SinkExt, channel::mpsc};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceEntry {
    pub handle: ExtWorkspaceHandleV1,
    pub name: String,
    pub active: bool,
    pub urgent: bool,
    pub pinned: bool,
}

#[derive(Debug, Clone)]
pub enum WaylandRequest {
    Activate(ExtWorkspaceHandleV1),
    /// Pin a workspace so the compositor keeps it and appends a fresh empty one after it.
    Pin(ExtWorkspaceHandleV1),
}

#[derive(Debug, Clone)]
pub enum WaylandUpdate {
    Ready(calloop::channel::Sender<WaylandRequest>),
    Workspaces(Vec<WorkspaceEntry>),
}

struct AppData {
    exit: bool,
    tx: mpsc::Sender<WaylandUpdate>,
    output: OutputState,
    workspace: WorkspaceState,
    registry: RegistryState,
    last: Vec<WorkspaceEntry>,
}

impl AppData {
    fn emit_workspaces(&mut self) {
        let target = std::env::var("COSMIC_PANEL_OUTPUT").ok().filter(|s| !s.trim().is_empty());
        let groups: Vec<_> = self.workspace.workspace_groups().collect();
        let group = groups.iter().copied().find(|g| {
            target.as_ref().is_some_and(|t| g.outputs.iter().any(|o| self.output.info(o).and_then(|i| i.name).as_ref() == Some(t)))
        }).or_else(|| groups.first().copied());
        let mut list: Vec<_> = self.workspace.workspaces()
            .filter(|w| group.is_none_or(|g| g.workspaces.contains(&w.handle)))
            .collect();
        list.sort_by(|a, b| a.coordinates.cmp(&b.coordinates).then_with(|| a.handle.id().protocol_id().cmp(&b.handle.id().protocol_id())));
        let entries: Vec<WorkspaceEntry> = list.into_iter().map(|w| WorkspaceEntry {
            handle: w.handle.clone(),
            name: w.name.clone(),
            active: w.state.contains(ext_workspace_handle_v1::State::Active),
            urgent: w.state.contains(ext_workspace_handle_v1::State::Urgent),
            pinned: w.cosmic_state.contains(CosmicState::Pinned),
        }).collect();
        if entries != self.last {
            self.last = entries.clone();
            let _ = futures::executor::block_on(self.tx.send(WaylandUpdate::Workspaces(entries)));
        }
    }
}

impl ProvidesRegistryState for AppData { fn registry(&mut self) -> &mut RegistryState { &mut self.registry } cctk::sctk::registry_handlers!(OutputState); }
impl OutputHandler for AppData {
    fn output_state(&mut self) -> &mut OutputState { &mut self.output }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {}
}
impl WorkspaceHandler for AppData {
    fn workspace_state(&mut self) -> &mut WorkspaceState { &mut self.workspace }
    fn done(&mut self) { self.emit_workspaces(); }
}
cctk::sctk::delegate_output!(AppData);
cctk::sctk::delegate_registry!(AppData);
cctk::delegate_workspace!(AppData);

pub fn subscription() -> cosmic::iced::Subscription<WaylandUpdate> {
    cosmic::iced::Subscription::run_with(std::any::TypeId::of::<AppData>(), |_| {
        cosmic::iced::stream::channel(16, |mut out: mpsc::Sender<WaylandUpdate>| async move {
            let (tx, rx) = calloop::channel::channel();
            let _ = out.send(WaylandUpdate::Ready(tx)).await;
            std::thread::spawn(move || run_wayland_loop(out, rx));
            futures::future::pending::<()>().await;
        })
    })
}

fn run_wayland_loop(tx: mpsc::Sender<WaylandUpdate>, rx: calloop::channel::Channel<WaylandRequest>) {
    let Some(conn) = aero_common::connect_privileged_wayland() else { tracing::error!("aero-workspaces: Wayland connect failed"); return; };
    let Ok((globals, mut eq)) = registry_queue_init::<AppData>(&conn) else { tracing::error!("aero-workspaces: registry_queue_init failed"); return; };
    let (qh, reg) = (eq.handle(), RegistryState::new(&globals));
    let mut data = AppData { exit: false, tx, output: OutputState::new(&globals, &qh), workspace: WorkspaceState::new(&reg, &qh), registry: reg, last: Vec::new() };
    for _ in 0..3 { let _ = eq.roundtrip(&mut data); }
    data.emit_workspaces();
    let _ = conn.flush();
    let Ok(mut el) = calloop::EventLoop::<AppData>::try_new() else { return };
    let h = el.handle();
    if WaylandSource::new(conn.clone(), eq).insert(h.clone()).is_err() { return; }
    if h.insert_source(rx, |ev, (), st| match ev {
        calloop::channel::Event::Closed => st.exit = true,
        calloop::channel::Event::Msg(req) => {
            let Some(mgr) = st.workspace.workspace_manager().get().ok() else { return };
            match req {
                WaylandRequest::Activate(ws) => ws.activate(),
                WaylandRequest::Pin(ws) => if let Some(c) = st.workspace.workspace_info(&ws).and_then(|w| w.cosmic_handle.clone()) { c.pin(); },
            }
            mgr.commit();
        }
    }).is_err() { return; }
    while !data.exit && el.dispatch(Some(Duration::from_secs(3600)), &mut data).is_ok() {}
}
