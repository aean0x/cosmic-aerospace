// SPDX-License-Identifier: GPL-3.0-only

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use aero_common::panel::PanelMetrics;
use cosmic::Element;
use cosmic::iced::alignment::{Horizontal, Vertical};
use cosmic::iced::widget::{image, stack};
use cosmic::iced::{Length, Padding};
use cosmic::widget::{self, container};

use crate::orb_bleed::BleedAnchor;

/// Windows 7 Start orb idle <-> hover crossfade duration (~300ms).
pub const ORB_HOVER_FADE_MS: f32 = 300.0;

/// How long pointer-leave events are deferred after closing the menu via the orb, covering
/// the Wayland popup teardown's transient leave/enter on the panel surface.
pub const ORB_CLOSE_GRACE_MS: u64 = 150;

pub const KNOWN_ORB_VARIANTS: &[&str] = &[
    "nixos",
    "arch",
    "fedora",
    "popos",
    "opensuse",
    "ubuntu",
    "debian",
    "linuxmint",
    "cachyos",
    "endeavouros",
    "manjaro",
    "bazzite",
    "nobara",
    "garuda",
    "gentoo",
    "void",
    "alpine",
    "kali",
    "zorin",
    "elementary",
    "solus",
    "rocky",
    "almalinux",
    "mx",
    "slackware",
    "cosmic",
];

#[derive(Debug, Clone)]
pub struct OrbFrameRgba {
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<Vec<u8>>,
}

impl OrbFrameRgba {
    pub fn slice_rows(&self, y0: u32, y1: u32) -> Self {
        let start = y0.min(self.height);
        let end = y1.clamp(start, self.height);
        let out_h = end - start;
        let row_bytes = (self.width * 4) as usize;
        let byte_start = start as usize * row_bytes;
        let byte_end = end as usize * row_bytes;
        let buf = self.rgba[byte_start..byte_end].to_vec();
        Self {
            width: self.width,
            height: out_h,
            rgba: Arc::new(buf),
        }
    }

    pub fn to_handle(&self) -> image::Handle {
        image::Handle::from_rgba(self.width, self.height, (*self.rgba).clone())
    }

    /// Returns the tight logical horizontal span `(x, width)` covering all non-transparent pixels
    /// (`alpha > 8`), scaled into `slot_w`. Falls back to `(0, slot_w)` if empty.
    pub fn tight_logical_x_span(&self, slot_w: u32) -> (i32, i32) {
        if self.width == 0 || self.height == 0 || slot_w == 0 {
            return (0, slot_w as i32);
        }
        let mut min_x = self.width;
        let mut max_x = 0u32;
        for y in 0..self.height {
            for x in 0..self.width {
                let a = self.rgba[((y * self.width + x) * 4 + 3) as usize];
                if a > 8 {
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                }
            }
        }
        if min_x > max_x {
            return (0, slot_w as i32);
        }
        let scale = slot_w as f32 / self.width as f32;
        let lx0 = (min_x as f32 * scale).floor() as i32;
        let lx1 = ((max_x + 1) as f32 * scale).ceil() as i32;
        let clamped_x0 = lx0.clamp(0, slot_w as i32);
        let clamped_w = (lx1 - clamped_x0).clamp(1, slot_w as i32 - clamped_x0);
        (clamped_x0, clamped_w)
    }
}

#[derive(Debug, Clone)]
pub struct OrbBleedSprites {
    pub normal: OrbFrameRgba,
    pub hover: OrbFrameRgba,
    pub pressed: OrbFrameRgba,
    /// Tight logical horizontal input span `(x, width)` for the protruding arc.
    pub input_x_span: (i32, i32),
}

