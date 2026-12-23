// SPDX-License-Identifier: GPL-3.0-only

//! Direct host-compositor `wlr-layer-shell` surface for the Windows 7 small-taskbar Start orb bleed.
//!
//! When the taskbar height is smaller than the standard 40px orb height (e.g. 30px Small Icons mode),
//! `cosmic-panel` composites panel applets into its own `bar_h`-tall surface. To let the full-size
//! Start orb protrude past the taskbar edge without patching `cosmic-panel` or risking `xdg_popup`
//! teardown / drop-shadow boxes, this module renders the overhanging arc on a lightweight `Layer::Top`
//! surface connected directly to the host compositor (`WAYLAND_DISPLAY`, enabled via
//! `X-HostWaylandDisplay=true`).
//!
//! Layering guarantees in `cosmic-comp`:
//! - Below focused fullscreen windows (same `Layer::Top` as `cosmic-panel`, never leaks over games/video).
//! - Above all normal windows and the taskbar top border.
//! - Below `Layer::Top` `xdg_popup`s (when the Start menu opens, `view_start_menu` overlays the
//!   pressed orb bleed arc directly on top of the Start menu's bottom-left glass corner).

use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::Arc;

use cosmic::cctk::sctk::compositor::{CompositorHandler, CompositorState, Region};
use cosmic::cctk::sctk::output::{OutputHandler, OutputState};
use cosmic::cctk::sctk::reexports::{calloop, calloop_wayland_source::WaylandSource};
use cosmic::cctk::sctk::registry::{ProvidesRegistryState, RegistryState};
use cosmic::cctk::sctk::seat::pointer::{
    BTN_LEFT, BTN_RIGHT, PointerEvent, PointerEventKind, PointerHandler,
};
use cosmic::cctk::sctk::seat::{Capability, SeatHandler, SeatState};
use cosmic::cctk::sctk::shell::WaylandSurface;
use cosmic::cctk::sctk::shell::wlr_layer::{
    Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
    LayerSurfaceConfigure,
};
use cosmic::cctk::sctk::shm::slot::SlotPool;
use cosmic::cctk::sctk::shm::{Shm, ShmHandler};
use cosmic::cctk::sctk::{
    delegate_compositor, delegate_layer, delegate_output, delegate_pointer, delegate_registry,
    delegate_seat, delegate_shm, registry_handlers,
};
use cosmic::cctk::wayland_client::globals::registry_queue_init;
use cosmic::cctk::wayland_client::protocol::{wl_output, wl_pointer, wl_seat, wl_shm, wl_surface};
use cosmic::cctk::wayland_client::{Connection, Proxy, QueueHandle};
use cosmic::iced::Subscription;
use futures::{SinkExt, channel::mpsc};

