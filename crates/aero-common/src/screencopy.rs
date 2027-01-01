// SPDX-License-Identifier: GPL-3.0-only
//! Reusable Wayland `ext_image_copy_capture_v1` thumbnail capture for foreign toplevels and workspaces.
//!
//! Prefers zero-copy DMA-BUF capture (`zwp_linux_dmabuf_v1` + linear GBM buffer on the compositor's
//! advertised `dmabuf_device`) so `cosmic-comp` performs a GPU blit instead of a synchronous
//! `glReadPixels` stall, and falls back transparently to `wl_shm` whenever DMA-BUF capture is
//! unavailable or fails (unsupported format/modifier, missing `libgbm.so.1`, or map failure).
//!
//! The applet owns its Wayland event-loop state `D` (via `aero_common::impl_screencopy_boilerplate!`)
//! and captures on a worker thread via [`ThumbnailCapturer`]; the returned RGBA is downscaled to fit
//! the requested bounds.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::fs::OpenOptions;
use std::os::fd::{AsFd, AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use cosmic::cctk::screencopy::{
    CaptureOptions, CaptureSession, CaptureSource, Capturer, FailureReason, Formats,
    ScreencopyFrameData, ScreencopyFrameDataExt, ScreencopySessionData, ScreencopySessionDataExt,
};
use cosmic::cctk::wayland_client::protocol::{wl_buffer, wl_output, wl_shm, wl_shm::WlShm, wl_shm_pool};
use cosmic::cctk::wayland_client::{Connection, Dispatch, QueueHandle, WEnum};
use cosmic::cctk::wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1;
use cosmic::cctk::wayland_protocols::ext::image_capture_source::v1::client::ext_image_capture_source_v1;
use cosmic::cctk::wayland_protocols::ext::image_copy_capture::v1::client::{
    ext_image_copy_capture_frame_v1, ext_image_copy_capture_session_v1,
};
use cosmic::cctk::wayland_protocols::ext::workspace::v1::client::ext_workspace_handle_v1::ExtWorkspaceHandleV1;
use cosmic::cctk::wayland_protocols::wp::linux_dmabuf::zv1::client::{
    zwp_linux_buffer_params_v1, zwp_linux_dmabuf_v1::ZwpLinuxDmabufV1,
};

/// Upper bound on waiting for screencopy formats or the capture result.
pub const CAPTURE_WAIT_TIMEOUT: Duration = Duration::from_secs(3);
/// Default thumbnail bounds used by the Superbar task previews.
pub const THUMBNAIL_MAX_W: u32 = 220;
pub const THUMBNAIL_MAX_H: u32 = 140;

const fn fourcc(bytes: [u8; 4]) -> u32 {
    u32::from_le_bytes(bytes)
}

/// Supported 32-bit little-endian DRM fourcc formats for DMA-BUF capture.
pub const DRM_FORMAT_ABGR8888: u32 = fourcc(*b"AB24");
pub const DRM_FORMAT_XBGR8888: u32 = fourcc(*b"XB24");
pub const DRM_FORMAT_ARGB8888: u32 = fourcc(*b"AR24");
pub const DRM_FORMAT_XRGB8888: u32 = fourcc(*b"XR24");
pub const DRM_FORMAT_MOD_LINEAR: u64 = 0;
pub const DRM_FORMAT_MOD_INVALID: u64 = 0x00ff_ffff_ffff_ffff;

/// Byte order of a 32-bit pixel buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelLayout {
    /// `[R, G, B, A]` in memory (DRM `ABGR8888` / `wl_shm::Format::Abgr8888`).
    Abgr8888,
    /// `[R, G, B, X]` in memory (DRM `XBGR8888`, alpha forced to 255).
    Xbgr8888,
    /// `[B, G, R, A]` in memory (DRM `ARGB8888` / `wl_shm::Format::Argb8888`).
    Argb8888,
    /// `[B, G, R, X]` in memory (DRM `XRGB8888`, alpha forced to 255).
    Xrgb8888,
}

