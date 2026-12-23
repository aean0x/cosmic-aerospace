// SPDX-License-Identifier: GPL-3.0-only

use std::collections::HashSet;
use std::io::{BufRead, BufReader};
use std::os::fd::{AsFd, FromRawFd, RawFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use aero_common::peek::aero_tasks_slot_socket_path;
use cctk::screencopy::{
    CaptureFrame, CaptureOptions, CaptureSession, CaptureSource, Capturer, FailureReason, Formats,
    Frame, ScreencopyFrameData, ScreencopyFrameDataExt, ScreencopyHandler, ScreencopySessionData,
    ScreencopySessionDataExt, ScreencopyState,
};
use cctk::sctk::output::{OutputHandler, OutputState};
use cctk::sctk::registry::{ProvidesRegistryState, RegistryState};
use cctk::sctk::reexports::calloop::generic::Generic;
use cctk::sctk::reexports::{calloop, calloop_wayland_source::WaylandSource};
use cctk::sctk::seat::{SeatHandler, SeatState};
use cctk::sctk::shm::{Shm, ShmHandler};
use cctk::toplevel_info::{ToplevelInfo, ToplevelInfoHandler, ToplevelInfoState};
use cctk::toplevel_management::{ToplevelManagerHandler, ToplevelManagerState};
use cctk::wayland_client::protocol::{
    wl_buffer, wl_output::WlOutput, wl_seat::WlSeat, wl_shm, wl_shm::WlShm, wl_shm_pool,
};
use cctk::wayland_client::{
    Connection, Dispatch, QueueHandle, WEnum, delegate_noop, globals::registry_queue_init,
};
use cctk::wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1;
use cctk::wayland_protocols::ext::workspace::v1::client::ext_workspace_handle_v1::{
    self, ExtWorkspaceHandleV1,
};
use cctk::workspace::{WorkspaceHandler, WorkspaceState};
use cosmic_protocols::toplevel_info::v1::client::zcosmic_toplevel_handle_v1::ZcosmicToplevelHandleV1;
use cosmic_protocols::toplevel_management::v1::client::zcosmic_toplevel_manager_v1;
use futures::{SinkExt, channel::mpsc};

use crate::thumbnail::downscale_rgba_fit;

#[derive(Debug, Clone)]
pub enum WaylandRequest {
    Activate(ExtForeignToplevelHandleV1),
    Restore(ExtForeignToplevelHandleV1),
    Minimize(ExtForeignToplevelHandleV1),
    Maximize(ExtForeignToplevelHandleV1),
    Close(ExtForeignToplevelHandleV1),
    CaptureOnce(Vec<ExtForeignToplevelHandleV1>),
}

#[derive(Debug, Clone)]
pub enum WaylandUpdate {
    Ready(calloop::channel::Sender<WaylandRequest>),
    Add(ToplevelInfo),
    Update(ToplevelInfo),
    Remove(ExtForeignToplevelHandleV1),
    Thumbnail {
        handle: ExtForeignToplevelHandleV1,
        width: u32,
        height: u32,
        rgba: Arc<[u8]>,
    },
    OutputWidth(u32),
    Workspaces {
        active: HashSet<ExtWorkspaceHandleV1>,
        urgent: HashSet<ExtWorkspaceHandleV1>,
    },
    ActivateSlot(usize),
}

/// Upper bound on how long a thumbnail capture waits for the compositor to answer
/// before giving up and tearing the capture session down.
const CAPTURE_WAIT_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Default)]
struct SessionInner {
    formats: Option<Formats>,
    res: Option<Result<(), WEnum<FailureReason>>>,
}

#[derive(Default)]
struct Session {
    condvar: Condvar,
    inner: Mutex<SessionInner>,
}

#[derive(Default)]
struct SessionData {
    session: Arc<Session>,
    session_data: ScreencopySessionData,
}

struct FrameData {
    frame_data: ScreencopyFrameData,
    session: Arc<Session>,
}

impl Session {
    fn for_session(session: &CaptureSession) -> Option<&Self> {
        Some(&session.data::<SessionData>()?.session)
    }

    fn update<F: FnOnce(&mut SessionInner)>(&self, f: F) {
        f(&mut self.inner.lock().unwrap());
        self.condvar.notify_all();
    }

