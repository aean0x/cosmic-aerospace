// SPDX-License-Identifier: GPL-3.0-only
use cosmic::cctk::sctk::compositor::{CompositorHandler, CompositorState, Region};
use cosmic::cctk::sctk::output::{OutputHandler, OutputState};
use cosmic::cctk::sctk::reexports::{calloop, calloop_wayland_source::WaylandSource};
use cosmic::cctk::sctk::registry::{ProvidesRegistryState, RegistryState};
use cosmic::cctk::sctk::seat::pointer::{BTN_LEFT, PointerEvent, PointerEventKind, PointerHandler};
use cosmic::cctk::sctk::seat::{Capability, SeatHandler, SeatState};
use cosmic::cctk::sctk::shell::WaylandSurface;
use cosmic::cctk::sctk::shell::wlr_layer::{
    Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
    LayerSurfaceConfigure,
};
use cosmic::cctk::sctk::shm::{Shm, ShmHandler, slot::SlotPool};
use cosmic::cctk::sctk::{
    delegate_compositor, delegate_layer, delegate_output, delegate_pointer, delegate_registry,
    delegate_seat, delegate_shm, registry_handlers,
};
use cosmic::cctk::wayland_client::globals::registry_queue_init;
use cosmic::cctk::wayland_client::protocol::{wl_output, wl_pointer, wl_seat, wl_shm, wl_surface};
use cosmic::cctk::wayland_client::{Connection, Proxy, QueueHandle};
use cosmic::iced::Subscription;
use futures::{SinkExt, channel::mpsc};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CornerAnchor {
    BottomRight,
    TopRight,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CornerGeometry {
    pub width: u32,
    pub height: u32,
    pub anchor: CornerAnchor,
}

impl CornerGeometry {
    pub fn is_active(&self) -> bool {
        self.width > 0 && self.height > 0 && self.anchor != CornerAnchor::None
    }

    pub fn layer_anchor(&self) -> Option<Anchor> {
        if !self.is_active() {
            return None;
        }
        match self.anchor {
            CornerAnchor::BottomRight => Some(Anchor::BOTTOM | Anchor::RIGHT),
            CornerAnchor::TopRight => Some(Anchor::TOP | Anchor::RIGHT),
            CornerAnchor::None => None,
        }
    }
}

#[derive(Debug, Clone)]
pub enum CornerCommand {
    Configure { geometry: CornerGeometry, output_name: String },
}

#[derive(Debug, Clone)]
pub enum CornerEvent {
    Ready(calloop::channel::Sender<CornerCommand>),
    Hover(bool),
    Press(bool),
    Click,
}

pub fn subscription() -> Subscription<CornerEvent> {
    struct CornerHitboxSub;
    Subscription::run_with(std::any::TypeId::of::<CornerHitboxSub>(), |_| {
        cosmic::iced::stream::channel(32, |mut tx: mpsc::Sender<CornerEvent>| async move {
            let (ctx, crx) = calloop::channel::channel();
            let _ = tx.send(CornerEvent::Ready(ctx)).await;
            std::thread::spawn(move || run_event_loop(tx, crx));
            futures::future::pending::<()>().await;
        })
    })
}

fn matches_output_name(target: &str, candidate: Option<&str>) -> bool {
    target.is_empty() || candidate == Some(target)
}

struct CornerSurface {
    output_id: Option<u32>,
    layer: LayerSurface,
    configured: bool,
    rendered: bool,
}

struct AppData {
    reg: RegistryState,
    comp: CompositorState,
    out: OutputState,
    seat: SeatState,
    shm: Shm,
    layer_shell: LayerShell,
    pool: SlotPool,
    ptrs: Vec<wl_pointer::WlPointer>,
    surfs: Vec<CornerSurface>,
    geom: CornerGeometry,
    output_name: String,
    hovered: bool,
    pressed: bool,
    tx: mpsc::Sender<CornerEvent>,
}

impl AppData {
    fn target_outputs(&self) -> Vec<(Option<u32>, Option<wl_output::WlOutput>)> {
        let all: Vec<_> = self.out.outputs().collect();
        if all.is_empty() {
            return if self.output_name.is_empty() { vec![(None, None)] } else { Vec::new() };
        }
        let chosen: Vec<_> = if self.output_name.is_empty() {
            all
        } else {
            all.into_iter()
                .filter(|o| {
                    let name = self.out.info(o).and_then(|i| i.name);
                    matches_output_name(&self.output_name, name.as_deref())
                })
                .collect()
        };
        chosen.into_iter().map(|o| (Some(o.id().protocol_id()), Some(o))).collect()
    }

    fn sync_surfaces(&mut self, qh: &QueueHandle<Self>) {
        if std::mem::take(&mut self.pressed) {
            let _ = self.tx.try_send(CornerEvent::Press(false));
        }
        if std::mem::take(&mut self.hovered) {
            let _ = self.tx.try_send(CornerEvent::Hover(false));
        }
        self.surfs.clear();
        let Some(anchor) = self.geom.layer_anchor() else {
            return;
        };
        for (oid, o) in self.target_outputs() {
            let s = self.comp.create_surface(qh);
            if let Ok(r) = Region::new(&self.comp) {
                r.add(0, 0, self.geom.width as i32, self.geom.height as i32);
                s.set_input_region(Some(r.wl_region()));
            }
            let l = self.layer_shell.create_layer_surface(
                qh,
                s,
                Layer::Top,
                Some("aero-show-desktop-corner"),
                o.as_ref(),
            );
            l.set_anchor(anchor);
            l.set_exclusive_zone(-1);
            l.set_keyboard_interactivity(KeyboardInteractivity::None);
            l.set_margin(0, 0, 0, 0);
            l.set_size(self.geom.width, self.geom.height);
            l.commit();
            self.surfs.push(CornerSurface {
                output_id: oid,
                layer: l,
                configured: false,
                rendered: false,
            });
        }
    }

    fn sync_if_outputs_changed(&mut self, qh: &QueueHandle<Self>) {
        if !self.geom.is_active() {
            return;
        }
        let desired: Vec<Option<u32>> = self.target_outputs().into_iter().map(|(id, _)| id).collect();
        let current: Vec<Option<u32>> = self.surfs.iter().map(|s| s.output_id).collect();
        if desired != current {
            self.sync_surfaces(qh);
        }
    }

    fn render_pending(&mut self) {
        if !self.geom.is_active() {
            return;
        }
        let (w, h) = (self.geom.width, self.geom.height);
        for e in self.surfs.iter_mut().filter(|s| s.configured && !s.rendered) {
            let Ok((buf, cv)) =
                self.pool.create_buffer(w as i32, h as i32, (w * 4) as i32, wl_shm::Format::Argb8888)
            else {
                continue;
            };
            cv.fill(0);
            let s = e.layer.wl_surface();
            if buf.attach_to(s).is_ok() {
                s.damage_buffer(0, 0, w as i32, h as i32);
                s.commit();
                e.rendered = true;
            }
        }
    }
}

fn run_event_loop(tx: mpsc::Sender<CornerEvent>, rx: calloop::channel::Channel<CornerCommand>) {
    let Some(conn) = aero_common::connect_host_wayland() else {
        tracing::warn!("aero-show-desktop corner-hitbox: host WAYLAND_DISPLAY unavailable");
        return;
    };
    let Ok((globals, eq)) = registry_queue_init(&conn) else { return };
    let Ok(mut el) = calloop::EventLoop::<AppData>::try_new() else { return };
    let (qh, h) = (eq.handle(), el.handle());
    let (Ok(comp), Ok(layer_shell), Ok(shm)) = (
        CompositorState::bind(&globals, &qh),
        LayerShell::bind(&globals, &qh),
        Shm::bind(&globals, &qh),
    ) else {
        return;
    };
    let Ok(pool) = SlotPool::new(64 * 64 * 4 * 2, &shm) else { return };
    if WaylandSource::new(conn, eq).insert(h.clone()).is_err() {
        return;
    }
    let qhc = qh.clone();
    let _ = h.insert_source(rx, move |ev, _, st: &mut AppData| {
        let calloop::channel::Event::Msg(CornerCommand::Configure { geometry, output_name }) = ev
        else {
            return;
        };
        let changed = st.geom != geometry || st.output_name != output_name;
        st.geom = geometry;
        st.output_name = output_name;
        if changed || (st.surfs.is_empty() && st.geom.is_active()) {
            st.sync_surfaces(&qhc);
        }
    });
    let mut data = AppData {
        reg: RegistryState::new(&globals),
        comp,
        out: OutputState::new(&globals, &qh),
        seat: SeatState::new(&globals, &qh),
        shm,
        layer_shell,
        pool,
        ptrs: Vec::new(),
        surfs: Vec::new(),
        geom: CornerGeometry { width: 0, height: 0, anchor: CornerAnchor::None },
        output_name: String::new(),
        hovered: false,
        pressed: false,
        tx,
    };
    while el.dispatch(None, &mut data).is_ok() {}
}

impl CompositorHandler for AppData {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: i32) {}
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl OutputHandler for AppData {
    fn output_state(&mut self) -> &mut OutputState { &mut self.out }
    fn new_output(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: wl_output::WlOutput) {
        self.sync_if_outputs_changed(qh);
    }
    fn update_output(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: wl_output::WlOutput) {
        self.sync_if_outputs_changed(qh);
    }
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, o: wl_output::WlOutput) {
        self.surfs.retain(|s| s.output_id != Some(o.id().protocol_id()));
    }
}