impl PixelLayout {
    #[inline(always)]
    fn read_rgba(self, px: &[u8], force_opaque: bool) -> [u8; 4] {
        match self {
            Self::Abgr8888 => [px[0], px[1], px[2], if force_opaque { 255 } else { px[3] }],
            Self::Xbgr8888 => [px[0], px[1], px[2], 255],
            Self::Argb8888 => [px[2], px[1], px[0], if force_opaque { 255 } else { px[3] }],
            Self::Xrgb8888 => [px[2], px[1], px[0], 255],
        }
    }
}

/// Choose the best supported linear DMA-BUF format from the session's advertised list.
///
/// Returns `(layout, drm_fourcc, explicit_linear_modifier)`. Prefers native RGBA (`ABGR8888`)
/// and explicit `DRM_FORMAT_MOD_LINEAR` over implicit `DRM_FORMAT_MOD_INVALID`.
pub fn select_dmabuf_format(dmabuf_formats: &[(u32, Vec<u64>)]) -> Option<(PixelLayout, u32, bool)> {
    const CANDIDATES: [(PixelLayout, u32); 4] = [
        (PixelLayout::Abgr8888, DRM_FORMAT_ABGR8888),
        (PixelLayout::Xbgr8888, DRM_FORMAT_XBGR8888),
        (PixelLayout::Argb8888, DRM_FORMAT_ARGB8888),
        (PixelLayout::Xrgb8888, DRM_FORMAT_XRGB8888),
    ];
    for &(layout, fmt) in &CANDIDATES {
        if let Some((_, mods)) = dmabuf_formats.iter().find(|(f, _)| *f == fmt) {
            if mods.contains(&DRM_FORMAT_MOD_LINEAR) {
                return Some((layout, fmt, true));
            }
            if mods.contains(&DRM_FORMAT_MOD_INVALID) {
                return Some((layout, fmt, false));
            }
        }
    }
    None
}

/// Extract Linux `(major, minor)` device numbers from a `dev_t`.
#[inline]
pub fn linux_dev_major_minor(dev: u64) -> (u32, u32) {
    let major = (((dev >> 8) & 0xfff) | ((dev >> 32) & !0xfff)) as u32;
    let minor = ((dev & 0xff) | ((dev >> 12) & !0xff)) as u32;
    (major, minor)
}

/// Resolve a compositor-advertised DRM `dev_t` to a `/dev/dri/*` node without hardcoding device
/// paths. If `dev_t` refers to a primary `card*` node, prefers its sibling `renderD*` node via
/// sysfs so unprivileged clients can open it without DRM master privileges.
pub fn resolve_drm_device_path(dev_id: u64) -> Option<PathBuf> {
    let (major, minor) = linux_dev_major_minor(dev_id);
    let mut matched_card: Option<PathBuf> = None;
    for entry in std::fs::read_dir("/dev/dri").ok()?.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::metadata(&path) else { continue };
        if meta.rdev() != dev_id {
            continue;
        }
        let name = entry.file_name();
        if name.to_string_lossy().starts_with("renderD") {
            return Some(path);
        }
        matched_card = Some(path);
    }
    let sysfs_drm = PathBuf::from(format!("/sys/dev/char/{major}:{minor}/device/drm"));
    if let Ok(entries) = std::fs::read_dir(&sysfs_drm) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            if name.to_string_lossy().starts_with("renderD") {
                let candidate = Path::new("/dev/dri").join(&name);
                if candidate.exists() {
                    return Some(candidate);
                }
            }
        }
    }
    matched_card
}

// ---- Dynamic libgbm.so.1 loader (zero Cargo deps, graceful fallback if absent) ----

#[repr(C)]
struct GbmDevice { _private: [u8; 0] }
#[repr(C)]
struct GbmBo { _private: [u8; 0] }

const RTLD_LAZY: c_int = 0x0001;
const RTLD_LOCAL: c_int = 0x0000;
const GBM_BO_USE_RENDERING: u32 = 1 << 2;
const GBM_BO_USE_LINEAR: u32 = 1 << 4;
const GBM_BO_TRANSFER_READ: u32 = 1 << 0;