    /// Waits until the predicate is false, returning None if the capture stalls for
    /// longer than the capture timeout so a blocked capture thread never leaks forever.
    fn wait_while<F: FnMut(&SessionInner) -> bool>(
        &self,
        mut f: F,
    ) -> Option<MutexGuard<'_, SessionInner>> {
        self.wait_while_timeout(&mut f, CAPTURE_WAIT_TIMEOUT)
    }

    fn wait_while_timeout<F: FnMut(&SessionInner) -> bool>(
        &self,
        mut f: F,
        timeout: Duration,
    ) -> Option<MutexGuard<'_, SessionInner>> {
        let deadline = Instant::now() + timeout;
        let mut guard = self.inner.lock().unwrap();
        while f(&guard) {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return None;
            }
            guard = self.condvar.wait_timeout(guard, remaining).unwrap().0;
        }
        Some(guard)
    }
}

/// Owns a capture session plus any SHM pool/buffer created for it and destroys all of
/// them when dropped, so every early return, error, or timeout cleans up the protocol
/// objects. The screencopy frame only holds a weak reference to the session, so dropping
/// the single strong handle here sends the session destroy request.
struct CaptureCleanup {
    session: Option<CaptureSession>,
    pool: Option<wl_shm_pool::WlShmPool>,
    buffer: Option<wl_buffer::WlBuffer>,
    conn: Connection,
}

impl Drop for CaptureCleanup {
    fn drop(&mut self) {
        if let Some(buffer) = self.buffer.take() {
            buffer.destroy();
        }
        if let Some(pool) = self.pool.take() {
            pool.destroy();
        }
        // Dropping the last CaptureSession handle destroys the protocol session.
        drop(self.session.take());
        let _ = self.conn.flush();
    }
}

impl ScreencopySessionDataExt for SessionData {
    fn screencopy_session_data(&self) -> &ScreencopySessionData {
        &self.session_data
    }
}

impl ScreencopyFrameDataExt for FrameData {
    fn screencopy_frame_data(&self) -> &ScreencopyFrameData {
        &self.frame_data
    }
}

struct CaptureData {
    qh: QueueHandle<AppData>,
    conn: Connection,
    wl_shm: WlShm,
    capturer: Capturer,
}

impl CaptureData {
    /// Hover-scoped single-frame SHM `Abgr8888` capture; tears down pool, buffer, and
    /// `CaptureSession` immediately when done so idle overhead is strictly 0%.
    fn capture_thumbnail(&self, handle: ExtForeignToplevelHandleV1) -> Option<(u32, u32, Vec<u8>)> {
        let fd =
            rustix::fs::memfd_create(c"aero-tasks-thumb", rustix::fs::MemfdFlags::CLOEXEC).ok()?;
        let session = Arc::new(Session::default());
        let mut cleanup = CaptureCleanup {
            session: None,
            pool: None,
            buffer: None,
            conn: self.conn.clone(),
        };
        let capture_session = self
            .capturer
            .create_session(
                &CaptureSource::Toplevel(handle),
                CaptureOptions::empty(),
                &self.qh,
                SessionData {
                    session: session.clone(),
                    session_data: ScreencopySessionData::default(),
                },
            )
            .ok()?;
        cleanup.session = Some(capture_session.clone());
        let _ = self.conn.flush();

        let formats = session
            .wait_while(|data| data.formats.is_none())?
            .formats
            .take()?;
        let (width, height) = formats.buffer_size;
        if width == 0 || height == 0 || !formats.shm_formats.contains(&wl_shm::Format::Abgr8888) {
            return None;
        }

        let buf_len = width.checked_mul(height)?.checked_mul(4)?;
        rustix::fs::ftruncate(&fd, buf_len.into()).ok()?;

        let pool = self
            .wl_shm
            .create_pool(fd.as_fd(), buf_len as i32, &self.qh, ());
        cleanup.pool = Some(pool.clone());
        let buffer = pool.create_buffer(
            0,
            width as i32,
            height as i32,
            (width * 4) as i32,
            wl_shm::Format::Abgr8888,
            &self.qh,
            (),
        );
        cleanup.buffer = Some(buffer.clone());

        capture_session.capture(
            &buffer,
            &[],
            &self.qh,
            FrameData {
                frame_data: ScreencopyFrameData::default(),
                session: session.clone(),
            },
        );
        let _ = self.conn.flush();

        let res = session.wait_while(|data| data.res.is_none())?.res.take()?;
        drop(cleanup);

        if res.is_err() {
            return None;
        }
        let mmap = unsafe { memmap2::Mmap::map(&fd.as_fd()).ok()? };
        downscale_rgba_fit(&mmap, width, height, 220, 140)
    }
}