use crate::orb::{OrbBleedSprites, OrbFrameRgba};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BleedAnchor {
    Bottom,
    Top,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BleedGeometry {
    pub bar_h: u32,
    pub slot_w: u32,
    pub bleed_h: u32,
    pub anchor: BleedAnchor,
}

impl BleedGeometry {
    pub fn is_active(&self) -> bool {
        self.bleed_h > 0 && self.slot_w > 0 && !matches!(self.anchor, BleedAnchor::None)
    }

    /// Computes wlr-layer-shell anchor and (top, right, bottom, left) margins.
    /// Uses `exclusive_zone = -1` so the surface sits pixel-flush against the taskbar's inner edge.
    pub fn layer_anchor_and_margins(&self) -> Option<(Anchor, (i32, i32, i32, i32))> {
        if !self.is_active() {
            return None;
        }
        match self.anchor {
            BleedAnchor::Bottom => Some((Anchor::BOTTOM | Anchor::LEFT, (0, 0, self.bar_h as i32, 0))),
            BleedAnchor::Top => Some((Anchor::TOP | Anchor::LEFT, (self.bar_h as i32, 0, 0, 0))),
            BleedAnchor::None => None,
        }
    }
}

#[derive(Debug, Clone)]
pub enum OrbBleedCommand {
    Configure {
        geometry: BleedGeometry,
        sprites: Option<Arc<OrbBleedSprites>>,
    },
    Render {
        popup_open: bool,
        hover_progress: f32,
    },
}

#[derive(Debug, Clone)]
pub enum OrbBleedEvent {
    Ready(calloop::channel::Sender<OrbBleedCommand>),
    Hover(bool),
    LeftClick,
    RightClick,
}

pub fn subscription() -> Subscription<OrbBleedEvent> {
    struct OrbBleedSub;
    Subscription::run_with(std::any::TypeId::of::<OrbBleedSub>(), |_| {
        cosmic::iced::stream::channel(32, |mut output: mpsc::Sender<OrbBleedEvent>| async move {
            let (cmd_tx, cmd_rx) = calloop::channel::channel::<OrbBleedCommand>();
            let (ev_tx, mut ev_rx) = mpsc::channel::<OrbBleedEvent>(32);

            std::thread::Builder::new()
                .name("aero-start-orb-bleed".into())
                .spawn(move || {
                    run_event_loop(ev_tx, cmd_rx);
                })
                .ok();

            let _ = output.send(OrbBleedEvent::Ready(cmd_tx)).await;
            while let Some(ev) = futures::StreamExt::next(&mut ev_rx).await {
                if output.send(ev).await.is_err() {
                    break;
                }
            }
        })
    })
}

fn connect_host_wayland_display() -> Option<Connection> {
    let display = std::env::var_os("WAYLAND_DISPLAY")?;
    let display_path = PathBuf::from(&display);
    let socket_path = if display_path.is_absolute() {
        display_path
    } else {
        let runtime_dir = std::env::var_os("XDG_RUNTIME_DIR")?;
        PathBuf::from(runtime_dir).join(display_path)
    };
    let stream = UnixStream::connect(&socket_path).ok()?;
    Connection::from_socket(stream).ok()
}

struct BleedSurface {
    output_id: Option<u32>,
    layer: LayerSurface,
    configured: bool,
}

struct AppData {
    registry_state: RegistryState,
    compositor_state: CompositorState,
    output_state: OutputState,
    seat_state: SeatState,
    shm: Shm,
    layer_shell: LayerShell,
    pool: SlotPool,
    pointers: Vec<wl_pointer::WlPointer>,
    surfaces: Vec<BleedSurface>,
    geometry: BleedGeometry,
    sprites: Option<Arc<OrbBleedSprites>>,
    popup_open: bool,
    hover_progress: f32,
    tx: mpsc::Sender<OrbBleedEvent>,
}

impl AppData {
    fn sync_surfaces(&mut self, qh: &QueueHandle<Self>) {
        let Some((anchor, (mt, mr, mb, ml))) = self.geometry.layer_anchor_and_margins() else {
            self.surfaces.clear();
            return;
        };

        let outputs: Vec<wl_output::WlOutput> = self.output_state.outputs().collect();
        let desired_ids: Vec<(Option<u32>, Option<wl_output::WlOutput>)> = if outputs.is_empty() {
            vec![(None, None)]
        } else {
            outputs
                .into_iter()
                .map(|o| (Some(o.id().protocol_id()), Some(o)))
                .collect()
        };

        // Recreate surfaces cleanly when geometry changes or output set changes.
        self.surfaces.clear();
        for (output_id, output) in desired_ids {
            let wl_surface = self.compositor_state.create_surface(qh);
            wl_surface.set_buffer_scale(2);
            self.apply_input_region(&wl_surface);

            let layer = self.layer_shell.create_layer_surface(
                qh,
                wl_surface,
                Layer::Top,
                Some("aero-start-orb-bleed"),
                output.as_ref(),
            );
            layer.set_anchor(anchor);
            layer.set_exclusive_zone(-1);
            layer.set_keyboard_interactivity(KeyboardInteractivity::None);
            layer.set_margin(mt, mr, mb, ml);
            layer.set_size(self.geometry.slot_w, self.geometry.bleed_h);
            layer.commit();

            self.surfaces.push(BleedSurface {
                output_id,
                layer,
                configured: false,
            });
        }
    }

    fn apply_input_region(&self, wl_surface: &wl_surface::WlSurface) {
        let Ok(region) = Region::new(&self.compositor_state) else {
            return;
        };
        if let Some(sprites) = &self.sprites {
            let (rx, rw) = sprites.input_x_span;
            if rw > 0 {
                region.add(rx, 0, rw, self.geometry.bleed_h as i32);
            } else {
                region.add(0, 0, self.geometry.slot_w as i32, self.geometry.bleed_h as i32);
            }
        } else {
            region.add(0, 0, self.geometry.slot_w as i32, self.geometry.bleed_h as i32);
        }
        wl_surface.set_input_region(Some(region.wl_region()));
    }

    fn render_all(&mut self) {
        if !self.geometry.is_active() {
            return;
        }
        let Some(sprites) = self.sprites.clone() else {
            return;
        };
        let buf_w = self.geometry.slot_w * 2;
        let buf_h = self.geometry.bleed_h * 2;
        if buf_w == 0 || buf_h == 0 {
            return;
        }
        let stride = (buf_w * 4) as i32;

        for entry in &self.surfaces {
            if !entry.configured {
                continue;
            }
            let Ok((buffer, canvas)) = self.pool.create_buffer(
                buf_w as i32,
                buf_h as i32,
                stride,
                wl_shm::Format::Argb8888,
            ) else {
                continue;
            };

            compose_bleed_argb8888(
                &sprites,
                self.popup_open,
                self.hover_progress,
                buf_w,
                buf_h,
                canvas,
            );

            let surf = entry.layer.wl_surface();
            surf.set_buffer_scale(2);
            if buffer.attach_to(surf).is_ok() {
                surf.damage_buffer(0, 0, buf_w as i32, buf_h as i32);
                surf.commit();
            }
        }
    }

    fn is_our_surface(&self, surface: &wl_surface::WlSurface) -> bool {
        self.surfaces
            .iter()
            .any(|s| s.layer.wl_surface() == surface)
    }
}

/// Blends the bleed RGBA frames into premultiplied little-endian ARGB8888 (`[B, G, R, A]`),
/// matching `orb.rs`'s `normal` + `hover * hover_progress` stack crossfade 1:1.
pub fn compose_bleed_argb8888(
    sprites: &OrbBleedSprites,
    popup_open: bool,
    hover_progress: f32,
    dst_w: u32,
    dst_h: u32,
    dst: &mut [u8],
) {
    let expected = (dst_w * dst_h * 4) as usize;
    if dst.len() < expected {
        return;
    }

    let sample = |frame: &OrbFrameRgba, x: u32, y: u32| -> [u8; 4] {
        if frame.width == 0 || frame.height == 0 {
            return [0, 0, 0, 0];
        }
        let sx = ((x * frame.width) / dst_w.max(1)).min(frame.width - 1);
        let sy = ((y * frame.height) / dst_h.max(1)).min(frame.height - 1);
        let idx = ((sy * frame.width + sx) * 4) as usize;
        [
            frame.rgba[idx],
            frame.rgba[idx + 1],
            frame.rgba[idx + 2],
            frame.rgba[idx + 3],
        ]
    };

    let write_premul = |out: &mut [u8], r: u8, g: u8, b: u8, a: u8| {
        let a32 = a as u32;
        out[0] = ((b as u32 * a32 + 127) / 255) as u8;
        out[1] = ((g as u32 * a32 + 127) / 255) as u8;
        out[2] = ((r as u32 * a32 + 127) / 255) as u8;
        out[3] = a;
    };

    let hp = hover_progress.clamp(0.0, 1.0);
    for y in 0..dst_h {
        for x in 0..dst_w {
            let out_idx = ((y * dst_w + x) * 4) as usize;
            let out = &mut dst[out_idx..out_idx + 4];
            if popup_open {
                let p = sample(&sprites.pressed, x, y);
                write_premul(out, p[0], p[1], p[2], p[3]);
            } else if hp >= 0.999 {
                let h = sample(&sprites.hover, x, y);
                write_premul(out, h[0], h[1], h[2], h[3]);
            } else if hp <= 0.001 {
                let n = sample(&sprites.normal, x, y);
                write_premul(out, n[0], n[1], n[2], n[3]);
            } else {
                // Porter-Duff source-over: normal at 1.0 underneath, hover at `hp` on top.
                let n = sample(&sprites.normal, x, y);
                let h = sample(&sprites.hover, x, y);
                let na = n[3] as f32 / 255.0;
                let ha = (h[3] as f32 / 255.0) * hp;
                let inv_ha = 1.0 - ha;
                let out_a = (ha + na * inv_ha).clamp(0.0, 1.0);
                let pr = (h[0] as f32 / 255.0) * ha + (n[0] as f32 / 255.0) * na * inv_ha;
                let pg = (h[1] as f32 / 255.0) * ha + (n[1] as f32 / 255.0) * na * inv_ha;
                let pb = (h[2] as f32 / 255.0) * ha + (n[2] as f32 / 255.0) * na * inv_ha;
                out[0] = (pb.clamp(0.0, 1.0) * 255.0).round() as u8;
                out[1] = (pg.clamp(0.0, 1.0) * 255.0).round() as u8;
                out[2] = (pr.clamp(0.0, 1.0) * 255.0).round() as u8;
                out[3] = (out_a * 255.0).round() as u8;
            }
        }
    }
}

fn run_event_loop(
    tx: mpsc::Sender<OrbBleedEvent>,
    rx: calloop::channel::Channel<OrbBleedCommand>,
) {
    let Some(conn) = connect_host_wayland_display() else {
        tracing::warn!("aero-start orb-bleed: host WAYLAND_DISPLAY unavailable; bleed layer disabled");
        return;
    };
    let Ok((globals, event_queue)) = registry_queue_init(&conn) else {
        tracing::warn!("aero-start orb-bleed: failed to init Wayland registry");
        return;
    };
    let Ok(mut event_loop) = calloop::EventLoop::<AppData>::try_new() else {
        return;
    };
    let qh = event_queue.handle();
    let handle = event_loop.handle();

    let Ok(compositor_state) = CompositorState::bind(&globals, &qh) else {
        tracing::warn!("aero-start orb-bleed: wl_compositor unavailable");
        return;
    };
    let Ok(layer_shell) = LayerShell::bind(&globals, &qh) else {
        tracing::warn!("aero-start orb-bleed: zwlr_layer_shell_v1 unavailable");
        return;
    };
    let Ok(shm) = Shm::bind(&globals, &qh) else {
        tracing::warn!("aero-start orb-bleed: wl_shm unavailable");
        return;
    };
    let Ok(pool) = SlotPool::new(116 * 40 * 4 * 2, &shm) else {
        return;
    };

    if WaylandSource::new(conn.clone(), event_queue)
        .insert(handle.clone())
        .is_err()
    {
        return;
    }

    let qh_cmd = qh.clone();
    let _ = handle.insert_source(rx, move |event, _, state: &mut AppData| {
        if let calloop::channel::Event::Msg(cmd) = event {
            match cmd {
                OrbBleedCommand::Configure { geometry, sprites } => {
                    let geom_changed = state.geometry != geometry;
                    let sprites_changed = sprites.is_some();
                    state.geometry = geometry;
                    if sprites.is_some() {
                        state.sprites = sprites;
                    }
                    if geom_changed || (state.surfaces.is_empty() && state.geometry.is_active()) {
                        state.sync_surfaces(&qh_cmd);
                    } else if sprites_changed {
                        let wl_surfs: Vec<_> = state
                            .surfaces
                            .iter()
                            .map(|s| s.layer.wl_surface().clone())
                            .collect();
                        for s in wl_surfs {
                            state.apply_input_region(&s);
                        }
                        state.render_all();
                    }
                }
                OrbBleedCommand::Render {
                    popup_open,
                    hover_progress,
                } => {
                    let changed = state.popup_open != popup_open
                        || (state.hover_progress - hover_progress).abs() > 0.0005;
                    state.popup_open = popup_open;
                    state.hover_progress = hover_progress;
                    if changed {
                        state.render_all();
                    }
                }
            }
        }
    });

    let mut data = AppData {
        registry_state: RegistryState::new(&globals),
        compositor_state,
        output_state: OutputState::new(&globals, &qh),
        seat_state: SeatState::new(&globals, &qh),
        shm,
        layer_shell,
        pool,
        pointers: Vec::new(),
        surfaces: Vec::new(),
        geometry: BleedGeometry {
            bar_h: 40,
            slot_w: 58,
            bleed_h: 0,
            anchor: BleedAnchor::None,
        },
        sprites: None,
        popup_open: false,
        hover_progress: 0.0,
        tx,
    };

    loop {
        if event_loop.dispatch(None, &mut data).is_err() {
            break;
        }
    }
}

impl CompositorHandler for AppData {
    fn scale_factor_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _new_factor: i32,
    ) {
    }

    fn transform_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _new_transform: wl_output::Transform,
    ) {
    }

    fn frame(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _time: u32,
    ) {
    }

    fn surface_enter(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
    }

    fn surface_leave(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
    }
}

