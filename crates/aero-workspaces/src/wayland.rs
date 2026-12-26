// SPDX-License-Identifier: GPL-3.0-only
use std::collections::{HashMap, HashSet};
use std::os::fd::AsFd;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use cctk::screencopy::{CaptureFrame, CaptureOptions, CaptureSession, CaptureSource, Capturer, FailureReason, Formats, Frame, ScreencopyFrameData, ScreencopyFrameDataExt, ScreencopyHandler, ScreencopySessionData, ScreencopySessionDataExt, ScreencopyState};
use cctk::sctk::shm::{Shm, ShmHandler};
use cctk::toplevel_info::{ToplevelInfoHandler, ToplevelInfoState};
use cctk::wayland_client::protocol::{wl_buffer, wl_shm, wl_shm_pool};
use cctk::wayland_client::{Dispatch, WEnum, delegate_noop};
use cctk::wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1;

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
    /// At least one open window lives on this workspace.
    pub occupied: bool,
    /// Workspace urgency or background window attention (title change while not active).
    pub attention: bool,
}

#[derive(Debug, Clone)]
pub enum WaylandRequest {
    Activate(ExtWorkspaceHandleV1),
    /// Pin a workspace so the compositor keeps it and appends a fresh empty one after it.
    Pin(ExtWorkspaceHandleV1),
    /// Close a workspace from its preview card: ask the compositor to remove it and unpin it so an
    /// emptied, unpinned workspace is auto-removed.
    Remove(ExtWorkspaceHandleV1),
    /// Capture live workspace previews (workspace screencopy) for the preview popover.
    Capture(Vec<ExtWorkspaceHandleV1>),
}

#[derive(Debug, Clone)]
pub enum WaylandUpdate {
    Ready(calloop::channel::Sender<WaylandRequest>),
    Workspaces(Vec<WorkspaceEntry>),
    Preview { workspace: ExtWorkspaceHandleV1, width: u32, height: u32, rgba: Arc<[u8]> },
}

const CAPTURE_WAIT_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Default)] struct SessionInner { formats: Option<Formats>, res: Option<Result<(), WEnum<FailureReason>>>, transform: Option<WEnum<cctk::wayland_client::protocol::wl_output::Transform>> }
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

struct CaptureData { qh: QueueHandle<AppData>, conn: Connection, wl_shm: wl_shm::WlShm, capturer: Capturer }
impl CaptureData {
    /// Capture one workspace preview, downscaled to fit within 320x200 (straight RGBA).
    fn capture_workspace(&self, handle: ExtWorkspaceHandleV1) -> Option<(u32, u32, Vec<u8>)> {
        let fd = rustix::fs::memfd_create(c"aero-workspaces-preview", rustix::fs::MemfdFlags::CLOEXEC).ok()?;
        let (session, mut cl) = (Arc::new(Session::default()), CaptureCleanup { session: None, pool: None, buffer: None, conn: self.conn.clone() });
        let cs = self.capturer.create_session(&CaptureSource::Workspace(handle), CaptureOptions::empty(), &self.qh, SessionData { session: session.clone(), data: ScreencopySessionData::default() }).ok()?;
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
        // Workspace captures carry the output transform (Flipped180 on the winit/nested backend), so upright them first.
        let transform = session.inner.lock().unwrap().transform;
        let (w, h, upright) = aero_common::screencopy::upright_rgba_for_transform(&mmap, w, h, transform.unwrap_or(WEnum::Value(cctk::wayland_client::protocol::wl_output::Transform::Normal)))?;
        downscale_rgba_fit(&upright, w, h, 320, 200)
    }
}