pub struct OrbSprites {
    pub normal: image::Handle,
    pub hover: image::Handle,
    pub pressed: image::Handle,
    pub normal_rgba: OrbFrameRgba,
    pub hover_rgba: OrbFrameRgba,
    pub pressed_rgba: OrbFrameRgba,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct SliceKey {
    bar_h: u32,
    orb_h: u32,
    slot_w: u32,
    anchor: BleedAnchor,
}

pub struct OrbSlicedCache {
    key: SliceKey,
    pub body_normal: image::Handle,
    pub body_hover: image::Handle,
    pub body_pressed: image::Handle,
    pub bleed_pressed: image::Handle,
    pub bleed_sprites: Arc<OrbBleedSprites>,
}

impl OrbSprites {
    /// Splits the full 3-state orb frames into the in-panel `body` slice and the protruding
    /// `bleed` slice for a small horizontal taskbar (`orb_h > bar_h`).
    pub fn slice_for_bleed(
        &self,
        bar_h: u32,
        orb_h: u32,
        slot_w: u32,
        anchor: BleedAnchor,
    ) -> Option<OrbSlicedCache> {
        let overflow_px = orb_h.saturating_sub(bar_h);
        if overflow_px == 0 || matches!(anchor, BleedAnchor::None) {
            return None;
        }
        let frame_h = self.normal_rgba.height;
        if frame_h < 2 {
            return None;
        }
        // Windows 7 vertically centers the orb on the smaller taskbar: half the overflow
        // protrudes past the inner edge, the other half is clipped at the screen edge.
        // 30px bar / 40px orb -> 5px bleed, middle 30px body, 5px screen-edge clip
        // (rows 0..10 bleed, 10..70 body, 70..80 clipped on the 2x 80px sprite).
        let bleed_px = ((overflow_px as f32) / 2.0).round() as u32;
        let clip_px = overflow_px - bleed_px;
        let rows = |logical: u32| -> u32 {
            ((logical as f32 / orb_h.max(1) as f32) * frame_h as f32).round() as u32
        };

        let (bleed_y0, bleed_y1, body_y0, body_y1) = match anchor {
            BleedAnchor::Bottom => {
                let b = rows(bleed_px).clamp(1, frame_h - 1);
                let end = rows(bleed_px + bar_h).clamp(b + 1, frame_h);
                (0, b, b, end)
            }
            BleedAnchor::Top => {
                let start = rows(clip_px).min(frame_h - 2);
                let end = rows(clip_px + bar_h).clamp(start + 1, frame_h - 1);
                (end, frame_h, start, end)
            }
            BleedAnchor::None => return None,
        };

        let bleed_normal = self.normal_rgba.slice_rows(bleed_y0, bleed_y1);
        let bleed_hover = self.hover_rgba.slice_rows(bleed_y0, bleed_y1);
        let bleed_pressed_rgba = self.pressed_rgba.slice_rows(bleed_y0, bleed_y1);
        let input_x_span = bleed_normal.tight_logical_x_span(slot_w);

        let body_normal = self.normal_rgba.slice_rows(body_y0, body_y1).to_handle();
        let body_hover = self.hover_rgba.slice_rows(body_y0, body_y1).to_handle();
        let body_pressed = self.pressed_rgba.slice_rows(body_y0, body_y1).to_handle();
        let bleed_pressed = bleed_pressed_rgba.to_handle();

        Some(OrbSlicedCache {
            key: SliceKey {
                bar_h,
                orb_h,
                slot_w,
                anchor,
            },
            body_normal,
            body_hover,
            body_pressed,
            bleed_pressed,
            bleed_sprites: Arc::new(OrbBleedSprites {
                normal: bleed_normal,
                hover: bleed_hover,
                pressed: bleed_pressed_rgba,
                input_x_span,
            }),
        })
    }
}

pub struct OrbState {
    pub sprites: Option<OrbSprites>,
    pub sliced: Option<OrbSlicedCache>,
    pub hovered: bool,
    pub panel_hovered: bool,
    pub bleed_hovered: bool,
    pub hover_progress: f32,
    pub hover_last_tick: Option<Instant>,
    /// Set after closing the menu by clicking the orb: a pointer leave that arrives while
    /// the popup tears down is deferred so it can't reset the orb back to idle.
    pub close_grace: Option<u64>,
    pub close_grace_seq: u64,
    pub pending_leave: bool,
}

impl OrbState {
    pub fn load() -> Self {
        let sprites = load_orb_sprites();
        if sprites.is_none() {
            tracing::warn!("Start orb sprite asset not found; falling back to icon button");
        }
        Self {
            sprites,
            sliced: None,
            hovered: false,
            panel_hovered: false,
            bleed_hovered: false,
            hover_progress: 0.0,
            hover_last_tick: None,
            close_grace: None,
            close_grace_seq: 0,
            pending_leave: false,
        }
    }

