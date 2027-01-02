// SPDX-License-Identifier: GPL-3.0-only
pub mod animation;
pub mod color;
pub mod config;
pub mod context_menu;
pub mod dwm;
pub mod glass_tile;
pub mod icons;
pub mod panel;
pub mod minimize;
pub mod peek;
pub mod pins;
pub mod preview_layout;
pub mod process;
pub mod puck;
pub mod radial_glow;
pub mod screencopy;
pub mod task_menu;
pub mod tasks_config;
pub mod theme;
pub mod ui;
pub mod workspace_preview;

pub mod prelude {
    pub use cosmic::cctk::sctk::reexports::protocols::xdg::shell::client::xdg_positioner::{Anchor, Gravity};
    pub use cosmic::iced::alignment::{Horizontal, Vertical};
    pub use cosmic::iced::border::Radius;
    pub use cosmic::iced::widget::{image, stack};
    pub use cosmic::iced::{Background, Border, Color, Event, Length, Limits, Padding, Rectangle, Shadow, Subscription, mouse, window};
    pub use cosmic::theme::{Button as ButtonClass, Container as ContainerClass};
    pub use cosmic::widget::{self, column, container, mouse_area, row};
    pub use cosmic::{Element, Task, app, surface};
    pub use crate::config::{DEFAULT_FLYOUT_EDGE_MARGIN_PX, load_flyout_edge_margin, load_follow_cosmic_accent};
    pub use crate::context_menu::{context_menu_item, segoe_ui, segoe_ui_semibold, win7_context_menu};
    pub use crate::theme::{
        AERO_BEVEL_DARK_ALPHA, AERO_BEVEL_WHITE_ALPHA, AERO_PANEL_OUTER_BORDER_ALPHA, PopupColors,
        inner_card_class, is_active_dark, live_system_theme, popup_action_btn_class,
        popup_card_class, popup_card_class_with_shadow, popup_row_btn_class, sync_live_theme_task,
        theme_hline,
    };
    pub use crate::dwm::{accent_shade, glass_tone_rgb, mix_color, rgb_f32_to_u8, system_accent_rgb};
    pub use crate::panel::{PanelMetrics, TASKBAR_POPUP_GAP_PX, panel_height_px, panel_size_subscription};
    pub use crate::ui;
}

use std::os::fd::{FromRawFd, RawFd};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::{fs, io};

#[macro_export]
macro_rules! define_config_watch {
    ($vis:vis $name:ident, $key:literal, $ty:ty, |$cfg:ident| $read:expr) => {
        #[derive(Debug, Clone, Default, PartialEq)]
        $vis struct $name(pub $ty);
        impl ::cosmic::cosmic_config::CosmicConfigEntry for $name {
            const VERSION: u64 = 1;
            fn write_entry(&self, _: &::cosmic::cosmic_config::Config) -> Result<(), ::cosmic::cosmic_config::Error> { Ok(()) }
            fn get_entry($cfg: &::cosmic::cosmic_config::Config) -> Result<Self, (Vec<::cosmic::cosmic_config::Error>, Self)> { Ok(Self($read)) }
            fn update_keys<T: AsRef<str>>(&mut self, $cfg: &::cosmic::cosmic_config::Config, keys: &[T]) -> (Vec<::cosmic::cosmic_config::Error>, Vec<&'static str>) {
                if keys.iter().any(|k| k.as_ref() == $key) { self.0 = $read; (Vec::new(), vec![$key]) } else { (Vec::new(), Vec::new()) }
            }
        }
        impl $name {
            $vis fn subscription(id: &'static str) -> ::cosmic::iced::Subscription<$ty> {
                ::cosmic::cosmic_config::config_subscription::<_, Self>(::std::any::TypeId::of::<Self>(), ::std::borrow::Cow::Borrowed(id), 1).map(|u| u.config.0)
            }
        }
    };
}

#[macro_export]
macro_rules! init_tracing {
    () => {{
        let filter = ::tracing_subscriber::EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| ::tracing_subscriber::EnvFilter::new("info"));
        ::tracing_subscriber::fmt().with_env_filter(filter).init();
    }};
}