unsafe extern "C" {
    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

struct GbmApi {
    create_device: unsafe extern "C" fn(c_int) -> *mut GbmDevice,
    device_destroy: unsafe extern "C" fn(*mut GbmDevice),
    bo_create: unsafe extern "C" fn(*mut GbmDevice, u32, u32, u32, u32) -> *mut GbmBo,
    bo_create_with_modifiers2: Option<unsafe extern "C" fn(*mut GbmDevice, u32, u32, u32, *const u64, c_int, u32) -> *mut GbmBo>,
    bo_destroy: unsafe extern "C" fn(*mut GbmBo),
    bo_get_fd: unsafe extern "C" fn(*mut GbmBo) -> c_int,
    bo_get_stride: unsafe extern "C" fn(*mut GbmBo) -> u32,
    bo_get_offset: Option<unsafe extern "C" fn(*mut GbmBo, c_int) -> u32>,
    bo_get_modifier: Option<unsafe extern "C" fn(*mut GbmBo) -> u64>,
    bo_map: unsafe extern "C" fn(*mut GbmBo, u32, u32, u32, u32, u32, *mut u32, *mut *mut c_void) -> *mut c_void,
    bo_unmap: unsafe extern "C" fn(*mut GbmBo, *mut c_void),
}

unsafe impl Send for GbmApi {}
unsafe impl Sync for GbmApi {}

impl GbmApi {
    fn load() -> Option<&'static Self> {
        static API: OnceLock<Option<GbmApi>> = OnceLock::new();
        API.get_or_init(|| unsafe {
            let handle = dlopen(c"libgbm.so.1".as_ptr(), RTLD_LAZY | RTLD_LOCAL);
            if handle.is_null() {
                return None;
            }
            macro_rules! sym {
                ($name:literal, $ty:ty) => {{
                    let p = dlsym(handle, $name.as_ptr());
                    if p.is_null() { None } else { Some(std::mem::transmute::<*mut c_void, $ty>(p)) }
                }};
            }
            Some(GbmApi {
                create_device: sym!(c"gbm_create_device", unsafe extern "C" fn(c_int) -> *mut GbmDevice)?,
                device_destroy: sym!(c"gbm_device_destroy", unsafe extern "C" fn(*mut GbmDevice))?,
                bo_create: sym!(c"gbm_bo_create", unsafe extern "C" fn(*mut GbmDevice, u32, u32, u32, u32) -> *mut GbmBo)?,
                bo_create_with_modifiers2: sym!(c"gbm_bo_create_with_modifiers2", unsafe extern "C" fn(*mut GbmDevice, u32, u32, u32, *const u64, c_int, u32) -> *mut GbmBo),
                bo_destroy: sym!(c"gbm_bo_destroy", unsafe extern "C" fn(*mut GbmBo))?,
                bo_get_fd: sym!(c"gbm_bo_get_fd", unsafe extern "C" fn(*mut GbmBo) -> c_int)?,
                bo_get_stride: sym!(c"gbm_bo_get_stride", unsafe extern "C" fn(*mut GbmBo) -> u32)?,
                bo_get_offset: sym!(c"gbm_bo_get_offset", unsafe extern "C" fn(*mut GbmBo, c_int) -> u32),
                bo_get_modifier: sym!(c"gbm_bo_get_modifier", unsafe extern "C" fn(*mut GbmBo) -> u64),
                bo_map: sym!(c"gbm_bo_map", unsafe extern "C" fn(*mut GbmBo, u32, u32, u32, u32, u32, *mut u32, *mut *mut c_void) -> *mut c_void)?,
                bo_unmap: sym!(c"gbm_bo_unmap", unsafe extern "C" fn(*mut GbmBo, *mut c_void))?,
            })
        }).as_ref()
    }
}

struct GbmDeviceGuard {
    api: &'static GbmApi,
    dev: *mut GbmDevice,
    _file: std::fs::File,
}

impl GbmDeviceGuard {
    fn open(api: &'static GbmApi, path: &Path) -> Option<Self> {
        let file = OpenOptions::new().read(true).write(true).open(path).ok()?;
        let dev = unsafe { (api.create_device)(file.as_raw_fd()) };
        if dev.is_null() { return None; }
        Some(Self { api, dev, _file: file })
    }
}

impl Drop for GbmDeviceGuard {
    fn drop(&mut self) {
        unsafe { (self.api.device_destroy)(self.dev) };
    }
}

// The guard is only used behind the capturer's mutex, never shared concurrently.
unsafe impl Send for GbmDeviceGuard {}