    /// Ensures sliced body/bleed sprites are cached for the current panel metrics & anchor.
    /// Returns the bleed RGBA sprites when bleed is active, or `None` on normal/large taskbars.
    pub fn ensure_slices(
        &mut self,
        pm: &PanelMetrics,
        anchor: BleedAnchor,
    ) -> Option<Arc<OrbBleedSprites>> {
        let bar_h = pm.bar_h.round() as u32;
        let orb_h = pm.orb_size.round() as u32;
        let slot_w = pm.start_slot_w.round() as u32;
        if orb_h <= bar_h || matches!(anchor, BleedAnchor::None) {
            self.sliced = None;
            return None;
        }
        let key = SliceKey {
            bar_h,
            orb_h,
            slot_w,
            anchor,
        };
        if self.sliced.as_ref().is_some_and(|c| c.key == key) {
            return self.sliced.as_ref().map(|c| Arc::clone(&c.bleed_sprites));
        }
        self.sliced = self
            .sprites
            .as_ref()
            .and_then(|s| s.slice_for_bleed(bar_h, orb_h, slot_w, anchor));
        self.sliced.as_ref().map(|c| Arc::clone(&c.bleed_sprites))
    }

    pub fn is_animating(&self, popup_open: bool) -> bool {
        !popup_open && orb_hover_is_animating(self.hover_progress, self.hovered)
    }

    /// Returns true when a hover event was absorbed by the post-click-close grace window.
    pub fn defer_leave_during_close_grace(&mut self, entered: bool, popup_open: bool) -> bool {
        if self.close_grace.is_none() || popup_open {
            return false;
        }
        if entered {
            // Popup teardown dropped and re-entered pointer focus: stay fully hovered.
            self.pending_leave = false;
            self.hovered = true;
        } else {
            self.pending_leave = true;
        }
        true
    }

    fn sync_effective_hover(&mut self, popup_open: bool) {
        let prev = self.hovered;
        self.hovered = (self.panel_hovered || self.bleed_hovered) && !popup_open;
        if self.hovered != prev {
            self.hover_last_tick = Some(Instant::now());
        }
    }

    pub fn on_hover(&mut self, entered: bool, popup_open: bool) {
        self.panel_hovered = entered;
        if self.defer_leave_during_close_grace(entered || self.bleed_hovered, popup_open) {
            return;
        }
        self.sync_effective_hover(popup_open);
    }

    pub fn on_bleed_hover(&mut self, entered: bool, popup_open: bool) {
        self.bleed_hovered = entered;
        if self.defer_leave_during_close_grace(entered || self.panel_hovered, popup_open) {
            return;
        }
        self.sync_effective_hover(popup_open);
    }

    pub fn on_window_hover(&mut self, is_main_window: bool, popup_open: bool, entered: bool) {
        if is_main_window {
            self.panel_hovered = entered;
            if self.defer_leave_during_close_grace(entered || self.bleed_hovered, popup_open) {
                return;
            }
            self.sync_effective_hover(popup_open);
        }
    }

    pub fn on_tick(&mut self, popup_open: bool) {
        if popup_open {
            self.hover_progress = 0.0;
            self.hover_last_tick = None;
        } else {
            let now = Instant::now();
            let dt_ms = self
                .hover_last_tick
                .map(|t| now.saturating_duration_since(t).as_secs_f32() * 1000.0)
                .unwrap_or(16.0)
                .min(100.0);
            self.hover_last_tick = Some(now);
            if !step_orb_hover_progress(&mut self.hover_progress, self.hovered, dt_ms) {
                self.hover_last_tick = None;
            }
        }
    }

    pub fn on_popup_open(&mut self) {
        self.hovered = false;
        self.panel_hovered = false;
        self.bleed_hovered = false;
        self.hover_progress = 0.0;
        self.hover_last_tick = None;
        self.close_grace = None;
        self.pending_leave = false;
    }

    pub fn on_popup_close_reset(&mut self) {
        self.hovered = false;
        self.panel_hovered = false;
        self.bleed_hovered = false;
        self.hover_progress = 0.0;
        self.hover_last_tick = None;
    }

