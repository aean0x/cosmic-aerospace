// SPDX-License-Identifier: GPL-3.0-only
//! Reusable Wayland `cosmic-screencopy` thumbnail capture for foreign toplevels.
//!
//! The applet owns its Wayland event-loop state `D` (which must delegate screencopy and
//! `wl_shm_pool`/`wl_buffer`) and forwards the screencopy callbacks to
//! [`CaptureSessionData::note_formats`], [`CaptureFrameData::note_ready`], and
//! [`CaptureFrameData::note_failed`]. Capture one toplevel with [`ThumbnailCapturer::capture_toplevel`]
//! on a worker thread; the returned RGBA is downscaled to fit the requested bounds.

use std::os::fd::AsFd;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use cosmic::cctk::screencopy::{CaptureOptions, CaptureSession, CaptureSource, Capturer, FailureReason, Formats, ScreencopyFrameData, ScreencopyFrameDataExt, ScreencopySessionData, ScreencopySessionDataExt};
use cosmic::cctk::wayland_client::protocol::{wl_buffer, wl_output, wl_shm, wl_shm::WlShm, wl_shm_pool};
use cosmic::cctk::wayland_client::{Connection, Dispatch, QueueHandle, WEnum};
use cosmic::cctk::wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1;
use cosmic::cctk::wayland_protocols::ext::workspace::v1::client::ext_workspace_handle_v1::ExtWorkspaceHandleV1;
use cosmic::cctk::wayland_protocols::ext::image_capture_source::v1::client::ext_image_capture_source_v1;
use cosmic::cctk::wayland_protocols::ext::image_copy_capture::v1::client::{ext_image_copy_capture_frame_v1, ext_image_copy_capture_session_v1};

use crate::preview_layout::downscale_rgba_fit;

/// Upper bound on waiting for screencopy formats or the capture result.
pub const CAPTURE_WAIT_TIMEOUT: Duration = Duration::from_secs(3);
/// Default thumbnail bounds used by the Superbar task previews.
pub const THUMBNAIL_MAX_W: u32 = 220;
pub const THUMBNAIL_MAX_H: u32 = 140;

#[derive(Default)]
struct SessionInner { formats: Option<Formats>, res: Option<Result<(), WEnum<FailureReason>>>, transform: Option<WEnum<wl_output::Transform>> }

#[derive(Default)]
struct Session { cv: Condvar, inner: Mutex<SessionInner> }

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

/// User data attached to a capture session protocol object.
#[derive(Default)]
pub struct CaptureSessionData { session: Arc<Session>, data: ScreencopySessionData }

/// User data attached to a capture frame protocol object.
pub struct CaptureFrameData { data: ScreencopyFrameData, session: Arc<Session> }

impl ScreencopySessionDataExt for CaptureSessionData { fn screencopy_session_data(&self) -> &ScreencopySessionData { &self.data } }
impl ScreencopyFrameDataExt for CaptureFrameData { fn screencopy_frame_data(&self) -> &ScreencopyFrameData { &self.data } }

impl CaptureSessionData {
    /// Call from `ScreencopyHandler::init_done`.
    pub fn note_formats(&self, formats: &Formats) { self.session.update(|x| x.formats = Some(formats.clone())); }
}

