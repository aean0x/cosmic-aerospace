// SPDX-License-Identifier: GPL-3.0-only
use std::collections::HashSet;
use std::io::Read;
use std::os::unix::net::{UnixListener, UnixStream};
use aero_common::peek::aero_tasks_slot_socket_path;
use cctk::screencopy::{CaptureFrame, CaptureSession, FailureReason, Formats, Frame, ScreencopyHandler, ScreencopyState};
use cctk::sctk::output::{OutputHandler, OutputState};
use cctk::sctk::reexports::calloop::generic::Generic;
use cctk::sctk::reexports::{calloop, calloop_wayland_source::WaylandSource};
use cctk::sctk::registry::{ProvidesRegistryState, RegistryState};
use cctk::sctk::seat::{SeatHandler, SeatState};
use cctk::sctk::shm::{Shm, ShmHandler};
use cctk::toplevel_info::{ToplevelInfo, ToplevelInfoHandler, ToplevelInfoState};
use cctk::toplevel_management::{ToplevelManagerHandler, ToplevelManagerState};
use cctk::wayland_client::protocol::{wl_buffer, wl_output::WlOutput, wl_seat::WlSeat, wl_shm_pool};
use cctk::wayland_client::{Connection, Dispatch, QueueHandle, WEnum, delegate_noop, globals::registry_queue_init};
use cctk::wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1;
use cctk::wayland_protocols::ext::workspace::v1::client::ext_workspace_handle_v1::{self, ExtWorkspaceHandleV1};
use cctk::wayland_protocols::wp::linux_dmabuf::zv1::client::{zwp_linux_buffer_params_v1, zwp_linux_dmabuf_v1};
use cctk::workspace::{WorkspaceHandler, WorkspaceState};
use cosmic_protocols::toplevel_info::v1::client::zcosmic_toplevel_handle_v1::ZcosmicToplevelHandleV1;
use cosmic_protocols::toplevel_management::v1::client::zcosmic_toplevel_manager_v1;
use futures::{SinkExt, channel::mpsc};
use aero_common::screencopy::{CaptureFrameData, CaptureSessionData, ThumbnailCapturer};

#[derive(Debug, Clone)]
pub enum WaylandRequest {
    Activate(ExtForeignToplevelHandleV1), Restore(ExtForeignToplevelHandleV1),
    Minimize(ExtForeignToplevelHandleV1), Maximize(ExtForeignToplevelHandleV1),
    Close(ExtForeignToplevelHandleV1), CaptureOnce(Vec<ExtForeignToplevelHandleV1>),
}

#[derive(Debug, Clone)]
pub enum WaylandUpdate {
    Ready(calloop::channel::Sender<WaylandRequest>),
    Add(ToplevelInfo), Update(ToplevelInfo), Remove(ExtForeignToplevelHandleV1),
    Thumbnail { handle: ExtForeignToplevelHandleV1, width: u32, height: u32, rgba: Vec<u8> },
    OutputWidth(u32),
    Workspaces { active: HashSet<ExtWorkspaceHandleV1>, urgent: HashSet<ExtWorkspaceHandleV1> },
    ActivateSlot(usize),
    InitialSyncDone,
}
struct AppData {
    exit: bool, tx: mpsc::Sender<WaylandUpdate>, qh: QueueHandle<Self>, conn: Connection,
    screencopy: ScreencopyState, shm: Shm, output: OutputState, workspace: WorkspaceState,
    registry: RegistryState, toplevel_info: ToplevelInfoState, toplevel_mgr: ToplevelManagerState,
    seat: SeatState, last_width: Option<u32>, pending_slot_clients: Vec<UnixStream>,
}
impl AppData {
    fn emit(&mut self, u: WaylandUpdate) { let _ = futures::executor::block_on(self.tx.send(u)); }
    fn cosmic_tl(&self, h: &ExtForeignToplevelHandleV1) -> Option<ZcosmicToplevelHandleV1> { self.toplevel_info.info(h)?.cosmic_toplevel.clone() }
    fn emit_output_width(&mut self) {
        let tgt = aero_common::panel_output_name();
        let mut chosen: Option<u32> = None;
        for out in self.output.outputs() {
            let Some(i) = self.output.info(&out) else { continue };
            let Some(w) = i.logical_size.map(|(w, _)| w.max(0) as u32).filter(|&w| w > 0).or_else(|| {
                let s = i.scale_factor.max(1);
                i.modes.iter().find(|m| m.current).or_else(|| i.modes.first()).map(|m| (m.dimensions.0 / s).max(0) as u32)
            }).filter(|&w| w > 0) else { continue };
            if tgt.is_some() && tgt.as_deref() == i.name.as_deref() { chosen = Some(w); break; }
            chosen = Some(chosen.map_or(w, |p| p.max(w)));
        }
        if let Some(w) = chosen && self.last_width != Some(w) { self.last_width = Some(w); self.emit(WaylandUpdate::OutputWidth(w)); }
    }
    fn emit_workspaces(&mut self) {
        let (mut active, mut urgent) = (HashSet::new(), HashSet::new());
        for ws in self.workspace.workspaces() {
            if ws.state.contains(ext_workspace_handle_v1::State::Active) { active.insert(ws.handle.clone()); }
            if ws.state.contains(ext_workspace_handle_v1::State::Urgent) { urgent.insert(ws.handle.clone()); }
        }
        self.emit(WaylandUpdate::Workspaces { active, urgent });
    }
}