    /// Closing the menu by clicking the orb leaves the pointer on it: drop straight
    /// from pressed to fully hovered without replaying the idle -> hover fade, and arm
    /// the 150ms Wayland popup-teardown leave grace window.
    pub fn on_click_close(&mut self) -> u64 {
        settle_orb_hover_after_click_close(
            &mut self.hovered,
            &mut self.hover_progress,
            &mut self.hover_last_tick,
        );
        self.close_grace_seq += 1;
        let seq = self.close_grace_seq;
        self.close_grace = Some(seq);
        self.pending_leave = false;
        seq
    }

    pub fn on_close_grace_expired(&mut self, seq: u64) {
        if self.close_grace == Some(seq) {
            self.close_grace = None;
            if std::mem::take(&mut self.pending_leave)
                && self.hovered
                && !self.panel_hovered
                && !self.bleed_hovered
            {
                self.hovered = false;
                self.hover_last_tick = Some(Instant::now());
            }
        }
    }

    pub fn view<'a, M: 'a>(&'a self, popup_open: bool, pm: &PanelMetrics) -> Element<'a, M> {
        let orb_widget: Element<'a, M> = if let Some(sliced) = &self.sliced {
            self.render_sprite_handles(
                &sliced.body_normal,
                &sliced.body_hover,
                &sliced.body_pressed,
                popup_open,
                pm.start_slot_w,
                pm.bar_h,
            )
        } else if let Some(orb) = &self.sprites {
            self.render_sprite_handles(
                &orb.normal,
                &orb.hover,
                &orb.pressed,
                popup_open,
                pm.start_slot_w,
                pm.bar_h,
            )
        } else {
            container(
                widget::icon::from_name("start-here")
                    .size(if pm.small_icons { 20 } else { 32 })
                    .icon(),
            )
            .width(Length::Fixed(pm.orb_size.min(pm.bar_h)))
            .height(Length::Fixed(pm.orb_size.min(pm.bar_h)))
            .align_x(Horizontal::Center)
            .align_y(Vertical::Center)
            .into()
        };

        container(orb_widget)
            .width(Length::Fixed(pm.start_slot_w))
            .height(Length::Fixed(pm.bar_h))
            .padding(Padding::ZERO)
            .align_x(Horizontal::Center)
            .align_y(Vertical::Center)
            .into()
    }