/// One GBM device per capturer, opened lazily on the first DMA-BUF capture and dropped with the
/// capturer. Re-opened only when the compositor's advertised DMA-BUF main device changes.
struct GbmCache {
    dev_id: u64,
    /// `None` records a failed open for `dev_id`, so later captures fall straight back to `wl_shm`.
    device: Option<GbmDeviceGuard>,
}

impl GbmCache {
    fn open(dev_id: u64) -> Self {
        let device = GbmApi::load()
            .zip(resolve_drm_device_path(dev_id))
            .and_then(|(api, path)| GbmDeviceGuard::open(api, &path));
        Self { dev_id, device }
    }
}

struct GbmBoGuard<'a> {
    api: &'static GbmApi,
    bo: *mut GbmBo,
    _dev: &'a GbmDeviceGuard,
}

impl<'a> GbmBoGuard<'a> {
    fn create_linear(dev: &'a GbmDeviceGuard, w: u32, h: u32, fourcc: u32, explicit_linear: bool) -> Option<Self> {
        let flags = GBM_BO_USE_LINEAR | GBM_BO_USE_RENDERING;
        let mut bo = std::ptr::null_mut();
        if explicit_linear {
            if let Some(create_mod) = dev.api.bo_create_with_modifiers2 {
                let mods = [DRM_FORMAT_MOD_LINEAR];
                bo = unsafe { create_mod(dev.dev, w, h, fourcc, mods.as_ptr(), 1, flags) };
            }
        }
        if bo.is_null() {
            bo = unsafe { (dev.api.bo_create)(dev.dev, w, h, fourcc, flags) };
        }
        if bo.is_null() { return None; }
        Some(Self { api: dev.api, bo, _dev: dev })
    }

    fn export_fd(&self) -> Option<OwnedFd> {
        let fd = unsafe { (self.api.bo_get_fd)(self.bo) };
        if fd < 0 { None } else { Some(unsafe { OwnedFd::from_raw_fd(fd) }) }
    }

    fn stride(&self) -> u32 { unsafe { (self.api.bo_get_stride)(self.bo) } }
    fn offset(&self) -> u32 { self.api.bo_get_offset.map_or(0, |f| unsafe { f(self.bo, 0) }) }
    fn modifier(&self) -> u64 { self.api.bo_get_modifier.map_or(DRM_FORMAT_MOD_LINEAR, |f| unsafe { f(self.bo) }) }

    fn map_read(&self, w: u32, h: u32) -> Option<GbmBoMapGuard<'_>> {
        let mut stride = 0u32;
        let mut map_data = std::ptr::null_mut();
        let ptr = unsafe { (self.api.bo_map)(self.bo, 0, 0, w, h, GBM_BO_TRANSFER_READ, &mut stride, &mut map_data) };
        if ptr.is_null() || (stride as usize) < (w as usize).checked_mul(4)? {
            if !ptr.is_null() {
                unsafe { (self.api.bo_unmap)(self.bo, map_data) };
            }
            return None;
        }
        let len = (stride as usize).checked_mul(h as usize)?;
        Some(GbmBoMapGuard { bo: self, ptr: ptr.cast::<u8>(), len, stride: stride as usize, map_data })
    }
}

impl Drop for GbmBoGuard<'_> {
    fn drop(&mut self) {
        unsafe { (self.api.bo_destroy)(self.bo) };
    }
}

struct GbmBoMapGuard<'a> {
    bo: &'a GbmBoGuard<'a>,
    ptr: *const u8,
    len: usize,
    stride: usize,
    map_data: *mut c_void,
}

impl GbmBoMapGuard<'_> {
    fn as_slice(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.ptr, self.len) }
    }
}

impl Drop for GbmBoMapGuard<'_> {
    fn drop(&mut self) {
        unsafe { (self.bo.api.bo_unmap)(self.bo.bo, self.map_data) };
    }
}

// ---- Wayland session synchronization ----

#[derive(Default)]
struct SessionInner {
    formats: Option<Formats>,
    res: Option<Result<(), WEnum<FailureReason>>>,
    transform: Option<WEnum<wl_output::Transform>>,
    stopped: bool,
}

#[derive(Default)]
struct Session { cv: Condvar, inner: Mutex<SessionInner> }

