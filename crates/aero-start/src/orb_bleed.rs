// SPDX-License-Identifier: GPL-3.0-only
use std::sync::Arc;
use cosmic::cctk::sctk::compositor::{CompositorHandler, CompositorState, Region};
use cosmic::cctk::sctk::output::{OutputHandler, OutputState};
use cosmic::cctk::sctk::reexports::{calloop, calloop_wayland_source::WaylandSource};
use cosmic::cctk::sctk::registry::{ProvidesRegistryState, RegistryState};
use cosmic::cctk::sctk::seat::pointer::{BTN_LEFT, BTN_RIGHT, PointerEvent, PointerEventKind, PointerHandler};
use cosmic::cctk::sctk::seat::{Capability, SeatHandler, SeatState};
use cosmic::cctk::sctk::shell::WaylandSurface;
use cosmic::cctk::sctk::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure};
use cosmic::cctk::sctk::shm::{Shm, ShmHandler, slot::SlotPool};
use cosmic::cctk::sctk::{delegate_compositor, delegate_layer, delegate_output, delegate_pointer, delegate_registry, delegate_seat, delegate_shm, registry_handlers};
use cosmic::cctk::wayland_client::globals::registry_queue_init;
use cosmic::cctk::wayland_client::protocol::{wl_output, wl_pointer, wl_seat, wl_shm, wl_surface};
use cosmic::cctk::wayland_client::{Connection, Proxy, QueueHandle};
use cosmic::iced::Subscription;
use futures::{SinkExt, channel::mpsc};
use crate::orb::{OrbBleedSprites, OrbFrameRgba};

#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum BleedAnchor { Bottom, Top, None }
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub struct BleedGeometry { pub bar_h: u32, pub slot_w: u32, pub bleed_h: u32, pub anchor: BleedAnchor }
impl BleedGeometry {
    pub fn is_active(&self) -> bool { self.bleed_h > 0 && self.slot_w > 0 && self.anchor != BleedAnchor::None }
    pub fn layer_anchor_and_margins(&self) -> Option<(Anchor, (i32, i32, i32, i32))> {
        if !self.is_active() { return None; }
        match self.anchor { BleedAnchor::Bottom => Some((Anchor::BOTTOM | Anchor::LEFT, (0, 0, self.bar_h as i32, 0))), BleedAnchor::Top => Some((Anchor::TOP | Anchor::LEFT, (self.bar_h as i32, 0, 0, 0))), BleedAnchor::None => None }
    }
}

#[derive(Debug, Clone)] pub enum OrbBleedCommand { Configure { geometry: BleedGeometry, sprites: Option<Arc<OrbBleedSprites>> }, Render { popup_open: bool, hover_progress: f32 } }
#[derive(Debug, Clone)] pub enum OrbBleedEvent { Ready(calloop::channel::Sender<OrbBleedCommand>), Hover(bool), LeftClick, RightClick }

pub fn subscription() -> Subscription<OrbBleedEvent> {
    struct OrbBleedSub;
    Subscription::run_with(std::any::TypeId::of::<OrbBleedSub>(), |_| {
        cosmic::iced::stream::channel(32, |mut out: mpsc::Sender<OrbBleedEvent>| async move {
            let ((ctx, crx), (etx, mut erx)) = (calloop::channel::channel(), mpsc::channel(32));
            let _ = std::thread::Builder::new().name("aero-start-orb-bleed".into()).spawn(move || run_event_loop(etx, crx));
            let _ = out.send(OrbBleedEvent::Ready(ctx)).await;
            while let Some(ev) = futures::StreamExt::next(&mut erx).await { if out.send(ev).await.is_err() { break; } }
        })
    })
}