#[macro_export]
macro_rules! impl_layer_shell_boilerplate {
    ($app:ty) => {
        impl ::cosmic::cctk::sctk::compositor::CompositorHandler for $app {
            fn scale_factor_changed(&mut self, _: &::cosmic::cctk::wayland_client::Connection, _: &::cosmic::cctk::wayland_client::QueueHandle<Self>, _: &::cosmic::cctk::wayland_client::protocol::wl_surface::WlSurface, _: i32) {}
            fn transform_changed(&mut self, _: &::cosmic::cctk::wayland_client::Connection, _: &::cosmic::cctk::wayland_client::QueueHandle<Self>, _: &::cosmic::cctk::wayland_client::protocol::wl_surface::WlSurface, _: ::cosmic::cctk::wayland_client::protocol::wl_output::Transform) {}
            fn frame(&mut self, _: &::cosmic::cctk::wayland_client::Connection, _: &::cosmic::cctk::wayland_client::QueueHandle<Self>, _: &::cosmic::cctk::wayland_client::protocol::wl_surface::WlSurface, _: u32) {}
            fn surface_enter(&mut self, _: &::cosmic::cctk::wayland_client::Connection, _: &::cosmic::cctk::wayland_client::QueueHandle<Self>, _: &::cosmic::cctk::wayland_client::protocol::wl_surface::WlSurface, _: &::cosmic::cctk::wayland_client::protocol::wl_output::WlOutput) {}
            fn surface_leave(&mut self, _: &::cosmic::cctk::wayland_client::Connection, _: &::cosmic::cctk::wayland_client::QueueHandle<Self>, _: &::cosmic::cctk::wayland_client::protocol::wl_surface::WlSurface, _: &::cosmic::cctk::wayland_client::protocol::wl_output::WlOutput) {}
        }
        impl ::cosmic::cctk::sctk::seat::SeatHandler for $app {
            fn seat_state(&mut self) -> &mut ::cosmic::cctk::sctk::seat::SeatState { &mut self.seat }
            fn new_seat(&mut self, _: &::cosmic::cctk::wayland_client::Connection, _: &::cosmic::cctk::wayland_client::QueueHandle<Self>, _: ::cosmic::cctk::wayland_client::protocol::wl_seat::WlSeat) {}
            fn new_capability(&mut self, _: &::cosmic::cctk::wayland_client::Connection, qh: &::cosmic::cctk::wayland_client::QueueHandle<Self>, seat: ::cosmic::cctk::wayland_client::protocol::wl_seat::WlSeat, cap: ::cosmic::cctk::sctk::seat::Capability) {
                if cap == ::cosmic::cctk::sctk::seat::Capability::Pointer && let Ok(p) = self.seat.get_pointer(qh, &seat) { self.ptrs.push(p); }
            }
            fn remove_capability(&mut self, _: &::cosmic::cctk::wayland_client::Connection, _: &::cosmic::cctk::wayland_client::QueueHandle<Self>, _: ::cosmic::cctk::wayland_client::protocol::wl_seat::WlSeat, cap: ::cosmic::cctk::sctk::seat::Capability) {
                if cap == ::cosmic::cctk::sctk::seat::Capability::Pointer { for p in self.ptrs.drain(..) { p.release(); } }
            }
            fn remove_seat(&mut self, _: &::cosmic::cctk::wayland_client::Connection, _: &::cosmic::cctk::wayland_client::QueueHandle<Self>, _: ::cosmic::cctk::wayland_client::protocol::wl_seat::WlSeat) {}
        }
        impl ::cosmic::cctk::sctk::shm::ShmHandler for $app {
            fn shm_state(&mut self) -> &mut ::cosmic::cctk::sctk::shm::Shm { &mut self.shm }
        }
        impl ::cosmic::cctk::sctk::registry::ProvidesRegistryState for $app {
            fn registry(&mut self) -> &mut ::cosmic::cctk::sctk::registry::RegistryState { &mut self.reg }
            ::cosmic::cctk::sctk::registry_handlers![OutputState, SeatState];
        }
        ::cosmic::cctk::sctk::delegate_compositor!($app);
        ::cosmic::cctk::sctk::delegate_output!($app);
        ::cosmic::cctk::sctk::delegate_shm!($app);
        ::cosmic::cctk::sctk::delegate_seat!($app);
        ::cosmic::cctk::sctk::delegate_pointer!($app);
        ::cosmic::cctk::sctk::delegate_layer!($app);
        ::cosmic::cctk::sctk::delegate_registry!($app);
    };
}

