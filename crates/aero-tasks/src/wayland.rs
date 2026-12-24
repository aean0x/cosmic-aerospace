// SPDX-License-Identifier: GPL-3.0-only
use std::collections::HashSet;
use std::io::{BufRead, BufReader};
use std::os::fd::AsFd;
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use aero_common::peek::aero_tasks_slot_socket_path;
use cctk::screencopy::{CaptureFrame, CaptureOptions, CaptureSession, CaptureSource, Capturer, FailureReason, Formats, Frame, ScreencopyFrameData, ScreencopyFrameDataExt, ScreencopyHandler, ScreencopySessionData, ScreencopySessionDataExt, ScreencopyState};
use cctk::sctk::output::{OutputHandler, OutputState};
use cctk::sctk::reexports::calloop::generic::Generic;
use cctk::sctk::reexports::{calloop, calloop_wayland_source::WaylandSource};
use cctk::sctk::registry::{ProvidesRegistryState, RegistryState};
use cctk::sctk::seat::{SeatHandler, SeatState};
use cctk::sctk::shm::{Shm, ShmHandler};
use cctk::toplevel_info::{ToplevelInfo, ToplevelInfoHandler, ToplevelInfoState};
use cctk::toplevel_management::{ToplevelManagerHandler, ToplevelManagerState};
use cctk::wayland_client::protocol::{wl_buffer, wl_output::WlOutput, wl_seat::WlSeat, wl_shm, wl_shm::WlShm, wl_shm_pool};
use cctk::wayland_client::{Connection, Dispatch, QueueHandle, WEnum, delegate_noop, globals::registry_queue_init};
use cctk::wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1;
use cctk::wayland_protocols::ext::workspace::v1::client::ext_workspace_handle_v1::{self, ExtWorkspaceHandleV1};
use cctk::workspace::{WorkspaceHandler, WorkspaceState};
use cosmic_protocols::toplevel_info::v1::client::zcosmic_toplevel_handle_v1::ZcosmicToplevelHandleV1;
use cosmic_protocols::toplevel_management::v1::client::zcosmic_toplevel_manager_v1;
use futures::{SinkExt, channel::mpsc};
use crate::thumbnail::downscale_rgba_fit;

const CAPTURE_WAIT_TIMEOUT: Duration = Duration::from_secs(3);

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
    Thumbnail { handle: ExtForeignToplevelHandleV1, width: u32, height: u32, rgba: Arc<[u8]> },
    OutputWidth(u32),
    Workspaces { active: HashSet<ExtWorkspaceHandleV1>, urgent: HashSet<ExtWorkspaceHandleV1> },
    ActivateSlot(usize),
    InitialSyncDone,
}

#[derive(Default)] struct SessionInner { formats: Option<Formats>, res: Option<Result<(), WEnum<FailureReason>>> }
#[derive(Default)] struct Session { cv: Condvar, inner: Mutex<SessionInner> }
#[derive(Default)] struct SessionData { session: Arc<Session>, data: ScreencopySessionData }
struct FrameData { data: ScreencopyFrameData, session: Arc<Session> }
impl ScreencopySessionDataExt for SessionData { fn screencopy_session_data(&self) -> &ScreencopySessionData { &self.data } }
impl ScreencopyFrameDataExt for FrameData { fn screencopy_frame_data(&self) -> &ScreencopyFrameData { &self.data } }

impl Session {
    fn update(&self, f: impl FnOnce(&mut SessionInner)) { f(&mut self.inner.lock().unwrap()); self.cv.notify_all(); }
    fn wait_while(&self, mut f: impl FnMut(&SessionInner) -> bool) -> Option<MutexGuard<'_, SessionInner>> {
        let (deadline, mut g) = (Instant::now() + CAPTURE_WAIT_TIMEOUT, self.inner.lock().unwrap());
        while f(&g) {
            let rem = deadline.saturating_duration_since(Instant::now());
            if rem.is_zero() { return None; }
            g = self.cv.wait_timeout(g, rem).unwrap().0;
        }
        Some(g)
    }
}

struct CaptureCleanup { session: Option<CaptureSession>, pool: Option<wl_shm_pool::WlShmPool>, buffer: Option<wl_buffer::WlBuffer>, conn: Connection }
impl Drop for CaptureCleanup {
    fn drop(&mut self) {
        if let Some(b) = self.buffer.take() { b.destroy(); }
        if let Some(p) = self.pool.take() { p.destroy(); }
        drop(self.session.take());
        let _ = self.conn.flush();
    }
}