/// Box-filter downscale keeping aspect ratio (never upscales).
pub fn downscale_rgba_fit(src: &[u8], sw: u32, sh: u32, mw: u32, mh: u32) -> Option<(u32, u32, Vec<u8>)> {
    if sw == 0 || sh == 0 || src.len() < sw as usize * sh as usize * 4 { return None; }
    let sc = (mw as f32 / sw as f32).min(mh as f32 / sh as f32).min(1.0);
    let (dw, dh) = (((sw as f32 * sc).round() as u32).max(1), ((sh as f32 * sc).round() as u32).max(1));
    let mut out = vec![0u8; (dw * dh * 4) as usize];
    for y in 0..dh {
        let (y0, y1) = ((y * sh / dh) as usize, (((y + 1) * sh / dh) as usize).max((y * sh / dh) as usize + 1).min(sh as usize));
        for x in 0..dw {
            let (x0, x1) = ((x * sw / dw) as usize, (((x + 1) * sw / dw) as usize).max((x * sw / dw) as usize + 1).min(sw as usize));
            let (mut acc, mut n) = ([0u32; 4], 0u32);
            for yy in y0..y1 { for xx in x0..x1 {
                let i = (yy * sw as usize + xx) * 4;
                for k in 0..4 { acc[k] += src[i + k] as u32; }
                n += 1;
            } }
            let o = ((y * dw + x) * 4) as usize;
            for k in 0..4 { out[o + k] = (acc[k] / n.max(1)) as u8; }
        }
    }
    Some((dw, dh, out))
}