impl CaptureFrameData {
    /// Call from `ScreencopyHandler::ready`.
    pub fn note_ready(&self, transform: WEnum<wl_output::Transform>) { self.session.update(|x| { x.transform = Some(transform); x.res = Some(Ok(())); }); }
    /// Call from `ScreencopyHandler::failed`.
    pub fn note_failed(&self, reason: WEnum<FailureReason>) { self.session.update(|x| x.res = Some(Err(reason))); }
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

/// Captures foreign-toplevel contents into shared-memory buffers and downscales them.
pub struct ThumbnailCapturer<D: 'static> { pub qh: QueueHandle<D>, pub conn: Connection, pub wl_shm: WlShm, pub capturer: Capturer }

impl<D> ThumbnailCapturer<D>
where
    D: 'static,
    D: Dispatch<ext_image_capture_source_v1::ExtImageCaptureSourceV1, cosmic::cctk::GlobalData>,
    D: Dispatch<ext_image_copy_capture_session_v1::ExtImageCopyCaptureSessionV1, CaptureSessionData>,
    D: Dispatch<ext_image_copy_capture_frame_v1::ExtImageCopyCaptureFrameV1, CaptureFrameData>,
    D: Dispatch<wl_shm_pool::WlShmPool, ()>,
    D: Dispatch<wl_buffer::WlBuffer, ()>,
{
    fn capture_raw(&self, source: &CaptureSource, name: &std::ffi::CStr) -> Option<(u32, u32, memmap2::Mmap, Option<WEnum<wl_output::Transform>>)> {
        let fd = rustix::fs::memfd_create(name, rustix::fs::MemfdFlags::CLOEXEC).ok()?;
        let (session, mut cl) = (Arc::new(Session::default()), CaptureCleanup { session: None, pool: None, buffer: None, conn: self.conn.clone() });
        let cs = self.capturer.create_session(source, CaptureOptions::empty(), &self.qh, CaptureSessionData { session: session.clone(), data: ScreencopySessionData::default() }).ok()?;
        cl.session = Some(cs.clone()); let _ = self.conn.flush();
        let formats = session.wait_while(|d| d.formats.is_none())?.formats.take()?;
        let (w, h) = formats.buffer_size;
        if w == 0 || h == 0 || !formats.shm_formats.contains(&wl_shm::Format::Abgr8888) { return None; }
        let len = w.checked_mul(h)?.checked_mul(4)?;
        rustix::fs::ftruncate(&fd, len.into()).ok()?;
        let pool = self.wl_shm.create_pool(fd.as_fd(), len as i32, &self.qh, ());
        let buffer = pool.create_buffer(0, w as i32, h as i32, (w * 4) as i32, wl_shm::Format::Abgr8888, &self.qh, ());
        cl.pool = Some(pool); cl.buffer = Some(buffer.clone());
        cs.capture(&buffer, &[], &self.qh, CaptureFrameData { data: ScreencopyFrameData::default(), session: session.clone() });
        let _ = self.conn.flush();
        let res = session.wait_while(|d| d.res.is_none())?.res.take()?;
        drop(cl);
        if res.is_err() { return None; }
        let transform = session.inner.lock().unwrap().transform;
        let mmap = unsafe { memmap2::Mmap::map(&fd.as_fd()).ok()? };
        Some((w, h, mmap, transform))
    }

    /// Capture `handle` and return `(width, height, rgba)` fitted inside `max_w` x `max_h`.
    pub fn capture_toplevel(&self, handle: ExtForeignToplevelHandleV1, max_w: u32, max_h: u32) -> Option<(u32, u32, Vec<u8>)> {
        let (w, h, mmap, _) = self.capture_raw(&CaptureSource::Toplevel(handle), c"aero-thumb")?;
        downscale_rgba_fit(&mmap, w, h, max_w, max_h)
    }

    /// Capture with the Superbar preview thumbnail bounds (220 x 140).
    pub fn capture_thumbnail(&self, handle: ExtForeignToplevelHandleV1) -> Option<(u32, u32, Vec<u8>)> {
        self.capture_toplevel(handle, THUMBNAIL_MAX_W, THUMBNAIL_MAX_H)
    }

    /// Capture one workspace preview, uprighted for the output transform and box-filter downscaled.
    pub fn capture_workspace(&self, handle: ExtWorkspaceHandleV1, max_w: u32, max_h: u32) -> Option<(u32, u32, Vec<u8>)> {
        let (w, h, mmap, transform) = self.capture_raw(&CaptureSource::Workspace(handle), c"aero-workspaces-preview")?;
        downscale_rgba_box_transformed(&mmap, w, h, transform.unwrap_or(WEnum::Value(wl_output::Transform::Normal)), max_w, max_h)
    }
}

#[inline(always)]
fn upright_dims(w: u32, h: u32, t: wl_output::Transform) -> (u32, u32) {
    use wl_output::Transform as T;
    if matches!(t, T::_90 | T::_270 | T::Flipped90 | T::Flipped270) { (h, w) } else { (w, h) }
}

/// Map each upright pixel `(x, y)` back to where the applied `wl_output::Transform` stored it.
#[inline(always)]
fn map_transform_coord(x: u32, y: u32, w: u32, h: u32, t: wl_output::Transform) -> (u32, u32) {
    use wl_output::Transform as T;
    match t {
        T::_90 => (y, h - 1 - x),
        T::_180 => (w - 1 - x, h - 1 - y),
        T::_270 => (w - 1 - y, x),
        T::Flipped => (w - 1 - x, y),
        T::Flipped90 => (y, x),
        T::Flipped180 => (x, h - 1 - y),
        T::Flipped270 => (w - 1 - y, h - 1 - x),
        _ => (x, y),
    }
}

/// Undo the `wl_output.transform` that `ext_image_copy_capture_frame_v1.transform` reports the
/// compositor applied to a captured buffer, returning the upright `(width, height, rgba)`.
///
/// cosmic-comp's winit backend (nested sessions) renders outputs with `Transform::Flipped180`, and
/// workspace captures report that transform, so their buffers arrive vertically mirrored. Toplevel
/// captures report `Transform::Normal`. 90/270-degree transforms swap width and height.
pub fn upright_rgba_for_transform(src: &[u8], w: u32, h: u32, transform: WEnum<wl_output::Transform>) -> Option<(u32, u32, Vec<u8>)> {
    use wl_output::Transform as T;
    if w == 0 || h == 0 || src.len() < (w as usize) * (h as usize) * 4 { return None; }
    let t = transform.into_result().unwrap_or(T::Normal);
    if t == T::Normal { return Some((w, h, src[..(w as usize) * (h as usize) * 4].to_vec())); }
    let (dw, dh) = upright_dims(w, h, t);
    let mut out = vec![0u8; (dw as usize) * (dh as usize) * 4];
    for y in 0..dh {
        for x in 0..dw {
            let (sx, sy) = map_transform_coord(x, y, w, h, t);
            let (si, di) = (((sy * w + sx) * 4) as usize, ((y * dw + x) * 4) as usize);
            out[di..di + 4].copy_from_slice(&src[si..si + 4]);
        }
    }
    Some((dw, dh, out))
}

/// Single-pass `wl_output::Transform` undo + box-filter downscale (never upscales and avoids
/// allocating an intermediate full-frame upright RGBA buffer).
pub fn downscale_rgba_box_transformed(
    src: &[u8],
    w: u32,
    h: u32,
    transform: WEnum<wl_output::Transform>,
    mw: u32,
    mh: u32,
) -> Option<(u32, u32, Vec<u8>)> {
    use wl_output::Transform as T;
    if w == 0 || h == 0 || src.len() < (w as usize) * (h as usize) * 4 { return None; }
    let t = transform.into_result().unwrap_or(T::Normal);
    let (sw, sh) = upright_dims(w, h, t);
    let sc = (mw as f32 / sw as f32).min(mh as f32 / sh as f32).min(1.0);
    let (dw, dh) = (((sw as f32 * sc).round() as u32).max(1), ((sh as f32 * sc).round() as u32).max(1));
    let mut out = vec![0u8; (dw as usize) * (dh as usize) * 4];
    let stride = w as usize;
    for y in 0..dh {
        let y0 = y * sh / dh;
        let y1 = ((y + 1) * sh / dh).max(y0 + 1).min(sh);
        for x in 0..dw {
            let x0 = x * sw / dw;
            let x1 = ((x + 1) * sw / dw).max(x0 + 1).min(sw);
            let (mut acc, mut n) = ([0u32; 4], 0u32);
            if matches!(t, T::Normal | T::Flipped180) {
                for yy in y0..y1 {
                    let sy = if t == T::Flipped180 { h - 1 - yy } else { yy } as usize;
                    let row = &src[sy * stride * 4..];
                    for xx in x0 as usize..x1 as usize {
                        let i = xx * 4;
                        for k in 0..4 { acc[k] += row[i + k] as u32; }
                    }
                    n += x1 - x0;
                }
            } else {
                for yy in y0..y1 {
                    for xx in x0..x1 {
                        let (sx, sy) = map_transform_coord(xx, yy, w, h, t);
                        let i = (sy as usize * stride + sx as usize) * 4;
                        for k in 0..4 { acc[k] += src[i + k] as u32; }
                    }
                    n += x1 - x0;
                }
            }
            let o = ((y * dw + x) * 4) as usize;
            for k in 0..4 { out[o + k] = (acc[k] / n.max(1)) as u8; }
        }
    }
    Some((dw, dh, out))
}

/// Box-filter downscale keeping aspect ratio (never upscales).
pub fn downscale_rgba_box(src: &[u8], sw: u32, sh: u32, mw: u32, mh: u32) -> Option<(u32, u32, Vec<u8>)> {
    downscale_rgba_box_transformed(src, sw, sh, WEnum::Value(wl_output::Transform::Normal), mw, mh)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn session_wait_returns_immediately_when_condition_is_false() {
        let s = Session::default();
        let t0 = Instant::now();
        assert!(s.wait_while(|_| false).is_some());
        assert!(t0.elapsed() < Duration::from_secs(1), "a false condition returns without waiting");
        s.update(|d| d.res = Some(Ok(())));
        let g = s.wait_while(|d| d.res.is_none()).expect("ready result should not wait");
        assert!(matches!(g.res, Some(Ok(()))));
    }
    #[test]
    fn flipped180_capture_transform_unflips_rows() {
        // 2x3 image, rows tagged 1, 2, 3 top to bottom; stored vertically mirrored.
        let row = |v: u8| [v, v, v, 255];
        let upright: Vec<u8> = [1u8, 2, 3].iter().flat_map(|&v| row(v).repeat(2)).collect();
        let stored: Vec<u8> = [3u8, 2, 1].iter().flat_map(|&v| row(v).repeat(2)).collect();
        let (w, h, out) = upright_rgba_for_transform(&stored, 2, 3, WEnum::Value(wl_output::Transform::Flipped180)).unwrap();
        assert_eq!((w, h), (2, 3));
        assert_eq!(out, upright);
        // Applying the flip twice restores the stored buffer.
        assert_eq!(upright_rgba_for_transform(&upright, 2, 3, WEnum::Value(wl_output::Transform::Flipped180)).unwrap().2, stored);
    }
    #[test]
    fn normal_capture_transform_keeps_pixels_and_rotations_swap_axes() {
        let px = |v: u8| [v, 0, 0, 255];
        // 3x2: row 0 = 1,2,3; row 1 = 4,5,6
        let src: Vec<u8> = [1u8, 2, 3, 4, 5, 6].iter().flat_map(|&v| px(v)).collect();
        assert_eq!(upright_rgba_for_transform(&src, 3, 2, WEnum::Value(wl_output::Transform::Normal)).unwrap(), (3, 2, src.clone()));
        assert_eq!(upright_rgba_for_transform(&src, 3, 2, WEnum::Unknown(99)).unwrap().2, src);
        let reds = |v: Vec<u8>| v.chunks(4).map(|p| p[0]).collect::<Vec<u8>>();
        let (w, h, out) = upright_rgba_for_transform(&src, 3, 2, WEnum::Value(wl_output::Transform::_180)).unwrap();
        assert_eq!(((w, h), reds(out)), ((3, 2), vec![6, 5, 4, 3, 2, 1]));
        let (_, _, out) = upright_rgba_for_transform(&src, 3, 2, WEnum::Value(wl_output::Transform::Flipped)).unwrap();
        assert_eq!(reds(out), vec![3, 2, 1, 6, 5, 4]);
        for t in [wl_output::Transform::_90, wl_output::Transform::_270, wl_output::Transform::Flipped90, wl_output::Transform::Flipped270] {
            let (w, h, out) = upright_rgba_for_transform(&src, 3, 2, WEnum::Value(t)).unwrap();
            assert_eq!((w, h, out.len()), (2, 3, src.len()), "{t:?}");
            let mut got = reds(out); got.sort(); assert_eq!(got, vec![1, 2, 3, 4, 5, 6]);
        }
        assert!(upright_rgba_for_transform(&src[..8], 3, 2, WEnum::Value(wl_output::Transform::Flipped180)).is_none());
    }
    #[test]
    fn default_thumbnail_bounds_match_superbar_previews() {
        assert_eq!((THUMBNAIL_MAX_W, THUMBNAIL_MAX_H), (220, 140));
    }
    #[test]
    fn fused_transform_downscale_matches_two_pass_for_all_transforms() {
        let (w, h) = (8u32, 6u32);
        let src: Vec<u8> = (0..w * h).flat_map(|i| [(i * 7) as u8, (i * 13 + 3) as u8, (i * 19 + 5) as u8, 255]).collect();
        for t in [
            wl_output::Transform::Normal,
            wl_output::Transform::_90,
            wl_output::Transform::_180,
            wl_output::Transform::_270,
            wl_output::Transform::Flipped,
            wl_output::Transform::Flipped90,
            wl_output::Transform::Flipped180,
            wl_output::Transform::Flipped270,
        ] {
            let (uw, uh, up) = upright_rgba_for_transform(&src, w, h, WEnum::Value(t)).unwrap();
            let expected = downscale_rgba_box(&up, uw, uh, 4, 3).unwrap();
            let got = downscale_rgba_box_transformed(&src, w, h, WEnum::Value(t), 4, 3).unwrap();
            assert_eq!(got, expected, "mismatch for {t:?}");
        }
    }
}
