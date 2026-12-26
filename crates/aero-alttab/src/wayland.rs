// SPDX-License-Identifier: GPL-3.0-only
//! Wayland side of the resident Alt-Tab daemon: tracks toplevels through `zcosmic_toplevel_info_v1`,
//! activates / minimizes through `zcosmic_toplevel_manager_v1`, captures thumbnails through the shared
//! `aero_common::screencopy` capturer, and receives `--next` / `--prev` triggers on a Unix socket.
//! The event loop blocks while idle, so the daemon costs no CPU or GPU until a trigger arrives.

use std::collections::HashMap;
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::Arc;

use aero_common::screencopy::{CaptureFrameData, CaptureSessionData, ThumbnailCapturer};
use cctk::screencopy::{CaptureFrame, CaptureSession, FailureReason, Formats, Frame, ScreencopyHandler, ScreencopyState};
use cctk::sctk::reexports::calloop::generic::Generic;
use cctk::sctk::reexports::{calloop, calloop_wayland_source::WaylandSource};
use cctk::sctk::registry::{ProvidesRegistryState, RegistryState};
use cctk::sctk::seat::{SeatHandler, SeatState};
use cctk::sctk::shm::{Shm, ShmHandler};
use cctk::toplevel_info::{ToplevelInfo, ToplevelInfoHandler, ToplevelInfoState};
use cctk::toplevel_management::{ToplevelManagerHandler, ToplevelManagerState};
use cctk::wayland_client::protocol::{wl_buffer, wl_seat::WlSeat, wl_shm_pool};
use cctk::wayland_client::{Connection, Dispatch, QueueHandle, WEnum, delegate_noop, globals::registry_queue_init};
use cctk::wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1;
use cosmic_protocols::toplevel_info::v1::client::zcosmic_toplevel_handle_v1::{self, ZcosmicToplevelHandleV1};
use cosmic_protocols::toplevel_management::v1::client::zcosmic_toplevel_manager_v1;
use futures::{SinkExt, channel::mpsc};

use crate::ipc;
use crate::mru::Dir;

/// Thumbnail capture bounds for Alt-Tab tiles (captured once per open, downscaled by the shared capturer).
pub const ALTTAB_THUMB_W: u32 = 320;
pub const ALTTAB_THUMB_H: u32 = 200;

#[derive(Debug, Clone)]
pub struct WinInfo { pub id: String, pub app_id: String, pub title: String, pub activated: bool, }

impl WinInfo {
    fn from_toplevel(i: &ToplevelInfo) -> Self {
        Self {
            id: i.identifier.clone(), app_id: i.app_id.clone(), title: i.title.clone(),
            activated: i.state.contains(&zcosmic_toplevel_handle_v1::State::Activated),
            
        }
    }
}

#[derive(Debug, Clone)]
pub enum WaylandRequest {
    Activate(String),
    /// Minimize every non-minimized window (Windows 7 Alt-Tab "Desktop" tile).
    ShowDesktop,
    Capture(Vec<String>),
}

#[derive(Debug, Clone)]
pub enum WaylandUpdate {
    Ready(calloop::channel::Sender<WaylandRequest>),
    Window(WinInfo),
    Closed(String),
    Trigger(Dir),
    Thumbnail { id: String, width: u32, height: u32, rgba: Arc<[u8]> },
}

struct AppData {
    exit: bool, tx: mpsc::Sender<WaylandUpdate>, qh: QueueHandle<Self>, conn: Connection,
    screencopy: ScreencopyState, shm: Shm, registry: RegistryState,
    toplevel_info: ToplevelInfoState, toplevel_mgr: ToplevelManagerState, seat: SeatState,
    ids: HashMap<ExtForeignToplevelHandleV1, String>,
}