struct CaptureData { qh: QueueHandle<AppData>, conn: Connection, wl_shm: WlShm, capturer: Capturer }
impl CaptureData {
    fn capture_thumbnail(&self, handle: ExtForeignToplevelHandleV1) -> Option<(u32, u32, Vec<u8>)> {
        let fd = rustix::fs::memfd_create(c"aero-tasks-thumb", rustix::fs::MemfdFlags::CLOEXEC).ok()?;
        let (session, mut cl) = (Arc::new(Session::default()), CaptureCleanup { session: None, pool: None, buffer: None, conn: self.conn.clone() });
        let cs = self.capturer.create_session(&CaptureSource::Toplevel(handle), CaptureOptions::empty(), &self.qh, SessionData { session: session.clone(), data: ScreencopySessionData::default() }).ok()?;
        cl.session = Some(cs.clone()); let _ = self.conn.flush();
        let formats = session.wait_while(|d| d.formats.is_none())?.formats.take()?;
        let (w, h) = formats.buffer_size;
        if w == 0 || h == 0 || !formats.shm_formats.contains(&wl_shm::Format::Abgr8888) { return None; }
        let len = w.checked_mul(h)?.checked_mul(4)?;
        rustix::fs::ftruncate(&fd, len.into()).ok()?;
        let pool = self.wl_shm.create_pool(fd.as_fd(), len as i32, &self.qh, ());
        let buffer = pool.create_buffer(0, w as i32, h as i32, (w * 4) as i32, wl_shm::Format::Abgr8888, &self.qh, ());
        cl.pool = Some(pool); cl.buffer = Some(buffer.clone());
        cs.capture(&buffer, &[], &self.qh, FrameData { data: ScreencopyFrameData::default(), session: session.clone() });
        let _ = self.conn.flush();
        let res = session.wait_while(|d| d.res.is_none())?.res.take()?;
        drop(cl);
        if res.is_err() { return None; }
        let mmap = unsafe { memmap2::Mmap::map(&fd.as_fd()).ok()? };
        downscale_rgba_fit(&mmap, w, h, 220, 140)
    }
}