impl LayerShellHandler for AppData {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, l: &LayerSurface) {
        self.surfs.retain(|s| s.layer.wl_surface() != l.wl_surface());
    }
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, l: &LayerSurface, _: LayerSurfaceConfigure, _: u32) {
        for s in &mut self.surfs {
            if s.layer.wl_surface() == l.wl_surface() {
                s.configured = true;
                s.rendered = false;
            }
        }
        self.render_pending();
    }
}

impl SeatHandler for AppData {
    fn seat_state(&mut self) -> &mut SeatState { &mut self.seat }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, cap: Capability) {
        if cap == Capability::Pointer && let Ok(p) = self.seat.get_pointer(qh, &seat) {
            self.ptrs.push(p);
        }
    }
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat, cap: Capability) {
        if cap == Capability::Pointer {
            for p in self.ptrs.drain(..) {
                p.release();
            }
        }
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl PointerHandler for AppData {
    fn pointer_frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_pointer::WlPointer, evs: &[PointerEvent]) {
        for ev in evs.iter().filter(|e| self.surfs.iter().any(|s| s.layer.wl_surface() == &e.surface)) {
            match ev.kind {
                PointerEventKind::Enter { .. } => {
                    self.hovered = true;
                    let _ = self.tx.try_send(CornerEvent::Hover(true));
                }
                PointerEventKind::Leave { .. } => {
                    self.hovered = false;
                    if std::mem::take(&mut self.pressed) {
                        let _ = self.tx.try_send(CornerEvent::Press(false));
                    }
                    let _ = self.tx.try_send(CornerEvent::Hover(false));
                }
                PointerEventKind::Press { button: BTN_LEFT, .. } => {
                    self.pressed = true;
                    let _ = self.tx.try_send(CornerEvent::Press(true));
                }
                PointerEventKind::Release { button: BTN_LEFT, .. } => {
                    if std::mem::take(&mut self.pressed) {
                        let _ = self.tx.try_send(CornerEvent::Press(false));
                        if self.hovered {
                            let _ = self.tx.try_send(CornerEvent::Click);
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

impl ShmHandler for AppData {
    fn shm_state(&mut self) -> &mut Shm { &mut self.shm }
}

impl ProvidesRegistryState for AppData {
    fn registry(&mut self) -> &mut RegistryState { &mut self.reg }
    registry_handlers![OutputState, SeatState];
}

delegate_compositor!(AppData);
delegate_output!(AppData);
delegate_shm!(AppData);
delegate_seat!(AppData);
delegate_pointer!(AppData);
delegate_layer!(AppData);
delegate_registry!(AppData);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corner_geometry_anchors_flush_to_horizontal_right_corner() {
        let b = CornerGeometry { width: 15, height: 40, anchor: CornerAnchor::BottomRight };
        assert!(b.is_active());
        assert_eq!(b.layer_anchor(), Some(Anchor::BOTTOM | Anchor::RIGHT));

        let t = CornerGeometry { width: 12, height: 30, anchor: CornerAnchor::TopRight };
        assert!(t.is_active());
        assert_eq!(t.layer_anchor(), Some(Anchor::TOP | Anchor::RIGHT));

        let none = CornerGeometry { width: 15, height: 40, anchor: CornerAnchor::None };
        assert!(!none.is_active());
        assert_eq!(none.layer_anchor(), None);

        let zero = CornerGeometry { width: 0, height: 40, anchor: CornerAnchor::BottomRight };
        assert!(!zero.is_active());
        assert_eq!(zero.layer_anchor(), None);
    }

    #[test]
    fn output_name_filter_scopes_to_matching_monitor_or_all_when_empty() {
        assert!(matches_output_name("", Some("DP-1")));
        assert!(matches_output_name("", None));
        assert!(matches_output_name("DP-1", Some("DP-1")));
        assert!(!matches_output_name("DP-1", Some("HDMI-A-1")));
        assert!(!matches_output_name("DP-1", None));
    }
}