struct BleedSurface { output_id: Option<u32>, layer: LayerSurface, configured: bool }
struct AppData {
    reg: RegistryState, comp: CompositorState, out: OutputState, seat: SeatState, shm: Shm, layer_shell: LayerShell, pool: SlotPool,
    ptrs: Vec<wl_pointer::WlPointer>, surfs: Vec<BleedSurface>, geom: BleedGeometry, sprites: Option<Arc<OrbBleedSprites>>,
    popup_open: bool, hover_progress: f32, tx: mpsc::Sender<OrbBleedEvent>,
}
impl AppData {
    fn sync_surfaces(&mut self, qh: &QueueHandle<Self>) {
        self.surfs.clear();
        let Some((anchor, (mt, mr, mb, ml))) = self.geom.layer_anchor_and_margins() else { return };
        let outs: Vec<_> = self.out.outputs().collect();
        let tgts: Vec<_> = if outs.is_empty() { vec![(None, None)] } else { outs.into_iter().map(|o| (Some(o.id().protocol_id()), Some(o))).collect() };
        for (oid, o) in tgts {
            let s = self.comp.create_surface(qh); s.set_buffer_scale(2); self.apply_input(&s);
            let l = self.layer_shell.create_layer_surface(qh, s, Layer::Top, Some("aero-start-orb-bleed"), o.as_ref());
            l.set_anchor(anchor); l.set_exclusive_zone(-1); l.set_keyboard_interactivity(KeyboardInteractivity::None);
            l.set_margin(mt, mr, mb, ml); l.set_size(self.geom.slot_w, self.geom.bleed_h); l.commit();
            self.surfs.push(BleedSurface { output_id: oid, layer: l, configured: false });
        }
    }
    fn apply_input(&self, s: &wl_surface::WlSurface) {
        if let Ok(r) = Region::new(&self.comp) {
            let (rx, rw) = self.sprites.as_ref().map(|sp| sp.input_x_span).filter(|&(_, w)| w > 0).unwrap_or((0, self.geom.slot_w as i32));
            r.add(rx, 0, rw, self.geom.bleed_h as i32); s.set_input_region(Some(r.wl_region()));
        }
    }
    fn render_all(&mut self) {
        let Some(sp) = self.geom.is_active().then(|| self.sprites.clone()).flatten() else { return };
        let (bw, bh) = (self.geom.slot_w * 2, self.geom.bleed_h * 2);
        if bw == 0 || bh == 0 { return; }
        for e in self.surfs.iter().filter(|s| s.configured) {
            let Ok((buf, cv)) = self.pool.create_buffer(bw as i32, bh as i32, (bw * 4) as i32, wl_shm::Format::Argb8888) else { continue };
            if self.popup_open { cv.fill(0); } else { compose_bleed_argb8888(&sp, false, self.hover_progress, bw, bh, cv); }
            let s = e.layer.wl_surface(); s.set_buffer_scale(2);
            if buf.attach_to(s).is_ok() { s.damage_buffer(0, 0, bw as i32, bh as i32); s.commit(); }
        }
    }
}

pub fn compose_bleed_argb8888(sp: &OrbBleedSprites, open: bool, hp: f32, dw: u32, dh: u32, dst: &mut [u8]) {
    if dst.len() < (dw * dh * 4) as usize { return; }
    let samp = |f: &OrbFrameRgba, x: u32, y: u32| -> [u8; 4] {
        if f.width == 0 || f.height == 0 { return [0; 4]; }
        let fx = ((x as f32 + 0.5) * f.width as f32 / dw.max(1) as f32 - 0.5).clamp(0.0, (f.width - 1) as f32);
        let fy = ((y as f32 + 0.5) * f.height as f32 / dh.max(1) as f32 - 0.5).clamp(0.0, (f.height - 1) as f32);
        let (x0, y0) = (fx.floor() as u32, fy.floor() as u32);
        let (x1, y1) = ((x0 + 1).min(f.width - 1), (y0 + 1).min(f.height - 1));
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let at = |px: u32, py: u32| { let i = ((py * f.width + px) * 4) as usize; [f.rgba[i], f.rgba[i + 1], f.rgba[i + 2], f.rgba[i + 3]] };
        let (c00, c10, c01, c11) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
        let (w00, w10, w01, w11) = ((1.0 - tx) * (1.0 - ty), tx * (1.0 - ty), (1.0 - tx) * ty, tx * ty);
        let mut out = [0u8; 4];
        for ch in 0..4 { out[ch] = (c00[ch] as f32 * w00 + c10[ch] as f32 * w10 + c01[ch] as f32 * w01 + c11[ch] as f32 * w11).round().clamp(0.0, 255.0) as u8; }
        out
    };
    let hp = hp.clamp(0.0, 1.0);
    let single = if open { Some(&sp.pressed) } else if hp >= 0.999 { Some(&sp.hover) } else if hp <= 0.001 { Some(&sp.normal) } else { None };
    for y in 0..dh {
        for x in 0..dw {
            let out = &mut dst[((y * dw + x) * 4) as usize..((y * dw + x) * 4 + 4) as usize];
            if let Some(f) = single {
                let p = samp(f, x, y); let a = p[3] as u32;
                out.copy_from_slice(&[((p[2] as u32 * a + 127) / 255) as u8, ((p[1] as u32 * a + 127) / 255) as u8, ((p[0] as u32 * a + 127) / 255) as u8, p[3]]);
            } else {
                let (n, h) = (samp(&sp.normal, x, y), samp(&sp.hover, x, y));
                let (na, ha) = (n[3] as f32 / 255.0, (h[3] as f32 / 255.0) * hp);
                let inv = 1.0 - ha;
                let bl = |hc: u8, nc: u8| (((hc as f32 / 255.0) * ha + (nc as f32 / 255.0) * na * inv).clamp(0.0, 1.0) * 255.0).round() as u8;
                out.copy_from_slice(&[bl(h[2], n[2]), bl(h[1], n[1]), bl(h[0], n[0]), ((ha + na * inv).clamp(0.0, 1.0) * 255.0).round() as u8]);
            }
        }
    }
}