#[macro_export]
macro_rules! impl_screencopy_boilerplate {
    ($app:ty) => {
        impl ::cosmic::cctk::screencopy::ScreencopyHandler for $app {
            fn screencopy_state(&mut self) -> &mut ::cosmic::cctk::screencopy::ScreencopyState { &mut self.screencopy }
            fn init_done(&mut self, _: &::cosmic::cctk::wayland_client::Connection, _: &::cosmic::cctk::wayland_client::QueueHandle<Self>, s: &::cosmic::cctk::screencopy::CaptureSession, f: &::cosmic::cctk::screencopy::Formats) {
                if let Some(d) = s.data::<$crate::screencopy::CaptureSessionData>() { d.note_formats(f); }
            }
            fn ready(&mut self, _: &::cosmic::cctk::wayland_client::Connection, _: &::cosmic::cctk::wayland_client::QueueHandle<Self>, f: &::cosmic::cctk::screencopy::CaptureFrame, fr: ::cosmic::cctk::screencopy::Frame) {
                if let Some(d) = f.data::<$crate::screencopy::CaptureFrameData>() { d.note_ready(fr.transform); }
            }
            fn failed(&mut self, _: &::cosmic::cctk::wayland_client::Connection, _: &::cosmic::cctk::wayland_client::QueueHandle<Self>, f: &::cosmic::cctk::screencopy::CaptureFrame, r: ::cosmic::cctk::wayland_client::WEnum<::cosmic::cctk::screencopy::FailureReason>) {
                if let Some(d) = f.data::<$crate::screencopy::CaptureFrameData>() { d.note_failed(r); }
            }
            fn stopped(&mut self, _: &::cosmic::cctk::wayland_client::Connection, _: &::cosmic::cctk::wayland_client::QueueHandle<Self>, s: &::cosmic::cctk::screencopy::CaptureSession) { if let Some(d) = s.data::<$crate::screencopy::CaptureSessionData>() { d.note_stopped(); } }
        }
        impl ::cosmic::cctk::wayland_client::Dispatch<::cosmic::cctk::wayland_client::protocol::wl_shm_pool::WlShmPool, ()> for $app {
            fn event(_: &mut Self, _: &::cosmic::cctk::wayland_client::protocol::wl_shm_pool::WlShmPool, _: ::cosmic::cctk::wayland_client::protocol::wl_shm_pool::Event, _: &(), _: &::cosmic::cctk::wayland_client::Connection, _: &::cosmic::cctk::wayland_client::QueueHandle<Self>) {}
        }
        ::cosmic::cctk::delegate_screencopy!($app);
        impl ::cosmic::cctk::wayland_client::Dispatch<::cosmic::cctk::wayland_client::protocol::wl_buffer::WlBuffer, ()> for $app {
            fn event(_: &mut Self, _: &::cosmic::cctk::wayland_client::protocol::wl_buffer::WlBuffer, _: ::cosmic::cctk::wayland_client::protocol::wl_buffer::Event, _: &(), _: &::cosmic::cctk::wayland_client::Connection, _: &::cosmic::cctk::wayland_client::QueueHandle<Self>) {}
        }
        impl ::cosmic::cctk::wayland_client::Dispatch<::cosmic::cctk::wayland_protocols::wp::linux_dmabuf::zv1::client::zwp_linux_dmabuf_v1::ZwpLinuxDmabufV1, ()> for $app {
            fn event(_: &mut Self, _: &::cosmic::cctk::wayland_protocols::wp::linux_dmabuf::zv1::client::zwp_linux_dmabuf_v1::ZwpLinuxDmabufV1, _: ::cosmic::cctk::wayland_protocols::wp::linux_dmabuf::zv1::client::zwp_linux_dmabuf_v1::Event, _: &(), _: &::cosmic::cctk::wayland_client::Connection, _: &::cosmic::cctk::wayland_client::QueueHandle<Self>) {}
        }
        impl ::cosmic::cctk::wayland_client::Dispatch<::cosmic::cctk::wayland_protocols::wp::linux_dmabuf::zv1::client::zwp_linux_buffer_params_v1::ZwpLinuxBufferParamsV1, ()> for $app {
            fn event(_: &mut Self, _: &::cosmic::cctk::wayland_protocols::wp::linux_dmabuf::zv1::client::zwp_linux_buffer_params_v1::ZwpLinuxBufferParamsV1, _: ::cosmic::cctk::wayland_protocols::wp::linux_dmabuf::zv1::client::zwp_linux_buffer_params_v1::Event, _: &(), _: &::cosmic::cctk::wayland_client::Connection, _: &::cosmic::cctk::wayland_client::QueueHandle<Self>) {}
        }
    };
}

#[macro_export]
macro_rules! impl_empty_toplevel_manager_boilerplate {
    ($app:ty, $field:ident) => {
        impl ::cosmic::cctk::toplevel_management::ToplevelManagerHandler for $app {
            fn toplevel_manager_state(&mut self) -> &mut ::cosmic::cctk::toplevel_management::ToplevelManagerState { &mut self.$field }
            fn capabilities(&mut self, _: &::cosmic::cctk::wayland_client::Connection, _: &::cosmic::cctk::wayland_client::QueueHandle<Self>, _: Vec<::cosmic::cctk::wayland_client::WEnum<::cosmic::cctk::cosmic_protocols::toplevel_management::v1::client::zcosmic_toplevel_manager_v1::ZcosmicToplelevelManagementCapabilitiesV1>>) {}
        }
        ::cosmic::cctk::delegate_toplevel_manager!($app);
    };
}

