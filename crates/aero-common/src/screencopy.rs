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
use cosmic::cctk::wayland_client::protocol::{wl_buffer, wl_shm, wl_shm::WlShm, wl_shm_pool};
use cosmic::cctk::wayland_client::{Connection, Dispatch, QueueHandle, WEnum};
use cosmic::cctk::wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1;
use cosmic::cctk::wayland_protocols::ext::image_capture_source::v1::client::ext_image_capture_source_v1;
use cosmic::cctk::wayland_protocols::ext::image_copy_capture::v1::client::{ext_image_copy_capture_frame_v1, ext_image_copy_capture_session_v1};

use crate::preview_layout::downscale_rgba_fit;

/// Upper bound on waiting for screencopy formats or the capture result.
pub const CAPTURE_WAIT_TIMEOUT: Duration = Duration::from_secs(3);
/// Default thumbnail bounds used by the Superbar task previews.
pub const THUMBNAIL_MAX_W: u32 = 220;
pub const THUMBNAIL_MAX_H: u32 = 140;

#[derive(Default)]
struct SessionInner { formats: Option<Formats>, res: Option<Result<(), WEnum<FailureReason>>> }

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
    pub fn note_ready(&self) { self.session.update(|x| x.res = Some(Ok(()))); }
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
    /// Capture `handle` and return `(width, height, rgba)` fitted inside `max_w` x `max_h`.
    pub fn capture_toplevel(&self, handle: ExtForeignToplevelHandleV1, max_w: u32, max_h: u32) -> Option<(u32, u32, Vec<u8>)> {
        let fd = rustix::fs::memfd_create(c"aero-thumb", rustix::fs::MemfdFlags::CLOEXEC).ok()?;
        let (session, mut cl) = (Arc::new(Session::default()), CaptureCleanup { session: None, pool: None, buffer: None, conn: self.conn.clone() });
        let cs = self.capturer.create_session(&CaptureSource::Toplevel(handle), CaptureOptions::empty(), &self.qh, CaptureSessionData { session: session.clone(), data: ScreencopySessionData::default() }).ok()?;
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
        let mmap = unsafe { memmap2::Mmap::map(&fd.as_fd()).ok()? };
        downscale_rgba_fit(&mmap, w, h, max_w, max_h)
    }

    /// Capture with the Superbar preview thumbnail bounds (220 x 140).
    pub fn capture_thumbnail(&self, handle: ExtForeignToplevelHandleV1) -> Option<(u32, u32, Vec<u8>)> {
        self.capture_toplevel(handle, THUMBNAIL_MAX_W, THUMBNAIL_MAX_H)
    }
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
    fn default_thumbnail_bounds_match_superbar_previews() {
        assert_eq!((THUMBNAIL_MAX_W, THUMBNAIL_MAX_H), (220, 140));
    }
}