fn run_event_loop(tx: mpsc::Sender<OrbBleedEvent>, rx: calloop::channel::Channel<OrbBleedCommand>) {
    let Some(conn) = aero_common::connect_host_wayland() else { tracing::warn!("aero-start orb-bleed: host WAYLAND_DISPLAY unavailable"); return };
    let Ok((globals, eq)) = registry_queue_init(&conn) else { return };
    let Ok(mut el) = calloop::EventLoop::<AppData>::try_new() else { return };
    let (qh, h) = (eq.handle(), el.handle());
    let (Ok(comp), Ok(layer_shell), Ok(shm)) = (CompositorState::bind(&globals, &qh), LayerShell::bind(&globals, &qh), Shm::bind(&globals, &qh)) else { return };
    let Ok(pool) = SlotPool::new(116 * 40 * 4 * 2, &shm) else { return };
    if WaylandSource::new(conn, eq).insert(h.clone()).is_err() { return; }
    let qhc = qh.clone();
    let _ = h.insert_source(rx, move |ev, _, st: &mut AppData| {
        let calloop::channel::Event::Msg(cmd) = ev else { return };
        match cmd {
            OrbBleedCommand::Configure { geometry, sprites } => {
                let (gc, sc) = (st.geom != geometry, sprites.is_some());
                st.geom = geometry; if sc { st.sprites = sprites; }
                if gc || (st.surfs.is_empty() && st.geom.is_active()) { st.sync_surfaces(&qhc); }
                else if sc { let ss: Vec<_> = st.surfs.iter().map(|s| s.layer.wl_surface().clone()).collect(); for s in ss { st.apply_input(&s); } st.render_all(); }
            }
            OrbBleedCommand::Render { popup_open, hover_progress } if st.popup_open != popup_open || (st.hover_progress - hover_progress).abs() > 0.0005 => {
                st.popup_open = popup_open; st.hover_progress = hover_progress; st.render_all();
            }
            OrbBleedCommand::Render { .. } => {}
        }
    });
    let mut data = AppData { reg: RegistryState::new(&globals), comp, out: OutputState::new(&globals, &qh), seat: SeatState::new(&globals, &qh), shm, layer_shell, pool, ptrs: Vec::new(), surfs: Vec::new(), geom: BleedGeometry { bar_h: 40, slot_w: 55, bleed_h: 0, anchor: BleedAnchor::None }, sprites: None, popup_open: false, hover_progress: 0.0, tx };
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
    fn new_output(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: wl_output::WlOutput) { if self.geom.is_active() { self.sync_surfaces(qh); } }
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, o: wl_output::WlOutput) { self.surfs.retain(|s| s.output_id != Some(o.id().protocol_id())); }
}
impl LayerShellHandler for AppData {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, l: &LayerSurface) { self.surfs.retain(|s| s.layer.wl_surface() != l.wl_surface()); }
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, l: &LayerSurface, _: LayerSurfaceConfigure, _: u32) {
        for s in &mut self.surfs { if s.layer.wl_surface() == l.wl_surface() { s.configured = true; } }
        self.render_all();
    }
}
impl SeatHandler for AppData {
    fn seat_state(&mut self) -> &mut SeatState { &mut self.seat }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, cap: Capability) { if cap == Capability::Pointer && let Ok(p) = self.seat.get_pointer(qh, &seat) { self.ptrs.push(p); } }
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat, cap: Capability) { if cap == Capability::Pointer { for p in self.ptrs.drain(..) { p.release(); } } }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}
impl PointerHandler for AppData {
    fn pointer_frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_pointer::WlPointer, evs: &[PointerEvent]) {
        for ev in evs.iter().filter(|e| self.surfs.iter().any(|s| s.layer.wl_surface() == &e.surface)) {
            match ev.kind {
                PointerEventKind::Enter { .. } => { let _ = self.tx.try_send(OrbBleedEvent::Hover(true)); }
                PointerEventKind::Leave { .. } => { let _ = self.tx.try_send(OrbBleedEvent::Hover(false)); }
                PointerEventKind::Press { button: BTN_LEFT, .. } => { let _ = self.tx.try_send(OrbBleedEvent::LeftClick); }
                PointerEventKind::Press { button: BTN_RIGHT, .. } => { let _ = self.tx.try_send(OrbBleedEvent::RightClick); }
                _ => {}
            }
        }
    }
}
impl ShmHandler for AppData { fn shm_state(&mut self) -> &mut Shm { &mut self.shm } }
impl ProvidesRegistryState for AppData { fn registry(&mut self) -> &mut RegistryState { &mut self.reg } registry_handlers![OutputState, SeatState]; }
delegate_compositor!(AppData); delegate_output!(AppData); delegate_shm!(AppData);
delegate_seat!(AppData); delegate_pointer!(AppData); delegate_layer!(AppData); delegate_registry!(AppData);