struct AppData {
    exit: bool, tx: mpsc::Sender<WaylandUpdate>, qh: QueueHandle<Self>, conn: Connection,
    screencopy: ScreencopyState, shm: Shm, output: OutputState, workspace: WorkspaceState,
    registry: RegistryState, toplevel_info: ToplevelInfoState, toplevel_mgr: ToplevelManagerState,
    seat: SeatState, last_width: Option<u32>,
}
impl AppData {
    fn emit(&mut self, u: WaylandUpdate) { let _ = futures::executor::block_on(self.tx.send(u)); }
    fn cosmic_tl(&self, h: &ExtForeignToplevelHandleV1) -> Option<ZcosmicToplevelHandleV1> { self.toplevel_info.info(h)?.cosmic_toplevel.clone() }
    fn emit_output_width(&mut self) {
        let tgt = std::env::var("COSMIC_PANEL_OUTPUT").ok().filter(|s| !s.trim().is_empty());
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
    fn init_done(&mut self, _: &Connection, _: &QueueHandle<Self>, s: &CaptureSession, f: &Formats) { if let Some(d) = s.data::<SessionData>() { d.session.update(|x| x.formats = Some(f.clone())); } }
    fn ready(&mut self, _: &Connection, _: &QueueHandle<Self>, f: &CaptureFrame, _: Frame) { if let Some(d) = f.data::<FrameData>() { d.session.update(|x| x.res = Some(Ok(()))); } }
    fn failed(&mut self, _: &Connection, _: &QueueHandle<Self>, f: &CaptureFrame, r: WEnum<FailureReason>) { if let Some(d) = f.data::<FrameData>() { d.session.update(|x| x.res = Some(Err(r))); } }
    fn stopped(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &CaptureSession) {}
}
impl Dispatch<wl_shm_pool::WlShmPool, ()> for AppData { fn event(_: &mut Self, _: &wl_shm_pool::WlShmPool, _: wl_shm_pool::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {} }

cctk::sctk::delegate_output!(AppData); cctk::sctk::delegate_shm!(AppData); cctk::sctk::delegate_seat!(AppData);
cctk::sctk::delegate_registry!(AppData); cctk::delegate_workspace!(AppData); cctk::delegate_toplevel_info!(AppData);
cctk::delegate_toplevel_manager!(AppData); cctk::delegate_screencopy!(AppData); delegate_noop!(AppData: ignore wl_buffer::WlBuffer);

pub fn subscription() -> cosmic::iced::Subscription<WaylandUpdate> {
    cosmic::iced::Subscription::run_with(std::any::TypeId::of::<AppData>(), |_| {
        cosmic::iced::stream::channel(64, |mut out: mpsc::Sender<WaylandUpdate>| async move {
            let (tx, rx) = calloop::channel::channel();
            let _ = out.send(WaylandUpdate::Ready(tx)).await;
            std::thread::spawn(move || run_wayland_loop(out, rx));
            futures::future::pending::<()>().await;
        })
    })
}

fn handle_slot_client(stream: UnixStream, st: &mut AppData) {
    let _ = stream.set_read_timeout(Some(Duration::from_millis(50)));
    let (mut r, mut line) = (BufReader::new(stream), String::new());
    while r.read_line(&mut line).unwrap_or(0) > 0 {
        if let Some(rest) = line.trim().strip_prefix("slot ") && let Ok(s) = rest.trim().parse::<usize>() && (1..=9).contains(&s) {
            st.emit(WaylandUpdate::ActivateSlot(s));
        }
        line.clear();
    }
}

fn run_wayland_loop(tx: mpsc::Sender<WaylandUpdate>, rx: calloop::channel::Channel<WaylandRequest>) {
    let Some(conn) = aero_common::connect_privileged_wayland() else { tracing::error!("aero-tasks: Wayland connect failed"); return; };
    let Ok((globals, mut eq)) = registry_queue_init::<AppData>(&conn) else { tracing::error!("aero-tasks: registry_queue_init failed"); return; };
    let (qh, reg) = (eq.handle(), RegistryState::new(&globals));
    let Ok(shm) = Shm::bind(&globals, &qh) else { tracing::error!("aero-tasks: wl_shm bind failed"); return; };
    let mut app_data = AppData {
        exit: false, tx, conn: conn.clone(), shm, output: OutputState::new(&globals, &qh),
        workspace: WorkspaceState::new(&reg, &qh), screencopy: ScreencopyState::new(&globals, &qh),
        seat: SeatState::new(&globals, &qh), toplevel_info: ToplevelInfoState::new(&reg, &qh),
        toplevel_mgr: ToplevelManagerState::new(&reg, &qh), qh, registry: reg, last_width: None,
    };
    let _ = eq.roundtrip(&mut app_data); let _ = eq.roundtrip(&mut app_data); let _ = eq.roundtrip(&mut app_data);
    app_data.emit_output_width(); app_data.emit_workspaces(); app_data.emit(WaylandUpdate::InitialSyncDone); let _ = conn.flush();

    let Ok(mut el) = calloop::EventLoop::<AppData>::try_new() else { return };
    let h = el.handle();
    if WaylandSource::new(conn, eq).insert(h.clone()).is_err() { return; }
    if let Some(sock) = aero_tasks_slot_socket_path() {
        let _ = std::fs::remove_file(&sock);
        if let Ok(l) = UnixListener::bind(&sock) {
            let _ = l.set_nonblocking(true);
            let _ = h.insert_source(Generic::new(l, calloop::Interest::READ, calloop::Mode::Level), |_, l, st| {
                let l = unsafe { l.get_mut() };
                while let Ok((s, _)) = l.accept() { handle_slot_client(s, st); }
                Ok(calloop::PostAction::Continue)
            });
        }
    }
    if h.insert_source(rx, |ev, (), st| match ev {
        calloop::channel::Event::Closed => st.exit = true,
        calloop::channel::Event::Msg(req) => match req {
            WaylandRequest::CaptureOnce(hs) => for handle in hs {
                let (mut tx, cap) = (st.tx.clone(), CaptureData { qh: st.qh.clone(), conn: st.conn.clone(), wl_shm: st.shm.wl_shm().clone(), capturer: st.screencopy.capturer().clone() });
                std::thread::spawn(move || if let Some((width, height, rgba)) = cap.capture_thumbnail(handle.clone()) {
                    let _ = futures::executor::block_on(tx.send(WaylandUpdate::Thumbnail { handle, width, height, rgba: Arc::from(rgba) }));
                });
            },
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
    while !app_data.exit && el.dispatch(None, &mut app_data).is_ok() {}
}