impl Session {
    fn update(&self, f: impl FnOnce(&mut SessionInner)) { f(&mut self.inner.lock().unwrap()); self.cv.notify_all(); }
    fn wait_while(&self, mut f: impl FnMut(&SessionInner) -> bool) -> Option<MutexGuard<'_, SessionInner>> {
        let (deadline, mut g) = (Instant::now() + CAPTURE_WAIT_TIMEOUT, self.inner.lock().unwrap());
        while f(&g) {
            if g.stopped { return None; }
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
    /// Call from `ScreencopyHandler::stopped`.
    pub fn note_stopped(&self) { self.session.update(|x| x.stopped = true); }
}

impl CaptureFrameData {
    /// Call from `ScreencopyHandler::ready`.
    pub fn note_ready(&self, transform: WEnum<wl_output::Transform>) { self.session.update(|x| { x.transform = Some(transform); x.res = Some(Ok(())); }); }
    /// Call from `ScreencopyHandler::failed`.
    pub fn note_failed(&self, reason: WEnum<FailureReason>) { self.session.update(|x| x.res = Some(Err(reason))); }
}

struct BufferCleanup { pool: Option<wl_shm_pool::WlShmPool>, buffer: Option<wl_buffer::WlBuffer>, conn: Connection }
impl Drop for BufferCleanup {
    fn drop(&mut self) {
        if let Some(b) = self.buffer.take() { b.destroy(); }
        if let Some(p) = self.pool.take() { p.destroy(); }
        let _ = self.conn.flush();
    }
}

struct SessionCleanup { session: Option<CaptureSession>, conn: Connection }
impl Drop for SessionCleanup {
    fn drop(&mut self) {
        drop(self.session.take());
        let _ = self.conn.flush();
    }
}

/// Captures foreign-toplevel and workspace contents into DMA-BUF (preferred) or `wl_shm` buffers
/// and downscales them in a single pass.
pub struct ThumbnailCapturer<D: 'static> {
    pub qh: QueueHandle<D>,
    pub conn: Connection,
    pub wl_shm: WlShm,
    pub dmabuf: Option<ZwpLinuxDmabufV1>,
    pub capturer: Capturer,
    gbm: Mutex<Option<GbmCache>>,
}

impl<D: 'static> ThumbnailCapturer<D> {
    pub fn new(
        qh: QueueHandle<D>,
        conn: Connection,
        wl_shm: WlShm,
        dmabuf: Option<ZwpLinuxDmabufV1>,
        capturer: Capturer,
    ) -> Self {
        Self { qh, conn, wl_shm, dmabuf, capturer, gbm: Mutex::new(None) }
    }
}