struct AppData {
    exit: bool,
    tx: mpsc::Sender<WaylandUpdate>,
    queue_handle: QueueHandle<Self>,
    conn: Connection,
    screencopy_state: ScreencopyState,
    shm_state: Shm,
    output_state: OutputState,
    workspace_state: WorkspaceState,
    registry_state: RegistryState,
    toplevel_info_state: ToplevelInfoState,
    toplevel_manager_state: ToplevelManagerState,
    seat_state: SeatState,
    last_emitted_width: Option<u32>,
}

impl AppData {
    fn cosmic_toplevel(
        &self,
        handle: &ExtForeignToplevelHandleV1,
    ) -> Option<ZcosmicToplevelHandleV1> {
        self.toplevel_info_state
            .info(handle)?
            .cosmic_toplevel
            .clone()
    }

    fn emit_output_width(&mut self) {
        let target_name = std::env::var("COSMIC_PANEL_OUTPUT")
            .ok()
            .filter(|s| !s.trim().is_empty());
        let mut chosen: Option<u32> = None;
        for output in self.output_state.outputs() {
            let Some(info) = self.output_state.info(&output) else {
                continue;
            };
            // Prefer exact xdg_output logical_size (handles fractional scaling like 1.25x/1.5x
            // accurately instead of integer wl_output scale_factor division).
            let w = info
                .logical_size
                .map(|(w, _)| w.max(0) as u32)
                .filter(|&w| w > 0)
                .or_else(|| {
                    let scale = info.scale_factor.max(1);
                    info.modes
                        .iter()
                        .find(|m| m.current)
                        .or_else(|| info.modes.first())
                        .map(|m| (m.dimensions.0 / scale).max(0) as u32)
                });
            let Some(w) = w.filter(|&w| w > 0) else {
                continue;
            };
            if let Some(want) = &target_name
                && info.name.as_deref() == Some(want.as_str())
            {
                chosen = Some(w);
                break;
            }
            chosen = Some(chosen.map_or(w, |prev| prev.max(w)));
        }
        if let Some(w) = chosen
            && self.last_emitted_width != Some(w)
        {
            self.last_emitted_width = Some(w);
            let _ = futures::executor::block_on(self.tx.send(WaylandUpdate::OutputWidth(w)));
        }
    }

    fn emit_workspaces(&mut self) {
        let mut active = HashSet::new();
        let mut urgent = HashSet::new();
        for ws in self.workspace_state.workspaces() {
            if ws.state.contains(ext_workspace_handle_v1::State::Active) {
                active.insert(ws.handle.clone());
            }
            if ws.state.contains(ext_workspace_handle_v1::State::Urgent) {
                urgent.insert(ws.handle.clone());
            }
        }
        let _ =
            futures::executor::block_on(self.tx.send(WaylandUpdate::Workspaces { active, urgent }));
    }
}

impl ProvidesRegistryState for AppData {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    cctk::sctk::registry_handlers!(OutputState);
}

impl OutputHandler for AppData {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {
        self.emit_output_width();
    }
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {
        self.emit_output_width();
    }
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {
        self.last_emitted_width = None;
        self.emit_output_width();
    }
}

impl WorkspaceHandler for AppData {
    fn workspace_state(&mut self) -> &mut WorkspaceState {
        &mut self.workspace_state
    }
    fn done(&mut self) {
        self.emit_workspaces();
    }
}

impl SeatHandler for AppData {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}
    fn new_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: WlSeat,
        _: cctk::sctk::seat::Capability,
    ) {
    }
    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: WlSeat,
        _: cctk::sctk::seat::Capability,
    ) {
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}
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
            let _ = futures::executor::block_on(self.tx.send(WaylandUpdate::Add(info.clone())));
        }
    }
    fn update_toplevel(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        toplevel: &ExtForeignToplevelHandleV1,
    ) {
        if let Some(info) = self.toplevel_info_state.info(toplevel) {
            let _ = futures::executor::block_on(self.tx.send(WaylandUpdate::Update(info.clone())));
        }
    }
    fn toplevel_closed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        toplevel: &ExtForeignToplevelHandleV1,
    ) {
        let _ = futures::executor::block_on(self.tx.send(WaylandUpdate::Remove(toplevel.clone())));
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

impl ShmHandler for AppData {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm_state
    }
}