impl OutputHandler for AppData {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }

    fn new_output(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        _output: wl_output::WlOutput,
    ) {
        if self.geometry.is_active() {
            self.sync_surfaces(qh);
        }
    }

    fn update_output(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _output: wl_output::WlOutput,
    ) {
    }

    fn output_destroyed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        output: wl_output::WlOutput,
    ) {
        let id = output.id().protocol_id();
        self.surfaces.retain(|s| s.output_id != Some(id));
    }
}

impl LayerShellHandler for AppData {
    fn closed(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, layer: &LayerSurface) {
        self.surfaces
            .retain(|s| s.layer.wl_surface() != layer.wl_surface());
    }

    fn configure(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        layer: &LayerSurface,
        _configure: LayerSurfaceConfigure,
        _serial: u32,
    ) {
        for s in &mut self.surfaces {
            if s.layer.wl_surface() == layer.wl_surface() {
                s.configured = true;
            }
        }
        self.render_all();
    }
}

impl SeatHandler for AppData {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }

    fn new_seat(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _seat: wl_seat::WlSeat) {}

    fn new_capability(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Pointer {
            if let Ok(pointer) = self.seat_state.get_pointer(qh, &seat) {
                self.pointers.push(pointer);
            }
        }
    }

    fn remove_capability(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Pointer {
            for p in self.pointers.drain(..) {
                p.release();
            }
        }
    }

    fn remove_seat(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _seat: wl_seat::WlSeat) {
    }
}