impl AppData {
    fn emit(&mut self, u: WaylandUpdate) { let _ = futures::executor::block_on(self.tx.send(u)); }
    fn find(&self, id: &str) -> Option<&ToplevelInfo> { self.toplevel_info.toplevels().find(|i| i.identifier == id) }
    fn cosmic_tl(&self, id: &str) -> Option<ZcosmicToplevelHandleV1> { self.find(id)?.cosmic_toplevel.clone() }
    fn note(&mut self, t: &ExtForeignToplevelHandleV1) {
        if let Some(i) = self.toplevel_info.info(t) {
            let w = WinInfo::from_toplevel(i);
            self.ids.insert(t.clone(), w.id.clone());
            self.emit(WaylandUpdate::Window(w));
        }
    }
}

impl ProvidesRegistryState for AppData { fn registry(&mut self) -> &mut RegistryState { &mut self.registry } cctk::sctk::registry_handlers!(); }
impl SeatHandler for AppData {
    fn seat_state(&mut self) -> &mut SeatState { &mut self.seat }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}
    fn new_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat, _: cctk::sctk::seat::Capability) {}
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat, _: cctk::sctk::seat::Capability) {}
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}
}
impl ToplevelInfoHandler for AppData {
    fn toplevel_info_state(&mut self) -> &mut ToplevelInfoState { &mut self.toplevel_info }
    fn new_toplevel(&mut self, _: &Connection, _: &QueueHandle<Self>, t: &ExtForeignToplevelHandleV1) { self.note(t); }
    fn update_toplevel(&mut self, _: &Connection, _: &QueueHandle<Self>, t: &ExtForeignToplevelHandleV1) { self.note(t); }
    fn toplevel_closed(&mut self, _: &Connection, _: &QueueHandle<Self>, t: &ExtForeignToplevelHandleV1) {
        if let Some(id) = self.ids.remove(t) { self.emit(WaylandUpdate::Closed(id)); }
    }
}
impl ToplevelManagerHandler for AppData {
    fn toplevel_manager_state(&mut self) -> &mut ToplevelManagerState { &mut self.toplevel_mgr }
    fn capabilities(&mut self, _: &Connection, _: &QueueHandle<Self>, _: Vec<WEnum<zcosmic_toplevel_manager_v1::ZcosmicToplelevelManagementCapabilitiesV1>>) {}
}
impl ShmHandler for AppData { fn shm_state(&mut self) -> &mut Shm { &mut self.shm } }
impl ScreencopyHandler for AppData {
    fn screencopy_state(&mut self) -> &mut ScreencopyState { &mut self.screencopy }
    fn init_done(&mut self, _: &Connection, _: &QueueHandle<Self>, s: &CaptureSession, f: &Formats) { if let Some(d) = s.data::<CaptureSessionData>() { d.note_formats(f); } }
    fn ready(&mut self, _: &Connection, _: &QueueHandle<Self>, f: &CaptureFrame, _: Frame) { if let Some(d) = f.data::<CaptureFrameData>() { d.note_ready(); } }
    fn failed(&mut self, _: &Connection, _: &QueueHandle<Self>, f: &CaptureFrame, r: WEnum<FailureReason>) { if let Some(d) = f.data::<CaptureFrameData>() { d.note_failed(r); } }
    fn stopped(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &CaptureSession) {}
}
impl Dispatch<wl_shm_pool::WlShmPool, ()> for AppData { fn event(_: &mut Self, _: &wl_shm_pool::WlShmPool, _: wl_shm_pool::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {} }

cctk::sctk::delegate_shm!(AppData); cctk::sctk::delegate_seat!(AppData); cctk::sctk::delegate_registry!(AppData);
cctk::delegate_toplevel_info!(AppData); cctk::delegate_toplevel_manager!(AppData); cctk::delegate_screencopy!(AppData);
delegate_noop!(AppData: ignore wl_buffer::WlBuffer);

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

fn handle_trigger_client(stream: UnixStream, st: &mut AppData) {
    for dir in ipc::read_triggers(&stream) { st.emit(WaylandUpdate::Trigger(dir)); }
}

fn run_wayland_loop(tx: mpsc::Sender<WaylandUpdate>, rx: calloop::channel::Channel<WaylandRequest>) {
    let Some(conn) = aero_common::connect_privileged_wayland() else { tracing::error!("aero-alttab: Wayland connect failed"); return; };
    let Ok((globals, mut eq)) = registry_queue_init::<AppData>(&conn) else { tracing::error!("aero-alttab: registry_queue_init failed"); return; };
    let (qh, reg) = (eq.handle(), RegistryState::new(&globals));
    let Ok(shm) = Shm::bind(&globals, &qh) else { tracing::error!("aero-alttab: wl_shm bind failed"); return; };
    let mut app_data = AppData {
        exit: false, tx, conn: conn.clone(), shm, screencopy: ScreencopyState::new(&globals, &qh),
        seat: SeatState::new(&globals, &qh), toplevel_info: ToplevelInfoState::new(&reg, &qh),
        toplevel_mgr: ToplevelManagerState::new(&reg, &qh), qh, registry: reg, ids: HashMap::new(),
    };
    for _ in 0..3 { let _ = eq.roundtrip(&mut app_data); }
    let _ = conn.flush();

    let Ok(mut el) = calloop::EventLoop::<AppData>::try_new() else { return };
    let h = el.handle();
    if WaylandSource::new(conn, eq).insert(h.clone()).is_err() { return; }
    if let Some(sock) = ipc::socket_path() {
        let _ = std::fs::remove_file(&sock);
        if let Ok(l) = UnixListener::bind(&sock) {
            let _ = l.set_nonblocking(true);
            let _ = h.insert_source(Generic::new(l, calloop::Interest::READ, calloop::Mode::Level), |_, l, st| {
                let l = unsafe { l.get_mut() };
                while let Ok((s, _)) = l.accept() { handle_trigger_client(s, st); }
                Ok(calloop::PostAction::Continue)
            });
        } else { tracing::error!("aero-alttab: cannot bind {}", sock.display()); }
    }
    if h.insert_source(rx, |ev, (), st| match ev {
        calloop::channel::Event::Closed => st.exit = true,
        calloop::channel::Event::Msg(req) => match req {
            WaylandRequest::Activate(id) => {
                if let (Some(seat), Some(ct)) = (st.seat.seats().next(), st.cosmic_tl(&id)) {
                    st.toplevel_mgr.manager.unset_minimized(&ct);
                    st.toplevel_mgr.manager.activate(&ct, &seat);
                }
            }
            WaylandRequest::ShowDesktop => {
                let targets: Vec<_> = st.toplevel_info.toplevels()
                    .filter(|i| !i.state.contains(&zcosmic_toplevel_handle_v1::State::Minimized))
                    .filter_map(|i| i.cosmic_toplevel.clone()).collect();
                for ct in targets { st.toplevel_mgr.manager.set_minimized(&ct); }
            }
            WaylandRequest::Capture(ids) => {
                let handles: Vec<_> = ids.into_iter().filter_map(|id| st.find(&id).map(|i| (id, i.foreign_toplevel.clone()))).collect();
                let (mut tx, cap) = (st.tx.clone(), ThumbnailCapturer { qh: st.qh.clone(), conn: st.conn.clone(), wl_shm: st.shm.wl_shm().clone(), capturer: st.screencopy.capturer().clone() });
                std::thread::spawn(move || {
                    for (id, handle) in handles {
                        if let Some((width, height, rgba)) = cap.capture_toplevel(handle, ALTTAB_THUMB_W, ALTTAB_THUMB_H) {
                            let _ = futures::executor::block_on(tx.send(WaylandUpdate::Thumbnail { id, width, height, rgba: Arc::from(rgba) }));
                        }
                    }
                });
            }
        },
    }).is_err() { return; }
    while !app_data.exit && el.dispatch(None, &mut app_data).is_ok() {}
}