impl ScreencopyHandler for AppData {
    fn screencopy_state(&mut self) -> &mut ScreencopyState {
        &mut self.screencopy_state
    }
    fn init_done(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        session: &CaptureSession,
        formats: &Formats,
    ) {
        if let Some(s) = Session::for_session(session) {
            s.update(|data| {
                data.formats = Some(formats.clone());
            });
        }
    }
    fn ready(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        screencopy_frame: &CaptureFrame,
        _: Frame,
    ) {
        if let Some(fd) = screencopy_frame.data::<FrameData>() {
            fd.session.update(|data| {
                data.res = Some(Ok(()));
            });
        }
    }
    fn failed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        screencopy_frame: &CaptureFrame,
        reason: WEnum<FailureReason>,
    ) {
        if let Some(fd) = screencopy_frame.data::<FrameData>() {
            fd.session.update(|data| {
                data.res = Some(Err(reason));
            });
        }
    }
    fn stopped(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &CaptureSession) {}
}

impl Dispatch<wl_shm_pool::WlShmPool, ()> for AppData {
    fn event(
        _: &mut Self,
        _: &wl_shm_pool::WlShmPool,
        _: wl_shm_pool::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

cctk::sctk::delegate_output!(AppData);
cctk::sctk::delegate_shm!(AppData);
cctk::sctk::delegate_seat!(AppData);
cctk::sctk::delegate_registry!(AppData);
cctk::delegate_workspace!(AppData);
cctk::delegate_toplevel_info!(AppData);
cctk::delegate_toplevel_manager!(AppData);
cctk::delegate_screencopy!(AppData);
delegate_noop!(AppData: ignore wl_buffer::WlBuffer);

pub fn subscription() -> cosmic::iced::Subscription<WaylandUpdate> {
    cosmic::iced::Subscription::run_with(std::any::TypeId::of::<AppData>(), |_| {
        cosmic::iced::stream::channel(64, |mut output: mpsc::Sender<WaylandUpdate>| async move {
            let (req_tx, req_rx) = calloop::channel::channel::<WaylandRequest>();
            let _ = output.send(WaylandUpdate::Ready(req_tx)).await;
            std::thread::spawn(move || run_wayland_loop(output, req_rx));
            futures::future::pending::<()>().await;
        })
    })
}

fn handle_slot_ipc_client(stream: UnixStream, state: &mut AppData) {
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_millis(50)));
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    while reader.read_line(&mut line).unwrap_or(0) > 0 {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("slot ") {
            if let Ok(slot) = rest.trim().parse::<usize>()
                && (1..=9).contains(&slot)
            {
                let _ =
                    futures::executor::block_on(state.tx.send(WaylandUpdate::ActivateSlot(slot)));
            }
        }
        line.clear();
    }
}