    /// Renders the protruding pressed-orb arc overlaid on top of the Start menu's taskbar-adjacent
    /// corner on small taskbars, so the orb visually sits on top of the open Start menu like Win7.
    pub fn view_bleed_overlay<'a, M: 'a>(&'a self, pm: &PanelMetrics) -> Option<Element<'a, M>> {
        let bleed_h = pm.orb_bleed_px();
        if bleed_h <= 0.0 {
            return None;
        }
        let sliced = self.sliced.as_ref()?;
        Some(
            container(
                image(sliced.bleed_pressed.clone())
                    .width(Length::Fixed(pm.start_slot_w))
                    .height(Length::Fixed(bleed_h)),
            )
            .width(Length::Fixed(pm.start_slot_w))
            .height(Length::Fixed(bleed_h))
            .padding(Padding::ZERO)
            .into(),
        )
    }

    fn render_sprite_handles<'a, M: 'a>(
        &'a self,
        normal: &image::Handle,
        hover: &image::Handle,
        pressed: &image::Handle,
        popup_open: bool,
        img_w: f32,
        img_h: f32,
    ) -> Element<'a, M> {
        if popup_open {
            image(pressed.clone())
                .width(Length::Fixed(img_w))
                .height(Length::Fixed(img_h))
                .into()
        } else if self.hover_progress >= 0.999 {
            image(hover.clone())
                .width(Length::Fixed(img_w))
                .height(Length::Fixed(img_h))
                .into()
        } else if self.hover_progress <= 0.001 {
            image(normal.clone())
                .width(Length::Fixed(img_w))
                .height(Length::Fixed(img_h))
                .into()
        } else {
            // Smooth 300ms Win7 Start orb idle <-> hover crossfade: normal at full opacity
            // underneath + hover overlaid at hover_progress avoids any mid-fade alpha dip.
            stack(vec![
                image(normal.clone())
                    .width(Length::Fixed(img_w))
                    .height(Length::Fixed(img_h))
                    .into(),
                image(hover.clone())
                    .width(Length::Fixed(img_w))
                    .height(Length::Fixed(img_h))
                    .opacity(self.hover_progress)
                    .into(),
            ])
            .width(Length::Fixed(img_w))
            .height(Length::Fixed(img_h))
            .into()
        }
    }
}

pub fn match_distro_token(tok: &str) -> Option<&'static str> {
    match tok {
        "nixos" => Some("nixos"),
        "arch" | "archlinux" | "archarm" => Some("arch"),
        "fedora" => Some("fedora"),
        "pop" | "popos" | "pop_os" | "pop!_os" => Some("popos"),
        "suse" | "sles" => Some("opensuse"),
        t if t.starts_with("opensuse") => Some("opensuse"),
        "ubuntu" => Some("ubuntu"),
        "debian" | "raspbian" => Some("debian"),
        "linuxmint" | "mint" | "lmde" => Some("linuxmint"),
        "cachyos" => Some("cachyos"),
        "endeavouros" => Some("endeavouros"),
        t if t.starts_with("manjaro") => Some("manjaro"),
        "bazzite" => Some("bazzite"),
        "nobara" => Some("nobara"),
        "garuda" | "garudalinux" => Some("garuda"),
        "gentoo" | "funtoo" => Some("gentoo"),
        "void" | "voidlinux" => Some("void"),
        "alpine" | "alpinelinux" => Some("alpine"),
        "kali" | "kalilinux" => Some("kali"),
        "zorin" | "zorinos" => Some("zorin"),
        "elementary" | "elementaryos" => Some("elementary"),
        "solus" => Some("solus"),
        "rocky" | "rockylinux" => Some("rocky"),
        "almalinux" | "alma" => Some("almalinux"),
        "mx" | "mxlinux" => Some("mx"),
        "slackware" => Some("slackware"),
        "rhel" | "centos" => Some("fedora"),
        _ => None,
    }
}

/// Maps /etc/os-release contents (ID= first, then ID_LIKE= tokens) to one of the
/// bundled Evolved Aero Start orb variants, falling back to "cosmic".
pub fn parse_os_release_orb_variant(content: &str) -> &'static str {
    let mut id: Option<String> = None;
    let mut id_like: Option<String> = None;
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let val = v
                .trim()
                .trim_matches(|c| c == '"' || c == '\'')
                .to_ascii_lowercase();
            match k.trim() {
                "ID" => id = Some(val),
                "ID_LIKE" => id_like = Some(val),
                _ => {}
            }
        }
    }
    if let Some(primary) = &id
        && let Some(variant) = match_distro_token(primary)
    {
        return variant;
    }
    if let Some(likes) = &id_like {
        for tok in likes.split_whitespace() {
            if let Some(variant) = match_distro_token(tok) {
                return variant;
            }
        }
    }
    "cosmic"
}

pub fn detect_distro_orb_variant() -> &'static str {
    if let Ok(override_val) = std::env::var("AERO_START_ORB") {
        let norm = override_val.trim().to_ascii_lowercase();
        if let Some(&v) = KNOWN_ORB_VARIANTS.iter().find(|&&k| k == norm) {
            return v;
        }
    }
    match std::fs::read_to_string("/etc/os-release") {
        Ok(content) => parse_os_release_orb_variant(&content),
        Err(_) => "cosmic",
    }
}

pub fn load_orb_sprites_from_path(path: &Path) -> Option<OrbSprites> {
    let img = ::image::open(path).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    if h < 3 || w == 0 {
        return None;
    }
    let frame_h = h / 3;
    let slice = |frame_idx: u32| -> (image::Handle, OrbFrameRgba) {
        let mut buf = Vec::with_capacity((w * frame_h * 4) as usize);
        let y0 = frame_idx * frame_h;
        for y in y0..(y0 + frame_h) {
            for x in 0..w {
                buf.extend_from_slice(&img.get_pixel(x, y).0);
            }
        }
        let handle = image::Handle::from_rgba(w, frame_h, buf.clone());
        let raw = OrbFrameRgba {
            width: w,
            height: frame_h,
            rgba: Arc::new(buf),
        };
        (handle, raw)
    };
    let (normal, normal_rgba) = slice(0);
    let (hover, hover_rgba) = slice(1);
    let (pressed, pressed_rgba) = slice(2);
    Some(OrbSprites {
        normal,
        hover,
        pressed,
        normal_rgba,
        hover_rgba,
        pressed_rgba,
    })
}