impl ProvidesRegistryState for AppData { fn registry(&mut self) -> &mut RegistryState { &mut self.registry } cctk::sctk::registry_handlers!(OutputState); }
impl OutputHandler for AppData {
    fn output_state(&mut self) -> &mut OutputState { &mut self.output }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) { self.emit_output_width(); }
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) { self.emit_output_width(); }
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) { self.last_width = None; self.emit_output_width(); }
}
impl WorkspaceHandler for AppData { fn workspace_state(&mut self) -> &mut WorkspaceState { &mut self.workspace } fn done(&mut self) { self.emit_workspaces(); } }
impl SeatHandler for AppData {
    fn seat_state(&mut self) -> &mut SeatState { &mut self.seat }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}
    fn new_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat, _: cctk::sctk::seat::Capability) {}
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat, _: cctk::sctk::seat::Capability) {}
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}
}
impl ToplevelInfoHandler for AppData {
    fn toplevel_info_state(&mut self) -> &mut ToplevelInfoState { &mut self.toplevel_info }
    fn new_toplevel(&mut self, _: &Connection, _: &QueueHandle<Self>, t: &ExtForeignToplevelHandleV1) { if let Some(i) = self.toplevel_info.info(t).cloned() { self.emit(WaylandUpdate::Add(i)); } }
    fn update_toplevel(&mut self, _: &Connection, _: &QueueHandle<Self>, t: &ExtForeignToplevelHandleV1) { if let Some(i) = self.toplevel_info.info(t).cloned() { self.emit(WaylandUpdate::Update(i)); } }
    fn toplevel_closed(&mut self, _: &Connection, _: &QueueHandle<Self>, t: &ExtForeignToplevelHandleV1) { self.emit(WaylandUpdate::Remove(t.clone())); }
}
impl ToplevelManagerHandler for AppData {
    fn toplevel_manager_state(&mut self) -> &mut ToplevelManagerState { &mut self.toplevel_mgr }
    fn capabilities(&mut self, _: &Connection, _: &QueueHandle<Self>, _: Vec<WEnum<zcosmic_toplevel_manager_v1::ZcosmicToplelevelManagementCapabilitiesV1>>) {}
}
impl ShmHandler for AppData { fn shm_state(&mut self) -> &mut Shm { &mut self.shm } }
impl ScreencopyHandler for AppData {
    fn screencopy_state(&mut self) -> &mut ScreencopyState { &mut self.screencopy }
    fn init_done(&mut self, _: &Connection, _: &QueueHandle<Self>, s: &CaptureSession, f: &Formats) { if let Some(d) = s.data::<CaptureSessionData>() { d.note_formats(f); } }
    fn ready(&mut self, _: &Connection, _: &QueueHandle<Self>, f: &CaptureFrame, frame: Frame) { if let Some(d) = f.data::<CaptureFrameData>() { d.note_ready(frame.transform); } }
    fn failed(&mut self, _: &Connection, _: &QueueHandle<Self>, f: &CaptureFrame, r: WEnum<FailureReason>) { if let Some(d) = f.data::<CaptureFrameData>() { d.note_failed(r); } }
    fn stopped(&mut self, _: &Connection, _: &QueueHandle<Self>, s: &CaptureSession) { if let Some(d) = s.data::<CaptureSessionData>() { d.note_stopped(); } }
}
impl Dispatch<wl_shm_pool::WlShmPool, ()> for AppData { fn event(_: &mut Self, _: &wl_shm_pool::WlShmPool, _: wl_shm_pool::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {} }

cctk::sctk::delegate_output!(AppData); cctk::sctk::delegate_shm!(AppData); cctk::sctk::delegate_seat!(AppData);
cctk::sctk::delegate_registry!(AppData); cctk::delegate_workspace!(AppData); cctk::delegate_toplevel_info!(AppData);
cctk::delegate_toplevel_manager!(AppData); cctk::delegate_screencopy!(AppData); delegate_noop!(AppData: ignore wl_buffer::WlBuffer); delegate_noop!(AppData: ignore zwp_linux_dmabuf_v1::ZwpLinuxDmabufV1); delegate_noop!(AppData: ignore zwp_linux_buffer_params_v1::ZwpLinuxBufferParamsV1);

pub fn subscription() -> cosmic::iced::Subscription<WaylandUpdate> {
    aero_common::spawn_wayland_subscription::<AppData, _, _>(64, WaylandUpdate::Ready, run_wayland_loop)
}

const MAX_SLOT_BUF: usize = 512;

fn parse_slot_line(line: &str) -> Option<usize> {
    let rest = line.trim().strip_prefix("slot ")?;
    let s = rest.trim().parse::<usize>().ok()?;
    (1..=9).contains(&s).then_some(s)
}

fn process_slot_lines(buf: &mut Vec<u8>, eof: bool, st: &mut AppData) {
    while let Some(pos) = buf.iter().position(|&b| b == b'\n') {
        let slot = {
            let line = String::from_utf8_lossy(&buf[..pos]);
            parse_slot_line(&line)
        };
        if let Some(s) = slot {
            st.emit(WaylandUpdate::ActivateSlot(s));
        }
        buf.drain(..=pos);
    }
    if eof && !buf.is_empty() {
        let slot = {
            let line = String::from_utf8_lossy(buf);
            parse_slot_line(&line)
        };
        if let Some(s) = slot {
            st.emit(WaylandUpdate::ActivateSlot(s));
        }
        buf.clear();
    }
}

fn register_slot_client<'l>(h: &calloop::LoopHandle<'l, AppData>, stream: UnixStream) {
    if stream.set_nonblocking(true).is_err() { return; }
    let mut buf: Vec<u8> = Vec::with_capacity(64);
    let mut tmp = [0u8; 64];
    let _ = h.insert_source(
        Generic::new(stream, calloop::Interest::READ, calloop::Mode::Level),
        move |_, s, st| {
            let s = unsafe { s.get_mut() };
            loop {
                match s.read(&mut tmp) {
                    Ok(0) => {
                        process_slot_lines(&mut buf, true, st);
                        return Ok(calloop::PostAction::Remove);
                    }
                    Ok(n) => {
                        if buf.len() + n > MAX_SLOT_BUF {
                            return Ok(calloop::PostAction::Remove);
                        }
                        buf.extend_from_slice(&tmp[..n]);
                        process_slot_lines(&mut buf, false, st);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        return Ok(calloop::PostAction::Continue);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => return Ok(calloop::PostAction::Remove),
                }
            }
        },
    );
}

fn run_wayland_loop(tx: mpsc::Sender<WaylandUpdate>, rx: calloop::channel::Channel<WaylandRequest>) {
    let Some(conn) = aero_common::connect_privileged_wayland() else { tracing::error!("aero-tasks: Wayland connect failed"); return; };
    let Ok((globals, mut eq)) = registry_queue_init::<AppData>(&conn) else { tracing::error!("aero-tasks: registry_queue_init failed"); return; };
    let (qh, reg) = (eq.handle(), RegistryState::new(&globals));
    let Ok(shm) = Shm::bind(&globals, &qh) else { tracing::error!("aero-tasks: wl_shm bind failed"); return; };
    let dmabuf = globals.bind::<zwp_linux_dmabuf_v1::ZwpLinuxDmabufV1, _, _>(&qh, 2..=5, ()).ok();
    let mut app_data = AppData {
        exit: false, tx, conn: conn.clone(), shm, output: OutputState::new(&globals, &qh),
        workspace: WorkspaceState::new(&reg, &qh), screencopy: ScreencopyState::new(&globals, &qh),
        seat: SeatState::new(&globals, &qh), toplevel_info: ToplevelInfoState::new(&reg, &qh),
        toplevel_mgr: ToplevelManagerState::new(&reg, &qh), qh, registry: reg, last_width: None, pending_slot_clients: Vec::new(),
    };
    let _ = eq.roundtrip(&mut app_data); let _ = eq.roundtrip(&mut app_data); let _ = eq.roundtrip(&mut app_data);
    app_data.emit_output_width(); app_data.emit_workspaces(); app_data.emit(WaylandUpdate::InitialSyncDone); let _ = conn.flush();

    let (cap_tx, cap_rx) = std::sync::mpsc::sync_channel::<Vec<ExtForeignToplevelHandleV1>>(1);
    {
        let mut cap_out = app_data.tx.clone();
        let cap = ThumbnailCapturer {
            qh: app_data.qh.clone(),
            conn: app_data.conn.clone(),
            wl_shm: app_data.shm.wl_shm().clone(),
            dmabuf,
            capturer: app_data.screencopy.capturer().clone(),
        };
        let _ = std::thread::Builder::new().name("aero-tasks-thumb".into()).spawn(move || {
            while let Ok(hs) = cap_rx.recv() {
                for handle in hs {
                    if let Some((width, height, rgba)) = cap.capture_thumbnail(handle.clone()) {
                        let _ = futures::executor::block_on(cap_out.send(WaylandUpdate::Thumbnail { handle, width, height, rgba }));
                    }
                }
            }
        });
    }

    let Ok(mut el) = calloop::EventLoop::<AppData>::try_new() else { return };
    let h = el.handle();
    if WaylandSource::new(conn, eq).insert(h.clone()).is_err() { return; }
    if let Some(sock) = aero_tasks_slot_socket_path() {
        let _ = std::fs::remove_file(&sock);
        if let Ok(l) = UnixListener::bind(&sock) {
            let _ = l.set_nonblocking(true);
            let _ = h.insert_source(Generic::new(l, calloop::Interest::READ, calloop::Mode::Level), |_, l, st| {
                let l = unsafe { l.get_mut() };
                while let Ok((s, _)) = l.accept() { st.pending_slot_clients.push(s); }
                Ok(calloop::PostAction::Continue)
            });
        }
    }
    if h.insert_source(rx, move |ev, (), st| match ev {
        calloop::channel::Event::Closed => st.exit = true,
        calloop::channel::Event::Msg(req) => match req {
            WaylandRequest::CaptureOnce(hs) => { let _ = cap_tx.try_send(hs); }
            WaylandRequest::Activate(h) => if let (Some(seat), Some(ct)) = (st.seat.seats().next(), st.cosmic_tl(&h)) { st.toplevel_mgr.manager.activate(&ct, &seat); }
            WaylandRequest::Restore(h) => if let Some(ct) = st.cosmic_tl(&h) {
                st.toplevel_mgr.manager.unset_minimized(&ct); st.toplevel_mgr.manager.unset_maximized(&ct);
                if let Some(seat) = st.seat.seats().next() { st.toplevel_mgr.manager.activate(&ct, &seat); }
            }
            WaylandRequest::Minimize(h) => if let Some(ct) = st.cosmic_tl(&h) { st.toplevel_mgr.manager.set_minimized(&ct); }
            WaylandRequest::Maximize(h) => if let Some(ct) = st.cosmic_tl(&h) {
                st.toplevel_mgr.manager.unset_minimized(&ct); st.toplevel_mgr.manager.set_maximized(&ct);
                if let Some(seat) = st.seat.seats().next() { st.toplevel_mgr.manager.activate(&ct, &seat); }
            }
            WaylandRequest::Close(h) => if let Some(ct) = st.cosmic_tl(&h) { st.toplevel_mgr.manager.close(&ct); }
        },
    }).is_err() { return; }
    while !app_data.exit && el.dispatch(None, &mut app_data).is_ok() {
        for s in app_data.pending_slot_clients.drain(..) {
            register_slot_client(&h, s);
        }
    }
}