struct AppData {
    exit: bool,
    tx: mpsc::Sender<WaylandUpdate>,
    output: OutputState,
    workspace: WorkspaceState,
    registry: RegistryState,
    last: Vec<WorkspaceEntry>,
    toplevel_info: Option<ToplevelInfoState>,
    screencopy: ScreencopyState,
    shm: Option<Shm>,
    qh: QueueHandle<AppData>,
    conn: Connection,
    /// Last seen title per toplevel, to spot background attention (title change on an inactive workspace).
    titles: HashMap<ExtForeignToplevelHandleV1, String>,
    attention: HashSet<ExtWorkspaceHandleV1>,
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
        let tops: Vec<_> = self.toplevel_info.as_ref().map(|t| t.toplevels().cloned().collect()).unwrap_or_default();
        let entries: Vec<WorkspaceEntry> = list.into_iter().map(|w| {
            let active = w.state.contains(ext_workspace_handle_v1::State::Active);
            let urgent = w.state.contains(ext_workspace_handle_v1::State::Urgent);
            // Same mapping as aero-tasks: a toplevel belongs to the workspaces in its workspace set;
            // sticky windows (or windows without workspace info) count on every workspace.
            let occupied = tops.iter().any(|t| t.workspace.contains(&w.handle) || t.workspace.is_empty()
                || t.state.contains(&cosmic_protocols::toplevel_info::v1::client::zcosmic_toplevel_handle_v1::State::Sticky));
            let attention = urgent || (!active && self.attention.contains(&w.handle));
            WorkspaceEntry { handle: w.handle.clone(), name: w.name.clone(), active, urgent, pinned: w.cosmic_state.contains(CosmicState::Pinned), occupied, attention }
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
impl ShmHandler for AppData { fn shm_state(&mut self) -> &mut Shm { self.shm.as_mut().expect("wl_shm bound") } }
impl ScreencopyHandler for AppData {
    fn screencopy_state(&mut self) -> &mut ScreencopyState { &mut self.screencopy }
    fn init_done(&mut self, _: &Connection, _: &QueueHandle<Self>, s: &CaptureSession, f: &Formats) { if let Some(d) = s.data::<SessionData>() { d.session.update(|x| x.formats = Some(f.clone())); } }
    fn ready(&mut self, _: &Connection, _: &QueueHandle<Self>, f: &CaptureFrame, frame: Frame) { if let Some(d) = f.data::<FrameData>() { d.session.update(|x| { x.transform = Some(frame.transform); x.res = Some(Ok(())); }); } }
    fn failed(&mut self, _: &Connection, _: &QueueHandle<Self>, f: &CaptureFrame, r: WEnum<FailureReason>) { if let Some(d) = f.data::<FrameData>() { d.session.update(|x| x.res = Some(Err(r))); } }
    fn stopped(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &CaptureSession) {}
}
impl Dispatch<wl_shm_pool::WlShmPool, ()> for AppData { fn event(_: &mut Self, _: &wl_shm_pool::WlShmPool, _: wl_shm_pool::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {} }
impl ToplevelInfoHandler for AppData {
    fn toplevel_info_state(&mut self) -> &mut ToplevelInfoState { self.toplevel_info.as_mut().expect("toplevel info bound") }
    fn new_toplevel(&mut self, _: &Connection, _: &QueueHandle<Self>, t: &ExtForeignToplevelHandleV1) {
        if let Some(i) = self.toplevel_info.as_ref().and_then(|s| s.info(t)) { self.titles.insert(t.clone(), i.title.clone()); }
        self.emit_workspaces();
    }
    fn update_toplevel(&mut self, _: &Connection, _: &QueueHandle<Self>, t: &ExtForeignToplevelHandleV1) {
        if let Some(i) = self.toplevel_info.as_ref().and_then(|s| s.info(t)).cloned() {
            let changed = self.titles.get(t).is_some_and(|old| *old != i.title);
            self.titles.insert(t.clone(), i.title.clone());
            if changed {
                let active: Vec<_> = self.workspace.workspaces().filter(|w| w.state.contains(ext_workspace_handle_v1::State::Active)).map(|w| w.handle.clone()).collect();
                for ws in &i.workspace { if !active.contains(ws) { self.attention.insert(ws.clone()); } }
            }
        }
        self.emit_workspaces();
    }
    fn toplevel_closed(&mut self, _: &Connection, _: &QueueHandle<Self>, t: &ExtForeignToplevelHandleV1) { self.titles.remove(t); self.emit_workspaces(); }
}

impl WorkspaceHandler for AppData {
    fn workspace_state(&mut self) -> &mut WorkspaceState { &mut self.workspace }
    fn done(&mut self) {
        // Attention clears once the workspace becomes active.
        let active: Vec<_> = self.workspace.workspaces().filter(|w| w.state.contains(ext_workspace_handle_v1::State::Active)).map(|w| w.handle.clone()).collect();
        self.attention.retain(|w| !active.contains(w));
        self.emit_workspaces();
    }
}
cctk::sctk::delegate_output!(AppData);
cctk::sctk::delegate_registry!(AppData);
cctk::delegate_workspace!(AppData);
cctk::sctk::delegate_shm!(AppData);
cctk::delegate_toplevel_info!(AppData);
cctk::delegate_screencopy!(AppData);
delegate_noop!(AppData: ignore wl_buffer::WlBuffer);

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
    let shm = Shm::bind(&globals, &qh).ok();
    let toplevel_info = ToplevelInfoState::try_new(&reg, &qh);
    let mut data = AppData { exit: false, tx, output: OutputState::new(&globals, &qh), workspace: WorkspaceState::new(&reg, &qh), registry: reg, last: Vec::new(),
        toplevel_info: None, screencopy: ScreencopyState::new(&globals, &qh), shm, qh: qh.clone(), conn: conn.clone(), titles: HashMap::new(), attention: HashSet::new() };
    data.toplevel_info = toplevel_info;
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
                WaylandRequest::Remove(ws) => {
                    ws.remove();
                    if let Some(c) = st.workspace.workspace_info(&ws).and_then(|w| w.cosmic_handle.clone()) { c.unpin(); }
                }
                WaylandRequest::Capture(list) => {
                    let Some(shm) = st.shm.as_ref() else { return };
                    for ws in list {
                        let (mut tx, cap) = (st.tx.clone(), CaptureData { qh: st.qh.clone(), conn: st.conn.clone(), wl_shm: shm.wl_shm().clone(), capturer: st.screencopy.capturer().clone() });
                        std::thread::spawn(move || if let Some((width, height, rgba)) = cap.capture_workspace(ws.clone()) {
                            let _ = futures::executor::block_on(tx.send(WaylandUpdate::Preview { workspace: ws, width, height, rgba: Arc::from(rgba) }));
                        });
                    }
                    return;
                }
            }
            mgr.commit();
        }
    }).is_err() { return; }
    while !data.exit && el.dispatch(Some(Duration::from_secs(3600)), &mut data).is_ok() {}
}