pub fn load_orb_sprites() -> Option<OrbSprites> {
    let variant = detect_distro_orb_variant();
    let distro_asset = format!("orbs/orb-{variant}.png");
    for candidate in [distro_asset.as_str(), "orbs/orb-cosmic.png"] {
        if let Some(path) = aero_common::find_asset(candidate)
            && let Some(sprites) = load_orb_sprites_from_path(&path)
        {
            tracing::info!(
                variant,
                asset = candidate,
                "loaded Start orb sprites"
            );
            return Some(sprites);
        }
    }
    None
}

/// Closing the menu by clicking the orb leaves the pointer on it: jump straight to hovered.
pub fn settle_orb_hover_after_click_close(
    hovered: &mut bool,
    progress: &mut f32,
    last_tick: &mut Option<Instant>,
) {
    *hovered = true;
    *progress = 1.0;
    *last_tick = None;
}

pub fn orb_hover_is_animating(progress: f32, target_hovered: bool) -> bool {
    let target = if target_hovered { 1.0 } else { 0.0 };
    (progress - target).abs() > 0.001
}

/// Advances the Start orb hover crossfade progress by dt_ms toward target_hovered.
/// Returns true while still animating and false once settled at 0.0 or 1.0.
pub fn step_orb_hover_progress(progress: &mut f32, target_hovered: bool, dt_ms: f32) -> bool {
    let target = if target_hovered { 1.0_f32 } else { 0.0_f32 };
    let step = (dt_ms.max(0.0) / ORB_HOVER_FADE_MS).clamp(0.0, 1.0);
    if target > *progress {
        *progress = (*progress + step).min(1.0);
    } else {
        *progress = (*progress - step).max(0.0);
    }
    orb_hover_is_animating(*progress, target_hovered)
}