pub fn write_atomic(path: &Path, content: &str) -> io::Result<()> {
    if let Some(p) = path.parent() { fs::create_dir_all(p)?; }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, content)?;
    fs::rename(&tmp, path)
}

pub fn save_ron_atomic<T: serde::Serialize>(path: &Path, value: &T) -> io::Result<()> {
    let s = ron::ser::to_string_pretty(value, ron::ser::PrettyConfig::default())
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
    write_atomic(path, &format!("{s}\n"))
}

pub fn load_ron_or_default<T: serde::de::DeserializeOwned + Default>(path: &Path) -> T {
    fs::read_to_string(path).ok().and_then(|raw| ron::from_str(&raw).ok()).unwrap_or_default()
}

pub fn find_asset(name: &str) -> Option<PathBuf> {
    let mut roots: Vec<PathBuf> = std::env::var("AERO_GLASS_ASSETS_DIR").ok().map(PathBuf::from).into_iter().collect();
    if let Ok(xdg) = std::env::var("XDG_DATA_DIRS") {
        roots.extend(xdg.split(':').filter(|s| !s.is_empty()).map(|d| PathBuf::from(d).join("aerospace")));
    }
    roots.push(PathBuf::from("/run/current-system/sw/share/aerospace"));
    roots.into_iter().map(|r| r.join(name)).find(|p| p.is_file())
}

pub fn connect_privileged_wayland() -> Option<cosmic::cctk::wayland_client::Connection> {
    if let Ok(s) = std::env::var("X_PRIVILEGED_WAYLAND_SOCKET") && let Ok(fd) = s.parse::<RawFd>() {
        let stream = unsafe { UnixStream::from_raw_fd(fd) };
        if let Ok(conn) = cosmic::cctk::wayland_client::Connection::from_socket(stream) { return Some(conn); }
    }
    cosmic::cctk::wayland_client::Connection::connect_to_env().ok()
}

pub fn connect_host_wayland() -> Option<cosmic::cctk::wayland_client::Connection> {
    let d = PathBuf::from(std::env::var_os("WAYLAND_DISPLAY")?);
    let sock = if d.is_absolute() { d } else { PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join(d) };
    cosmic::cctk::wayland_client::Connection::from_socket(UnixStream::connect(sock).ok()?).ok()
}

/// Select the tiny-skia CPU renderer unless ICED_BACKEND was explicitly
/// pinned. Call at process start before any threads exist so light applets do
/// not open GPU devices when workspace feature unification enables wgpu.
pub fn prefer_tiny_skia() {
    if std::env::var_os("ICED_BACKEND").is_none() {
        // SAFETY: called at process start before the executor or worker threads spawn.
        unsafe { std::env::set_var("ICED_BACKEND", "tiny-skia"); }
    }
}

pub fn panel_output_name() -> Option<String> {
    std::env::var("COSMIC_PANEL_OUTPUT").ok().filter(|s| !s.trim().is_empty())
}

pub fn matches_output_name(target: &str, candidate: Option<&str>) -> bool {
    target.is_empty() || candidate == Some(target)
}

pub fn spawn_wayland_subscription<Id: 'static, Req: Send + 'static, Ev: Send + 'static>(
    cap: usize,
    make_ready: fn(cosmic::cctk::sctk::reexports::calloop::channel::Sender<Req>) -> Ev,
    run: fn(
        cosmic::iced::futures::channel::mpsc::Sender<Ev>,
        cosmic::cctk::sctk::reexports::calloop::channel::Channel<Req>,
    ),
) -> cosmic::iced::Subscription<Ev> {
    use cosmic::iced::futures::SinkExt;
    cosmic::iced::Subscription::run_with(
        (std::any::TypeId::of::<Id>(), cap, make_ready, run),
        |&(_, cap, make_ready, run)| {
            cosmic::iced::stream::channel(
                cap,
                move |mut out: cosmic::iced::futures::channel::mpsc::Sender<Ev>| async move {
                    let (tx, rx) = cosmic::cctk::sctk::reexports::calloop::channel::channel::<Req>();
                    let _ = out.send(make_ready(tx)).await;
                    std::thread::spawn(move || run(out, rx));
                    cosmic::iced::futures::future::pending::<()>().await;
                },
            )
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn write_atomic_creates_parents_and_replaces_file() {
        let dir = std::env::temp_dir().join(format!("aero-write-atomic-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("nested").join("sample.ron");
        write_atomic(&path, "first\n").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "first\n");
        write_atomic(&path, "second\n").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "second\n");
        assert!(!path.with_extension("tmp").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
