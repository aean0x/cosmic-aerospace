// SPDX-License-Identifier: GPL-3.0-only
//! Wayland side of the resident Alt-Tab daemon: tracks toplevels through `zcosmic_toplevel_info_v1`,
//! activates / minimizes through `zcosmic_toplevel_manager_v1`, captures thumbnails through the shared
//! `aero_common::screencopy` capturer, and receives `--next` / `--prev` triggers on a Unix socket.
//! The event loop blocks while idle, so the daemon costs no CPU or GPU until a trigger arrives.

use std::collections::HashMap;
use std::os::unix::net::UnixStream;
use std::sync::Arc;

use aero_common::screencopy::ThumbnailCapturer;
use cctk::screencopy::ScreencopyState;
use cctk::sctk::reexports::{calloop, calloop_wayland_source::WaylandSource};
use cctk::sctk::registry::{ProvidesRegistryState, RegistryState};
use cctk::sctk::seat::{SeatHandler, SeatState};
use cctk::sctk::shm::{Shm, ShmHandler};
use cctk::toplevel_info::{ToplevelInfo, ToplevelInfoHandler, ToplevelInfoState};
use cctk::toplevel_management::ToplevelManagerState;
use cctk::wayland_client::protocol::wl_seat::WlSeat;
use cctk::wayland_client::{Connection, QueueHandle, globals::registry_queue_init};
use cctk::wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1;
use cctk::wayland_protocols::wp::linux_dmabuf::zv1::client::zwp_linux_dmabuf_v1::ZwpLinuxDmabufV1;
use cosmic_protocols::toplevel_info::v1::client::zcosmic_toplevel_handle_v1::{self, ZcosmicToplevelHandleV1};
use futures::{SinkExt, channel::mpsc};

use crate::ipc;
use crate::mru::Dir;

/// Thumbnail capture bounds for Alt-Tab tiles (shared with Workspaces previews).
pub use aero_common::preview_layout::{PREVIEW_CAPTURE_H as ALTTAB_THUMB_H, PREVIEW_CAPTURE_W as ALTTAB_THUMB_W};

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
    screencopy: ScreencopyState, shm: Shm,
    dmabuf: Option<ZwpLinuxDmabufV1>, registry: RegistryState,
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
impl ShmHandler for AppData { fn shm_state(&mut self) -> &mut Shm { &mut self.shm } }

cctk::sctk::delegate_shm!(AppData); cctk::sctk::delegate_seat!(AppData); cctk::sctk::delegate_registry!(AppData);
cctk::delegate_toplevel_info!(AppData);
aero_common::impl_empty_toplevel_manager_boilerplate!(AppData, toplevel_mgr);
aero_common::impl_screencopy_boilerplate!(AppData);

pub fn subscription() -> cosmic::iced::Subscription<WaylandUpdate> {
    aero_common::spawn_wayland_subscription::<AppData, _, _>(64, WaylandUpdate::Ready, run_wayland_loop)
}

fn handle_trigger_client(stream: UnixStream, st: &mut AppData) {
    for dir in ipc::read_triggers(&stream) { st.emit(WaylandUpdate::Trigger(dir)); }
}

fn run_wayland_loop(tx: mpsc::Sender<WaylandUpdate>, rx: calloop::channel::Channel<WaylandRequest>) {
    let Some(conn) = aero_common::connect_privileged_wayland() else { tracing::error!("aero-alttab: Wayland connect failed"); return; };
    let Ok((globals, mut eq)) = registry_queue_init::<AppData>(&conn) else { tracing::error!("aero-alttab: registry_queue_init failed"); return; };
    let (qh, reg) = (eq.handle(), RegistryState::new(&globals));
    let Ok(shm) = Shm::bind(&globals, &qh) else { tracing::error!("aero-alttab: wl_shm bind failed"); return; };
    let dmabuf = globals.bind::<ZwpLinuxDmabufV1, _, _>(&qh, 2..=5, ()).ok();
    let mut app_data = AppData {
        exit: false, tx, conn: conn.clone(), shm, dmabuf, screencopy: ScreencopyState::new(&globals, &qh),
        seat: SeatState::new(&globals, &qh), toplevel_info: ToplevelInfoState::new(&reg, &qh),
        toplevel_mgr: ToplevelManagerState::new(&reg, &qh), qh, registry: reg, ids: HashMap::new(),
    };
    for _ in 0..3 { let _ = eq.roundtrip(&mut app_data); }
    let _ = conn.flush();

    let Ok(mut el) = calloop::EventLoop::<AppData>::try_new() else { return };
    let h = el.handle();
    if WaylandSource::new(conn, eq).insert(h.clone()).is_err() { return; }
    if let Some(sock) = ipc::socket_path()
        && let Err(err) = aero_common::peek::insert_unix_listener_source(&h, &sock, handle_trigger_client)
    {
        tracing::error!("aero-alttab: cannot bind {}: {err}", sock.display());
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
            WaylandRequest::Capture(ids) => {
                let handles: Vec<_> = ids.into_iter().filter_map(|id| st.find(&id).map(|i| (id, i.foreign_toplevel.clone()))).collect();
                let (mut tx, cap) = (st.tx.clone(), ThumbnailCapturer { qh: st.qh.clone(), conn: st.conn.clone(), wl_shm: st.shm.wl_shm().clone(), dmabuf: st.dmabuf.clone(), capturer: st.screencopy.capturer().clone() });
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