fn run_wayland_loop(
    tx: mpsc::Sender<WaylandUpdate>,
    rx: calloop::channel::Channel<WaylandRequest>,
) {
    let socket = std::env::var("X_PRIVILEGED_WAYLAND_SOCKET")
        .ok()
        .and_then(|fd| fd.parse::<RawFd>().ok())
        .map(|fd| unsafe { UnixStream::from_raw_fd(fd) });

    let conn = match socket {
        Some(s) => match Connection::from_socket(s) {
            Ok(c) => c,
            Err(err) => {
                tracing::error!(?err, "aero-tasks: failed to open privileged Wayland socket");
                return;
            }
        },
        None => match Connection::connect_to_env() {
            Ok(c) => c,
            Err(err) => {
                tracing::error!(?err, "aero-tasks: failed to connect to Wayland display");
                return;
            }
        },
    };

    let Ok((globals, mut event_queue)) = registry_queue_init::<AppData>(&conn) else {
        tracing::error!("aero-tasks: registry_queue_init failed");
        return;
    };
    let qh = event_queue.handle();

    let registry_state = RegistryState::new(&globals);
    let screencopy_state = ScreencopyState::new(&globals, &qh);
    let Ok(shm_state) = Shm::bind(&globals, &qh) else {
        tracing::error!("aero-tasks: failed to bind wl_shm");
        return;
    };

    let mut app_data = AppData {
        exit: false,
        tx,
        conn: conn.clone(),
        shm_state,
        output_state: OutputState::new(&globals, &qh),
        workspace_state: WorkspaceState::new(&registry_state, &qh),
        screencopy_state,
        seat_state: SeatState::new(&globals, &qh),
        toplevel_info_state: ToplevelInfoState::new(&registry_state, &qh),
        toplevel_manager_state: ToplevelManagerState::new(&registry_state, &qh),
        queue_handle: qh,
        registry_state,
        last_emitted_width: None,
    };

    // Perform two initial Wayland roundtrips BEFORE entering calloop so wl_output,
    // zxdg_output_v1 (exact fractional logical_size), ext_workspace, and initial toplevels
    // are all populated from frame 0 without falling back to a hardcoded 1280px width.
    let _ = event_queue.roundtrip(&mut app_data);
    let _ = event_queue.roundtrip(&mut app_data);
    app_data.emit_output_width();
    app_data.emit_workspaces();
    let _ = conn.flush();

    let Ok(mut event_loop) = calloop::EventLoop::<AppData>::try_new() else {
        return;
    };
    let handle = event_loop.handle();
    if WaylandSource::new(conn, event_queue)
        .insert(handle.clone())
        .is_err()
    {
        return;
    }

    // Event-driven Unix socket listener for Win+1..9 (`aero-tasks --activate-slot N`) with 0.00% idle CPU.
    if let Some(sock_path) = aero_tasks_slot_socket_path() {
        let _ = std::fs::remove_file(&sock_path);
        if let Ok(listener) = UnixListener::bind(&sock_path) {
            let _ = listener.set_nonblocking(true);
            let _ = handle.insert_source(
                Generic::new(listener, calloop::Interest::READ, calloop::Mode::Level),
                |_, listener, state| {
                    // SAFETY: listener is never dropped inside the callback.
                    let listener = unsafe { listener.get_mut() };
                    loop {
                        match listener.accept() {
                            Ok((stream, _)) => handle_slot_ipc_client(stream, state),
                            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => break,
                            Err(_) => break,
                        }
                    }
                    Ok(calloop::PostAction::Continue)
                },
            );
        }
    }

    if handle
        .insert_source(rx, |event, (), state| match event {
            calloop::channel::Event::Msg(req) => match req {
                WaylandRequest::Activate(h) => {
                    if let Some(seat) = state.seat_state.seats().next()
                        && let Some(ct) = state.cosmic_toplevel(&h)
                    {
                        state.toplevel_manager_state.manager.activate(&ct, &seat);
                    }
                }
                WaylandRequest::Restore(h) => {
                    if let Some(ct) = state.cosmic_toplevel(&h) {
                        state.toplevel_manager_state.manager.unset_minimized(&ct);
                        state.toplevel_manager_state.manager.unset_maximized(&ct);
                        if let Some(seat) = state.seat_state.seats().next() {
                            state.toplevel_manager_state.manager.activate(&ct, &seat);
                        }
                    }
                }
                WaylandRequest::Minimize(h) => {
                    if let Some(ct) = state.cosmic_toplevel(&h) {
                        state.toplevel_manager_state.manager.set_minimized(&ct);
                    }
                }
                WaylandRequest::Maximize(h) => {
                    if let Some(ct) = state.cosmic_toplevel(&h) {
                        state.toplevel_manager_state.manager.unset_minimized(&ct);
                        state.toplevel_manager_state.manager.set_maximized(&ct);
                        if let Some(seat) = state.seat_state.seats().next() {
                            state.toplevel_manager_state.manager.activate(&ct, &seat);
                        }
                    }
                }
                WaylandRequest::Close(h) => {
                    if let Some(ct) = state.cosmic_toplevel(&h) {
                        state.toplevel_manager_state.manager.close(&ct);
                    }
                }
                WaylandRequest::CaptureOnce(handles) => {
                    for h in handles {
                        let mut tx = state.tx.clone();
                        let cap = CaptureData {
                            qh: state.queue_handle.clone(),
                            conn: state.conn.clone(),
                            wl_shm: state.shm_state.wl_shm().clone(),
                            capturer: state.screencopy_state.capturer().clone(),
                        };
                        std::thread::spawn(move || {
                            if let Some((width, height, rgba)) = cap.capture_thumbnail(h.clone()) {
                                let _ = futures::executor::block_on(tx.send(
                                    WaylandUpdate::Thumbnail {
                                        handle: h,
                                        width,
                                        height,
                                        rgba: Arc::from(rgba),
                                    },
                                ));
                            }
                        });
                    }
                }
            },
            calloop::channel::Event::Closed => {
                state.exit = true;
            }
        })
        .is_err()
    {
        return;
    }

    while !app_data.exit {
        if event_loop.dispatch(None, &mut app_data).is_err() {
            break;
        }
    }
}