impl PointerHandler for AppData {
    fn pointer_frame(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _pointer: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        for event in events {
            if !self.is_our_surface(&event.surface) {
                continue;
            }
            match event.kind {
                PointerEventKind::Enter { .. } => {
                    let _ = self.tx.try_send(OrbBleedEvent::Hover(true));
                }
                PointerEventKind::Leave { .. } => {
                    let _ = self.tx.try_send(OrbBleedEvent::Hover(false));
                }
                PointerEventKind::Press { button, .. } => {
                    if button == BTN_LEFT {
                        let _ = self.tx.try_send(OrbBleedEvent::LeftClick);
                    } else if button == BTN_RIGHT {
                        let _ = self.tx.try_send(OrbBleedEvent::RightClick);
                    }
                }
                _ => {}
            }
        }
    }
}

impl ShmHandler for AppData {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for AppData {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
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

    fn solid_frame(w: u32, h: u32, rgba: [u8; 4]) -> OrbFrameRgba {
        let mut buf = Vec::with_capacity((w * h * 4) as usize);
        for _ in 0..(w * h) {
            buf.extend_from_slice(&rgba);
        }
        OrbFrameRgba {
            width: w,
            height: h,
            rgba: Arc::new(buf),
        }
    }

    #[test]
    fn bleed_geometry_computes_bottom_and_top_margins_and_inactive_states() {
        let bottom = BleedGeometry {
            bar_h: 30,
            slot_w: 58,
            bleed_h: 10,
            anchor: BleedAnchor::Bottom,
        };
        assert!(bottom.is_active());
        assert_eq!(
            bottom.layer_anchor_and_margins(),
            Some((Anchor::BOTTOM | Anchor::LEFT, (0, 0, 30, 0)))
        );

        let top = BleedGeometry {
            bar_h: 30,
            slot_w: 58,
            bleed_h: 10,
            anchor: BleedAnchor::Top,
        };
        assert_eq!(
            top.layer_anchor_and_margins(),
            Some((Anchor::TOP | Anchor::LEFT, (30, 0, 0, 0)))
        );

        let normal = BleedGeometry {
            bar_h: 40,
            slot_w: 58,
            bleed_h: 0,
            anchor: BleedAnchor::Bottom,
        };
        assert!(!normal.is_active());
        assert_eq!(normal.layer_anchor_and_margins(), None);
    }