impl<D> ThumbnailCapturer<D>
where
    D: 'static,
    D: Dispatch<ext_image_capture_source_v1::ExtImageCaptureSourceV1, cosmic::cctk::GlobalData>,
    D: Dispatch<ext_image_copy_capture_session_v1::ExtImageCopyCaptureSessionV1, CaptureSessionData>,
    D: Dispatch<ext_image_copy_capture_frame_v1::ExtImageCopyCaptureFrameV1, CaptureFrameData>,
    D: Dispatch<wl_shm_pool::WlShmPool, ()>,
    D: Dispatch<wl_buffer::WlBuffer, ()>,
    D: Dispatch<ZwpLinuxDmabufV1, ()>,
    D: Dispatch<zwp_linux_buffer_params_v1::ZwpLinuxBufferParamsV1, ()>,
{
    #[allow(clippy::too_many_arguments)]
    fn try_capture_dmabuf(
        &self,
        session: &Arc<Session>,
        cs: &CaptureSession,
        formats: &Formats,
        max_w: u32,
        max_h: u32,
        apply_transform: bool,
        force_opaque: bool,
    ) -> Option<(u32, u32, Vec<u8>)> {
        let dmabuf = self.dmabuf.as_ref()?;
        let dev_id = formats.dmabuf_device? as u64;
        let (w, h) = formats.buffer_size;
        if w == 0 || h == 0 { return None; }
        let (layout, fourcc, explicit_linear) = select_dmabuf_format(&formats.dmabuf_formats)?;
        let mut cache = self.gbm.lock().unwrap_or_else(|e| e.into_inner());
        if cache.as_ref().is_none_or(|c| c.dev_id != dev_id) {
            *cache = Some(GbmCache::open(dev_id));
        }
        let gbm_dev = cache.as_ref()?.device.as_ref()?;
        let bo = GbmBoGuard::create_linear(gbm_dev, w, h, fourcc, explicit_linear)?;
        let fd = bo.export_fd()?;
        let stride = bo.stride();
        let offset = bo.offset();
        let raw_mod = bo.modifier();
        let modifier = if raw_mod == DRM_FORMAT_MOD_INVALID && explicit_linear {
            DRM_FORMAT_MOD_LINEAR
        } else {
            raw_mod
        };

        let params = dmabuf.create_params(&self.qh, ());
        params.add(fd.as_fd(), 0, offset, stride, (modifier >> 32) as u32, modifier as u32);
        let buffer = params.create_immed(
            w as i32,
            h as i32,
            fourcc,
            zwp_linux_buffer_params_v1::Flags::empty(),
            &self.qh,
            (),
        );
        params.destroy();
        drop(fd);

        let buf_cleanup = BufferCleanup { pool: None, buffer: Some(buffer.clone()), conn: self.conn.clone() };
        session.update(|d| { d.res = None; d.transform = None; });
        cs.capture(&buffer, &[], &self.qh, CaptureFrameData { data: ScreencopyFrameData::default(), session: session.clone() });
        let _ = self.conn.flush();

        let res = session.wait_while(|d| d.res.is_none())?.res.take()?;
        drop(buf_cleanup);
        if res.is_err() {
            return None;
        }
        let transform = if apply_transform {
            session.inner.lock().unwrap().transform.unwrap_or(WEnum::Value(wl_output::Transform::Normal))
        } else {
            WEnum::Value(wl_output::Transform::Normal)
        };
        let mapped = bo.map_read(w, h)?;
        downscale_strided_box_transformed(mapped.as_slice(), w, h, mapped.stride, layout, transform, max_w, max_h, force_opaque)
    }

    #[allow(clippy::too_many_arguments)]
    fn capture_shm(
        &self,
        session: &Arc<Session>,
        cs: &CaptureSession,
        formats: &Formats,
        name: &CStr,
        max_w: u32,
        max_h: u32,
        apply_transform: bool,
        force_opaque: bool,
    ) -> Option<(u32, u32, Vec<u8>)> {
        let (w, h) = formats.buffer_size;
        if w == 0 || h == 0 || !formats.shm_formats.contains(&wl_shm::Format::Abgr8888) { return None; }
        let len = w.checked_mul(h)?.checked_mul(4)?;
        let fd = rustix::fs::memfd_create(name, rustix::fs::MemfdFlags::CLOEXEC).ok()?;
        rustix::fs::ftruncate(&fd, len.into()).ok()?;
        let pool = self.wl_shm.create_pool(fd.as_fd(), len as i32, &self.qh, ());
        let buffer = pool.create_buffer(0, w as i32, h as i32, (w * 4) as i32, wl_shm::Format::Abgr8888, &self.qh, ());
        let buf_cleanup = BufferCleanup { pool: Some(pool), buffer: Some(buffer.clone()), conn: self.conn.clone() };
        session.update(|d| { d.res = None; d.transform = None; });
        cs.capture(&buffer, &[], &self.qh, CaptureFrameData { data: ScreencopyFrameData::default(), session: session.clone() });
        let _ = self.conn.flush();
        let res = session.wait_while(|d| d.res.is_none())?.res.take()?;
        drop(buf_cleanup);
        if res.is_err() { return None; }
        let transform = if apply_transform {
            session.inner.lock().unwrap().transform.unwrap_or(WEnum::Value(wl_output::Transform::Normal))
        } else {
            WEnum::Value(wl_output::Transform::Normal)
        };
        let mmap = unsafe { memmap2::Mmap::map(&fd.as_fd()).ok()? };
        downscale_strided_box_transformed(&mmap, w, h, (w as usize) * 4, PixelLayout::Abgr8888, transform, max_w, max_h, force_opaque)
    }

    fn capture_downscaled(
        &self,
        source: &CaptureSource,
        name: &CStr,
        max_w: u32,
        max_h: u32,
        apply_transform: bool,
        force_opaque: bool,
    ) -> Option<(u32, u32, Vec<u8>)> {
        let session = Arc::new(Session::default());
        let mut sc_cleanup = SessionCleanup { session: None, conn: self.conn.clone() };
        let cs = self.capturer.create_session(
            source,
            CaptureOptions::empty(),
            &self.qh,
            CaptureSessionData { session: session.clone(), data: ScreencopySessionData::default() },
        ).ok()?;
        sc_cleanup.session = Some(cs.clone());
        let _ = self.conn.flush();
        let formats = session.wait_while(|d| d.formats.is_none())?.formats.take()?;

        // Test hook: `AERO_SCREENCOPY_FORCE_SHM=1` skips DMA-BUF so the `wl_shm` path can be
        // compared against it on the same content.
        let force_shm = std::env::var_os("AERO_SCREENCOPY_FORCE_SHM").is_some_and(|v| v == "1");
        if !force_shm
            && let Some(img) = self.try_capture_dmabuf(&session, &cs, &formats, max_w, max_h, apply_transform, force_opaque)
        {
            if std::env::var_os("AERO_SCREENCOPY_TRACE").is_some() { eprintln!("aero-screencopy: path=dmabuf {w0}x{h0}", w0 = img.0, h0 = img.1); }
            return Some(img);
        }

        if session.inner.lock().unwrap().stopped {
            drop(sc_cleanup);
            let session2 = Arc::new(Session::default());
            let mut sc2_cleanup = SessionCleanup { session: None, conn: self.conn.clone() };
            let cs2 = self.capturer.create_session(
                source,
                CaptureOptions::empty(),
                &self.qh,
                CaptureSessionData { session: session2.clone(), data: ScreencopySessionData::default() },
            ).ok()?;
            sc2_cleanup.session = Some(cs2.clone());
            let _ = self.conn.flush();
            let formats2 = session2.wait_while(|d| d.formats.is_none())?.formats.take()?;
            let img = self.capture_shm(&session2, &cs2, &formats2, name, max_w, max_h, apply_transform, force_opaque);
            if img.is_some() && std::env::var_os("AERO_SCREENCOPY_TRACE").is_some() { eprintln!("aero-screencopy: path=shm"); }
            return img;
        }

        let img = self.capture_shm(&session, &cs, &formats, name, max_w, max_h, apply_transform, force_opaque);
        if img.is_some() && std::env::var_os("AERO_SCREENCOPY_TRACE").is_some() { eprintln!("aero-screencopy: path=shm"); }
        img
    }

    /// Capture `handle` and return `(width, height, rgba)` fitted inside `max_w` x `max_h`.
    pub fn capture_toplevel(&self, handle: ExtForeignToplevelHandleV1, max_w: u32, max_h: u32) -> Option<(u32, u32, Vec<u8>)> {
        self.capture_downscaled(&CaptureSource::Toplevel(handle), c"aero-thumb", max_w, max_h, false, true)
    }

    /// Capture with the Superbar preview thumbnail bounds (220 x 140).
    pub fn capture_thumbnail(&self, handle: ExtForeignToplevelHandleV1) -> Option<(u32, u32, Vec<u8>)> {
        self.capture_toplevel(handle, THUMBNAIL_MAX_W, THUMBNAIL_MAX_H)
    }

    /// Capture one workspace preview, uprighted for the output transform and box-filter downscaled.
    pub fn capture_workspace(&self, handle: ExtWorkspaceHandleV1, max_w: u32, max_h: u32) -> Option<(u32, u32, Vec<u8>)> {
        self.capture_downscaled(&CaptureSource::Workspace(handle), c"aero-workspaces-preview", max_w, max_h, true, false)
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

/// Single-pass `wl_output::Transform` undo + pixel-layout swizzle + strided box-filter downscale
/// (never upscales and avoids allocating an intermediate full-frame upright RGBA buffer).
#[allow(clippy::too_many_arguments)]
pub fn downscale_strided_box_transformed(
    src: &[u8],
    w: u32,
    h: u32,
    stride_bytes: usize,
    layout: PixelLayout,
    transform: WEnum<wl_output::Transform>,
    mw: u32,
    mh: u32,
    force_opaque: bool,
) -> Option<(u32, u32, Vec<u8>)> {
    use wl_output::Transform as T;
    let row_bytes = (w as usize).checked_mul(4)?;
    if w == 0 || h == 0 || stride_bytes < row_bytes { return None; }
    let min_len = stride_bytes.checked_mul(h as usize - 1)?.checked_add(row_bytes)?;
    if src.len() < min_len { return None; }

    let t = transform.into_result().unwrap_or(T::Normal);
    let (sw, sh) = upright_dims(w, h, t);
    let sc = (mw as f32 / sw as f32).min(mh as f32 / sh as f32).min(1.0);
    let (dw, dh) = (((sw as f32 * sc).round() as u32).max(1), ((sh as f32 * sc).round() as u32).max(1));
    let mut out = vec![0u8; (dw as usize) * (dh as usize) * 4];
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
                    let row = &src[sy * stride_bytes..];
                    for xx in x0 as usize..x1 as usize {
                        let px = layout.read_rgba(&row[xx * 4..xx * 4 + 4], force_opaque);
                        for k in 0..4 { acc[k] += px[k] as u32; }
                    }
                    n += x1 - x0;
                }
            } else {
                for yy in y0..y1 {
                    for xx in x0..x1 {
                        let (sx, sy) = map_transform_coord(xx, yy, w, h, t);
                        let i = sy as usize * stride_bytes + sx as usize * 4;
                        let px = layout.read_rgba(&src[i..i + 4], force_opaque);
                        for k in 0..4 { acc[k] += px[k] as u32; }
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

/// Single-pass `wl_output::Transform` undo + box-filter downscale for tightly packed RGBA buffers.
pub fn downscale_rgba_box_transformed(
    src: &[u8],
    w: u32,
    h: u32,
    transform: WEnum<wl_output::Transform>,
    mw: u32,
    mh: u32,
) -> Option<(u32, u32, Vec<u8>)> {
    downscale_strided_box_transformed(src, w, h, (w as usize).checked_mul(4)?, PixelLayout::Abgr8888, transform, mw, mh, false)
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
    fn session_wait_returns_none_immediately_when_stopped() {
        let s = Session::default();
        s.update(|d| d.stopped = true);
        let t0 = Instant::now();
        assert!(s.wait_while(|d| d.res.is_none()).is_none());
        assert!(t0.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn select_dmabuf_format_prefers_abgr_and_explicit_linear() {
        let fmts = vec![
            (DRM_FORMAT_XRGB8888, vec![DRM_FORMAT_MOD_LINEAR]),
            (DRM_FORMAT_ABGR8888, vec![0x0100_0000_0000_0001, DRM_FORMAT_MOD_LINEAR]),
        ];
        assert_eq!(select_dmabuf_format(&fmts), Some((PixelLayout::Abgr8888, DRM_FORMAT_ABGR8888, true)));

        let implicit = vec![(DRM_FORMAT_ARGB8888, vec![DRM_FORMAT_MOD_INVALID])];
        assert_eq!(select_dmabuf_format(&implicit), Some((PixelLayout::Argb8888, DRM_FORMAT_ARGB8888, false)));

        let tiled_only = vec![(DRM_FORMAT_ABGR8888, vec![0x0200_0000_0000_0001])];
        assert_eq!(select_dmabuf_format(&tiled_only), None);
    }

    #[test]
    fn linux_dev_major_minor_decodes_drm_render_nodes() {
        assert_eq!(linux_dev_major_minor(57984), (226, 128));
        assert_eq!(linux_dev_major_minor(57985), (226, 129));
    }

    #[test]
    fn strided_argb_downscale_swizzles_and_respects_padding() {
        let mut buf = vec![0xEEu8; 32];
        for row in 0..2 {
            for col in 0..2 {
                let i = row * 16 + col * 4;
                buf[i..i + 4].copy_from_slice(&[10, 20, 30, 128]);
            }
        }
        let (dw, dh, out) = downscale_strided_box_transformed(
            &buf, 2, 2, 16, PixelLayout::Argb8888, WEnum::Value(wl_output::Transform::Normal), 1, 1, false,
        ).unwrap();
        assert_eq!((dw, dh), (1, 1));
        assert_eq!(out, vec![30, 20, 10, 128]);

        let (_, _, opaque) = downscale_strided_box_transformed(
            &buf, 2, 2, 16, PixelLayout::Xrgb8888, WEnum::Value(wl_output::Transform::Normal), 1, 1, false,
        ).unwrap();
        assert_eq!(opaque, vec![30, 20, 10, 255]);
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