#[cfg(test)]
mod tests {
    use super::*;
    fn solid(px: [u8; 4]) -> OrbFrameRgba { OrbFrameRgba { width: 2, height: 2, rgba: Arc::new(px.repeat(4)) } }
    #[test] fn bleed_geometry_computes_bottom_and_top_margins_and_inactive_states() {
        let bot = BleedGeometry { bar_h: 30, slot_w: 58, bleed_h: 10, anchor: BleedAnchor::Bottom };
        let (top, norm) = (BleedGeometry { anchor: BleedAnchor::Top, ..bot }, BleedGeometry { bar_h: 40, bleed_h: 0, ..bot });
        assert!(bot.is_active() && bot.layer_anchor_and_margins() == Some((Anchor::BOTTOM | Anchor::LEFT, (0, 0, 30, 0))) && top.layer_anchor_and_margins() == Some((Anchor::TOP | Anchor::LEFT, (30, 0, 0, 0))) && !norm.is_active() && norm.layer_anchor_and_margins().is_none());
    }
    #[test] fn compose_bleed_argb8888_premultiplies_and_crossfades_cleanly() {
        let (sp, mut out) = (OrbBleedSprites { normal: solid([200, 100, 50, 128]), hover: solid([0, 255, 0, 255]), pressed: solid([255, 0, 0, 255]), input_x_span: (0, 1) }, vec![0u8; 16]);
        compose_bleed_argb8888(&sp, false, 0.0, 2, 2, &mut out); assert_eq!(&out[0..4], &[25, 50, 100, 128]);
        compose_bleed_argb8888(&sp, false, 1.0, 2, 2, &mut out); assert_eq!(&out[0..4], &[0, 255, 0, 255]);
        compose_bleed_argb8888(&sp, true, 0.0, 2, 2, &mut out); assert_eq!(&out[0..4], &[0, 0, 255, 255]);
        compose_bleed_argb8888(&sp, false, 0.5, 2, 2, &mut out); assert!(out[1] > 127 && out[3] > 180);
    }
}