    #[test]
    fn compose_bleed_argb8888_premultiplies_and_crossfades_cleanly() {
        let sprites = OrbBleedSprites {
            normal: solid_frame(2, 2, [200, 100, 50, 128]),
            hover: solid_frame(2, 2, [0, 255, 0, 255]),
            pressed: solid_frame(2, 2, [255, 0, 0, 255]),
            input_x_span: (0, 1),
        };
        let mut out = vec![0u8; 2 * 2 * 4];

        // Normal (premultiplied BGRA): R=200*128/255=100, G=50, B=25, A=128
        compose_bleed_argb8888(&sprites, false, 0.0, 2, 2, &mut out);
        assert_eq!(&out[0..4], &[25, 50, 100, 128]);

        // Hover at 1.0: opaque green -> [B=0, G=255, R=0, A=255]
        compose_bleed_argb8888(&sprites, false, 1.0, 2, 2, &mut out);
        assert_eq!(&out[0..4], &[0, 255, 0, 255]);

        // Pressed (popup open): opaque red -> [B=0, G=0, R=255, A=255]
        compose_bleed_argb8888(&sprites, true, 0.0, 2, 2, &mut out);
        assert_eq!(&out[0..4], &[0, 0, 255, 255]);

        // Mid-crossfade (0.5): hover green @ 0.5 over normal -> alpha > 128 and green > 127
        compose_bleed_argb8888(&sprites, false, 0.5, 2, 2, &mut out);
        assert!(out[1] > 127, "green channel should blend upward: {:?}", &out[0..4]);
        assert!(out[3] > 180, "alpha should composite cleanly: {:?}", &out[0..4]);
    }
}