pub fn apply_orb_window_hover(
    is_main_window: bool,
    popup_open: bool,
    entered: bool,
    hovered: &mut bool,
) {
    if is_main_window {
        *hovered = entered && !popup_open;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os_release_maps_all_26_variants_and_fallback() {
        let cases: &[(&str, &str)] = &[
            ("ID=nixos\nNAME=\"NixOS\"\n", "nixos"),
            ("ID=\"arch\"\n", "arch"),
            ("ID=fedora\n", "fedora"),
            ("ID=pop\nID_LIKE=\"ubuntu debian\"\n", "popos"),
            (
                "ID=\"opensuse-tumbleweed\"\nID_LIKE=\"opensuse suse\"\n",
                "opensuse",
            ),
            ("ID=\"opensuse-leap\"\n", "opensuse"),
            ("ID=ubuntu\nID_LIKE=debian\n", "ubuntu"),
            ("ID=debian\n", "debian"),
            ("ID=linuxmint\nID_LIKE=\"ubuntu debian\"\n", "linuxmint"),
            ("ID=cachyos\nID_LIKE=arch\n", "cachyos"),
            ("ID=endeavouros\nID_LIKE=arch\n", "endeavouros"),
            ("ID=manjaro\nID_LIKE=arch\n", "manjaro"),
            ("ID=manjaro-arm\n", "manjaro"),
            ("ID=bazzite\nID_LIKE=\"fedora\"\n", "bazzite"),
            ("ID=nobara\nID_LIKE=\"fedora\"\n", "nobara"),
            ("ID=garuda\nID_LIKE=arch\n", "garuda"),
            ("ID=gentoo\n", "gentoo"),
            ("ID=\"void\"\n", "void"),
            ("ID=voidlinux\n", "void"),
            ("ID=alpine\n", "alpine"),
            ("ID=kali\nID_LIKE=debian\n", "kali"),
            ("ID=zorin\nID_LIKE=\"ubuntu debian\"\n", "zorin"),
            ("ID=elementary\nID_LIKE=\"ubuntu debian\"\n", "elementary"),
            ("ID=elementaryos\n", "elementary"),
            ("ID=solus\n", "solus"),
            ("ID=\"rocky\"\nID_LIKE=\"rhel centos fedora\"\n", "rocky"),
            (
                "ID=\"almalinux\"\nID_LIKE=\"rhel centos fedora\"\n",
                "almalinux",
            ),
            ("ID=mx\nID_LIKE=debian\n", "mx"),
            ("ID=mxlinux\n", "mx"),
            ("ID=slackware\n", "slackware"),
            // ID_LIKE fallbacks
            ("ID=someubuntuspin\nID_LIKE=\"ubuntu debian\"\n", "ubuntu"),
            ("ID=archcraft\nID_LIKE=arch\n", "arch"),
            ("ID=\"ol\"\nID_LIKE=\"rhel fedora\"\n", "fedora"),
            ("ID=unknownos\n", "cosmic"),
            ("", "cosmic"),
        ];
        for (content, want) in cases {
            assert_eq!(
                parse_os_release_orb_variant(content),
                *want,
                "os-release: {content:?}"
            );
        }
    }

    #[test]
    fn known_orb_variants_cover_all_26_and_have_bundled_assets() {
        assert_eq!(KNOWN_ORB_VARIANTS.len(), 26);
        let mut seen = std::collections::HashSet::new();
        let orbs_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/orbs");
        for v in KNOWN_ORB_VARIANTS {
            assert!(seen.insert(*v), "duplicate variant {v}");
            // The Nix applet build filters assets/ out of the crate source; only
            // check bundled strips when the repo asset tree is present.
            if orbs_dir.is_dir() {
                let p = orbs_dir.join(format!("orb-{v}.png"));
                assert!(p.exists(), "missing bundled strip {}", p.display());
            }
            if *v != "cosmic" {
                assert_eq!(parse_os_release_orb_variant(&format!("ID={v}\n")), *v);
            }
        }
    }

    #[test]
    fn start_orb_hover_transitions_normal_hover_pressed() {
        let mut hovered = false;

        apply_orb_window_hover(true, false, true, &mut hovered);
        assert!(hovered);

        apply_orb_window_hover(false, false, false, &mut hovered);
        assert!(hovered);

        apply_orb_window_hover(true, true, true, &mut hovered);
        assert!(!hovered);

        apply_orb_window_hover(true, false, false, &mut hovered);
        assert!(!hovered);
    }

    #[test]
    fn start_orb_hover_crossfade_takes_300ms_and_settles() {
        let mut progress = 0.0_f32;
        assert!(!orb_hover_is_animating(progress, false));
        assert!(orb_hover_is_animating(progress, true));

        // Halfway through 300ms fade-in (150ms) -> 0.50, still animating.
        assert!(step_orb_hover_progress(&mut progress, true, 150.0));
        assert!((progress - 0.5).abs() < 1e-4);

        // Remaining 150ms -> settles cleanly at 1.0 and stops timer.
        assert!(!step_orb_hover_progress(&mut progress, true, 150.0));
        assert!((progress - 1.0).abs() < 1e-6);

        // Fade back out over 300ms -> 0.50 at 150ms, 0.0 at 300ms.
        assert!(step_orb_hover_progress(&mut progress, false, 150.0));
        assert!((progress - 0.5).abs() < 1e-4);
        assert!(!step_orb_hover_progress(&mut progress, false, 150.0));
        assert!(progress.abs() < 1e-6);
    }

    #[test]
    fn start_orb_click_close_drops_pressed_to_hovered_without_replay() {
        let mut hovered = false;
        let mut progress = 0.0_f32;
        let mut tick = None;
        // Hover in, then click to open: popup shows pressed frame, hover state cleared.
        assert!(!step_orb_hover_progress(&mut progress, true, 300.0));
        progress = 0.0;
        // Click the orb again to close: straight to fully hovered, nothing animating.
        settle_orb_hover_after_click_close(&mut hovered, &mut progress, &mut tick);
        assert!(hovered);
        assert_eq!(progress, 1.0);
        assert!(tick.is_none());
        assert!(!orb_hover_is_animating(progress, hovered));
        // Moving off afterwards fades cleanly 1.0 -> 0.0 over 300ms.
        hovered = false;
        assert!(step_orb_hover_progress(&mut progress, hovered, 150.0));
        assert!((progress - 0.5).abs() < 1e-4);
        assert!(!step_orb_hover_progress(&mut progress, hovered, 150.0));
        assert!(progress.abs() < 1e-6);
    }

    #[test]
    fn bleed_slicing_preserves_exact_rows_and_tight_alpha_bounds() {
        // Synthetic 116x80 frame with opaque orb centered at x=18..98
        let w = 116u32;
        let h = 80u32;
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 18..98 {
                let idx = ((y * w + x) * 4) as usize;
                rgba[idx] = y as u8;
                rgba[idx + 1] = x as u8;
                rgba[idx + 2] = 200;
                rgba[idx + 3] = 255;
            }
        }
        let frame = OrbFrameRgba {
            width: w,
            height: h,
            rgba: Arc::new(rgba),
        };
        let sprites = OrbSprites {
            normal: frame.to_handle(),
            hover: frame.to_handle(),
            pressed: frame.to_handle(),
            normal_rgba: frame.clone(),
            hover_rgba: frame.clone(),
            pressed_rgba: frame,
        };

        // 30px small bottom taskbar, vertically centered orb -> 5px bleed (10px at 2x),
        // middle 30px body (60px at 2x), bottom 5px clipped at the screen edge.
        let sliced = sprites
            .slice_for_bleed(30, 40, 58, BleedAnchor::Bottom)
            .expect("small bottom taskbar should produce bleed slice");
        assert_eq!(sliced.bleed_sprites.normal.width, 116);
        assert_eq!(sliced.bleed_sprites.normal.height, 10);
        match &sliced.body_normal {
            image::Handle::Rgba { height, pixels, .. } => {
                assert_eq!(*height, 60);
                // Body starts at sprite row 10 (red channel encodes the row index).
                assert_eq!(pixels[(0 * 116 + 20) * 4], 10);
                // Body ends before sprite row 70.
                assert_eq!(pixels[(59 * 116 + 20) * 4], 69);
            }
            other => panic!("unexpected body handle {other:?}"),
        }

        // Top-anchored small panel: symmetric -> bottom 5px bleed, top 5px clipped.
        let top = sprites
            .slice_for_bleed(30, 40, 58, BleedAnchor::Top)
            .expect("small top panel should produce bleed slice");
        assert_eq!(top.bleed_sprites.normal.height, 10);
        match (&top.body_normal, &top.bleed_sprites.normal) {
            (
                image::Handle::Rgba { height, pixels, .. },
                bleed,
            ) => {
                assert_eq!(*height, 60);
                assert_eq!(pixels[(0 * 116 + 20) * 4], 10);
                assert_eq!(bleed.rgba[20 * 4], 70);
            }
            other => panic!("unexpected handles {other:?}"),
        }
        // Tight logical x span for 18..98 at 2x -> (9, 40)
        assert_eq!(sliced.bleed_sprites.input_x_span, (9, 40));

        // 40px standard taskbar -> no bleed slice
        assert!(
            sprites
                .slice_for_bleed(40, 40, 58, BleedAnchor::Bottom)
                .is_none()
        );
    }

    #[test]
    fn seamless_hover_across_panel_and_bleed_boundary() {
        let mut orb = OrbState {
            sprites: None,
            sliced: None,
            hovered: false,
            panel_hovered: false,
            bleed_hovered: false,
            hover_progress: 0.0,
            hover_last_tick: None,
            close_grace: None,
            close_grace_seq: 0,
            pending_leave: false,
        };
        orb.on_hover(true, false);
        assert!(orb.hovered);
        // Pointer enters protruding bleed arc before leaving panel body: stays hovered.
        orb.on_bleed_hover(true, false);
        orb.on_hover(false, false);
        assert!(orb.hovered);
        // Pointer leaves bleed arc completely: drops hover.
        orb.on_bleed_hover(false, false);
        assert!(!orb.hovered);
    }
}
