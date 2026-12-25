// SPDX-License-Identifier: GPL-3.0-only
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;
use aero_common::prelude::*;
use cosmic::iced::ContentFit;
use crate::orb_bleed::BleedAnchor;

pub const ORB_HOVER_FADE_MS: f32 = 300.0;
pub const ORB_CLOSE_GRACE_MS: u64 = 150;
pub const KNOWN_ORB_VARIANTS: &[&str] = &[
    "nixos", "arch", "fedora", "popos", "opensuse", "ubuntu", "debian", "linuxmint", "cachyos",
    "endeavouros", "manjaro", "bazzite", "nobara", "garuda", "gentoo", "void", "alpine", "kali",
    "zorin", "elementary", "solus", "rocky", "almalinux", "mx", "slackware", "cosmic",
];

#[derive(Debug, Clone)]
pub struct OrbFrameRgba { pub width: u32, pub height: u32, pub rgba: Arc<Vec<u8>> }
impl OrbFrameRgba {
    pub fn slice_rows(&self, y0: u32, y1: u32) -> Self {
        let (s, rb) = (y0.min(self.height), (self.width * 4) as usize);
        let e = y1.clamp(s, self.height);
        Self { width: self.width, height: e - s, rgba: Arc::new(self.rgba[s as usize * rb..e as usize * rb].to_vec()) }
    }
    pub fn to_handle(&self) -> image::Handle { image::Handle::from_rgba(self.width, self.height, (*self.rgba).clone()) }
    pub fn visible_y_bounds(&self) -> (u32, u32) {
        if self.width == 0 || self.height == 0 { return (0, self.height); }
        let (x0, x1) = (self.width / 4, (self.width * 3 / 4).max(1).min(self.width));
        let (mut mn, mut mx) = (self.height, 0u32);
        for y in 0..self.height {
            for x in x0..x1 {
                if self.rgba[((y * self.width + x) * 4 + 3) as usize] > 128 { mn = mn.min(y); mx = mx.max(y); break; }
            }
        }
        if mn > mx { (0, self.height) } else { (mn, (mx + 1).min(self.height)) }
    }
    /// Soften the bright outermost specular arc at the top apex of the orb for small-taskbar top bleed only.
    /// Preserves the dark outer rim, inner glass highlight, distro logo, and 3-tier hover/pressed pop.
    pub fn soften_small_mode_top_blip(&mut self, y_offset: u32, vis_y0: u32, vis_y1: u32) {
        let vis_h = vis_y1.saturating_sub(vis_y0);
        if self.width < 4 || self.height == 0 || vis_h < 8 { return; }
        let cx = (self.width as f32 - 2.0) * 0.5;
        let cy = (vis_y0 + vis_y1 - 1) as f32 * 0.5;
        let r_outer = vis_h as f32 * 0.5;
        let (r_rim, r_fringe) = (r_outer - 1.7, r_outer - 1.0);
        let rgba = Arc::make_mut(&mut self.rgba);
        for y in 0..self.height {
            let dy = (y_offset + y) as f32 - cy;
            if dy >= 0.0 { continue; }
            for x in 0..self.width {
                let i = ((y * self.width + x) * 4) as usize;
                let a = rgba[i + 3];
                if a == 0 { continue; }
                let dx = x as f32 - cx;
                let dist = dx.hypot(dy);
                let topness = (-dy) / dist.max(1e-4);
                if dist > r_rim && topness > 0.78 {
                    let t_r = ((dist - r_rim) / 1.4).clamp(0.0, 1.0);
                    let t_a = ((topness - 0.78) / 0.14).clamp(0.0, 1.0);
                    let scale_rgb = 1.0 - 0.62 * t_r * t_a;
                    let alpha_fade = ((dist - r_fringe) / 1.3).clamp(0.0, 1.0) * t_a;
                    for ch in 0..3 { rgba[i + ch] = (rgba[i + ch] as f32 * scale_rgb).round().clamp(0.0, 255.0) as u8; }
                    rgba[i + 3] = (a as f32 * (1.0 - 0.85 * alpha_fade)).round().clamp(0.0, 255.0) as u8;
                } else if y < 5 && topness > 0.45 {
                    // Pressed-state inner specular sits just inside the rim and reads as a
                    // white crescent across the open Start menu's bottom border.
                    let lum = rgba[i] as f32 * 0.3 + rgba[i + 1] as f32 * 0.5 + rgba[i + 2] as f32 * 0.2;
                    if lum > 165.0 {
                        let t = ((lum - 165.0) / 70.0).clamp(0.0, 1.0) * (1.0 - y as f32 / 5.0);
                        let scale = 1.0 - 0.42 * t;
                        for ch in 0..3 { rgba[i + ch] = (rgba[i + ch] as f32 * scale).round().clamp(0.0, 255.0) as u8; }
                    }
                }
            }
        }
    }
    pub fn tight_logical_x_span(&self, slot_w: u32) -> (i32, i32) {
        if self.width == 0 || self.height == 0 || slot_w == 0 { return (0, slot_w as i32); }
        let (mut mn, mut mx) = (self.width, 0u32);
        for y in 0..self.height { for x in 0..self.width { if self.rgba[((y * self.width + x) * 4 + 3) as usize] > 8 { mn = mn.min(x); mx = mx.max(x); } } }
        if mn > mx { return (0, slot_w as i32); }
        let sc = slot_w as f32 / self.width as f32;
        let x0 = ((mn as f32 * sc).floor() as i32).clamp(0, slot_w as i32);
        (x0, (((mx + 1) as f32 * sc).ceil() as i32 - x0).clamp(1, slot_w as i32 - x0))
    }
}

#[derive(Debug, Clone)]
pub struct OrbBleedSprites { pub normal: OrbFrameRgba, pub hover: OrbFrameRgba, pub pressed: OrbFrameRgba, pub input_x_span: (i32, i32) }
pub struct OrbSprites { pub normal: image::Handle, pub hover: image::Handle, pub pressed: image::Handle, pub normal_rgba: OrbFrameRgba, pub hover_rgba: OrbFrameRgba, pub pressed_rgba: OrbFrameRgba }
#[derive(Clone, Copy, PartialEq, Eq)] struct SliceKey { bar_h: u32, orb_h: u32, slot_w: u32, anchor: BleedAnchor }
pub struct OrbSlicedCache { key: SliceKey, pub body_normal: image::Handle, pub body_hover: image::Handle, pub body_pressed: image::Handle, pub bleed_pressed: image::Handle, pub bleed_sprites: Arc<OrbBleedSprites> }

impl OrbSprites {
    pub fn slice_for_bleed(&self, bar_h: u32, orb_h: u32, slot_w: u32, anchor: BleedAnchor) -> Option<OrbSlicedCache> {
        let (ov, fh) = (orb_h.saturating_sub(bar_h), self.normal_rgba.height);
        if ov == 0 || anchor == BleedAnchor::None || fh < 2 { return None; }
        let (vy0, vy1) = self.normal_rgba.visible_y_bounds();
        let vis_h = vy1.saturating_sub(vy0);
        if vis_h < 2 { return None; }
        let bleed_rows = ((ov as f32 / orb_h.max(1) as f32) * vis_h as f32).round().clamp(1.0, (vis_h - 1) as f32) as u32;
        let (by0, by1, cy0, cy1) = match anchor {
            BleedAnchor::Bottom => { let split = (vy0 + bleed_rows).clamp(vy0 + 1, vy1 - 1); (vy0, split, split, vy1) }
            BleedAnchor::Top => { let split = vy1.saturating_sub(bleed_rows).clamp(vy0 + 1, vy1 - 1); (split, vy1, vy0, split) }
            BleedAnchor::None => return None,
        };
        let (mut bn, mut bh, mut bpr) = (self.normal_rgba.slice_rows(by0, by1), self.hover_rgba.slice_rows(by0, by1), self.pressed_rgba.slice_rows(by0, by1));
        if anchor == BleedAnchor::Bottom && vy0 > 0 {
            bn.soften_small_mode_top_blip(by0, vy0, vy1);
            bh.soften_small_mode_top_blip(by0, vy0, vy1);
            bpr.soften_small_mode_top_blip(by0, vy0, vy1);
        }
        Some(OrbSlicedCache {
            key: SliceKey { bar_h, orb_h, slot_w, anchor },
            body_normal: self.normal_rgba.slice_rows(cy0, cy1).to_handle(), body_hover: self.hover_rgba.slice_rows(cy0, cy1).to_handle(),
            body_pressed: self.pressed_rgba.slice_rows(cy0, cy1).to_handle(), bleed_pressed: bpr.to_handle(),
            bleed_sprites: Arc::new(OrbBleedSprites { input_x_span: bn.tight_logical_x_span(slot_w), normal: bn, hover: bh, pressed: bpr }),
        })
    }
}

#[derive(Default)]
pub struct OrbState {
    pub sprites: Option<OrbSprites>, pub sliced: Option<OrbSlicedCache>, pub hovered: bool, pub panel_hovered: bool,
    pub bleed_hovered: bool, pub hover_progress: f32, pub hover_last_tick: Option<Instant>,
    pub close_grace: Option<u64>, pub close_grace_seq: u64, pub pending_leave: bool,
}
impl OrbState {
    pub fn load() -> Self {
        let sprites = load_orb_sprites();
        if sprites.is_none() { tracing::warn!("Start orb sprite asset not found; falling back to icon button"); }
        Self { sprites, ..Default::default() }
    }
    pub fn ensure_slices(&mut self, pm: &PanelMetrics, anchor: BleedAnchor) -> Option<Arc<OrbBleedSprites>> {
        let (bh, oh, sw) = (pm.bar_h.round() as u32, pm.orb_size.round() as u32, pm.orb_sprite_w().round() as u32);
        if oh <= bh || anchor == BleedAnchor::None { self.sliced = None; return None; }
        let k = SliceKey { bar_h: bh, orb_h: oh, slot_w: sw, anchor };
        if self.sliced.as_ref().is_none_or(|c| c.key != k) { self.sliced = self.sprites.as_ref().and_then(|s| s.slice_for_bleed(bh, oh, sw, anchor)); }
        self.sliced.as_ref().map(|c| Arc::clone(&c.bleed_sprites))
    }
    pub fn is_animating(&self, open: bool) -> bool { !open && orb_hover_is_animating(self.hover_progress, self.hovered) }
    fn apply_hover(&mut self, open: bool) {
        let comb = self.panel_hovered || self.bleed_hovered;
        if self.close_grace.is_some() && !open { if comb { self.pending_leave = false; self.hovered = true; } else { self.pending_leave = true; } return; }
        let nxt = comb && !open;
        if nxt != self.hovered { self.hovered = nxt; self.hover_last_tick = Some(Instant::now()); }
    }
    pub fn on_hover(&mut self, e: bool, open: bool) { self.panel_hovered = e; self.apply_hover(open); }
    pub fn on_bleed_hover(&mut self, e: bool, open: bool) { self.bleed_hovered = e; self.apply_hover(open); }
    pub fn on_window_hover(&mut self, is_main: bool, open: bool, e: bool) { if is_main { self.on_hover(e, open); } }
    pub fn on_tick(&mut self, open: bool) {
        if open { self.hover_progress = 0.0; self.hover_last_tick = None; return; }
        let now = Instant::now();
        let dt = self.hover_last_tick.map_or(16.0, |t| now.saturating_duration_since(t).as_secs_f32() * 1000.0).min(100.0);
        self.hover_last_tick = step_orb_hover_progress(&mut self.hover_progress, self.hovered, dt).then_some(now);
    }
    pub fn on_popup_close_reset(&mut self) { self.hovered = false; self.panel_hovered = false; self.bleed_hovered = false; self.hover_progress = 0.0; self.hover_last_tick = None; }
    pub fn on_popup_open(&mut self) { self.on_popup_close_reset(); self.close_grace = None; self.pending_leave = false; }
    pub fn on_click_close(&mut self) -> u64 {
        settle_orb_hover_after_click_close(&mut self.hovered, &mut self.hover_progress, &mut self.hover_last_tick);
        self.close_grace_seq += 1; self.close_grace = Some(self.close_grace_seq); self.pending_leave = false; self.close_grace_seq
    }
    pub fn on_close_grace_expired(&mut self, seq: u64) {
        if self.close_grace == Some(seq) {
            self.close_grace = None;
            if std::mem::take(&mut self.pending_leave) && self.hovered && !self.panel_hovered && !self.bleed_hovered { self.hovered = false; self.hover_last_tick = Some(Instant::now()); }
        }
    }
    pub fn view<'a, M: 'a>(&'a self, open: bool, pm: &PanelMetrics) -> Element<'a, M> {
        let (sw, sh) = (pm.orb_sprite_w(), if self.sliced.is_some() { pm.bar_h } else { pm.orb_size.min(pm.bar_h) });
        let img = |h: &image::Handle| image(h.clone()).width(Length::Fixed(sw)).height(Length::Fixed(sh)).content_fit(ContentFit::Fill);
        let triple = self.sliced.as_ref().map(|s| (&s.body_normal, &s.body_hover, &s.body_pressed)).or_else(|| self.sprites.as_ref().map(|o| (&o.normal, &o.hover, &o.pressed)));
        let w: Element<'a, M> = if let Some((n, h, p)) = triple {
            if open { img(p).into() } else if self.hover_progress >= 0.999 { img(h).into() } else if self.hover_progress <= 0.001 { img(n).into() }
            else { stack(vec![img(n).into(), img(h).opacity(self.hover_progress).into()]).width(Length::Fixed(sw)).height(Length::Fixed(sh)).into() }
        } else {
            container(widget::icon::from_name("start-here").size(if pm.small_icons { 20 } else { 32 }).icon())
                .width(Length::Fixed(pm.orb_size.min(pm.bar_h))).height(Length::Fixed(pm.orb_size.min(pm.bar_h))).align_x(Horizontal::Center).align_y(Vertical::Center).into()
        };
        container(w).width(Length::Fixed(pm.start_slot_w)).height(Length::Fixed(pm.bar_h)).padding(Padding::ZERO).align_x(Horizontal::Left).align_y(Vertical::Center).into()
    }
    pub fn view_bleed_overlay<'a, M: 'a>(&'a self, pm: &PanelMetrics) -> Option<Element<'a, M>> {
        let (sw, bh) = (pm.orb_sprite_w(), pm.orb_bleed_px());
        let s = (bh > 0.0).then(|| self.sliced.as_ref()).flatten()?;
        Some(container(image(s.bleed_pressed.clone()).width(Length::Fixed(sw)).height(Length::Fixed(bh)).content_fit(ContentFit::Fill)).width(Length::Fixed(sw)).height(Length::Fixed(bh)).padding(Padding::ZERO).into())
    }
}

pub fn match_distro_token(t: &str) -> Option<&'static str> {
    if t.starts_with("opensuse") { return Some("opensuse"); }
    if t.starts_with("manjaro") { return Some("manjaro"); }
    if let Some(&v) = KNOWN_ORB_VARIANTS.iter().find(|&&k| k != "cosmic" && k == t) { return Some(v); }
    match t {
        "archlinux" | "archarm" => Some("arch"), "pop" | "pop_os" | "pop!_os" => Some("popos"),
        "suse" | "sles" => Some("opensuse"), "raspbian" => Some("debian"), "mint" | "lmde" => Some("linuxmint"),
        "garudalinux" => Some("garuda"), "funtoo" => Some("gentoo"), "voidlinux" => Some("void"),
        "alpinelinux" => Some("alpine"), "kalilinux" => Some("kali"), "zorinos" => Some("zorin"),
        "elementaryos" => Some("elementary"), "rockylinux" => Some("rocky"), "alma" => Some("almalinux"),
        "mxlinux" => Some("mx"), "rhel" | "centos" => Some("fedora"), _ => None,
    }
}
pub fn parse_os_release_orb_variant(content: &str) -> &'static str {
    let (mut id, mut like) = (None, None);
    for l in content.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        if let Some((k, v)) = l.split_once('=') {
            let val = v.trim().trim_matches(|c| c == '"' || c == '\'').to_ascii_lowercase();
            match k.trim() { "ID" => id = Some(val), "ID_LIKE" => like = Some(val), _ => {} }
        }
    }
    id.as_deref().and_then(match_distro_token).or_else(|| like.as_deref()?.split_whitespace().find_map(match_distro_token)).unwrap_or("cosmic")
}
pub fn detect_distro_orb_variant() -> &'static str {
    if let Ok(ov) = std::env::var("AERO_START_ORB") && let Some(&v) = KNOWN_ORB_VARIANTS.iter().find(|&&k| k == ov.trim().to_ascii_lowercase()) { return v; }
    std::fs::read_to_string("/etc/os-release").map_or("cosmic", |c| parse_os_release_orb_variant(&c))
}
pub fn load_orb_sprites_from_path(path: &Path) -> Option<OrbSprites> {
    let img = ::image::open(path).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    if h < 3 || w == 0 { return None; }
    let (fh, raw) = (h / 3, img.into_raw());
    let fb = (w * fh * 4) as usize;
    let mk = |i: usize| OrbFrameRgba { width: w, height: fh, rgba: Arc::new(raw[i * fb..(i + 1) * fb].to_vec()) };
    let (normal_rgba, hover_rgba, pressed_rgba) = (mk(0), mk(1), mk(2));
    let (vy0, vy1) = normal_rgba.visible_y_bounds();
    let cy0 = vy0.saturating_sub(1);
    let (normal, hover, pressed) = (normal_rgba.slice_rows(cy0, vy1).to_handle(), hover_rgba.slice_rows(cy0, vy1).to_handle(), pressed_rgba.slice_rows(cy0, vy1).to_handle());
    Some(OrbSprites { normal, hover, pressed, normal_rgba, hover_rgba, pressed_rgba })
}
pub fn load_orb_sprites() -> Option<OrbSprites> {
    let v = detect_distro_orb_variant();
    let vp = format!("orbs/orb-{v}.png");
    for c in [vp.as_str(), "orbs/orb-cosmic.png"] {
        if let Some(p) = aero_common::find_asset(c) && let Some(s) = load_orb_sprites_from_path(&p) { tracing::info!(variant = v, asset = c, "loaded Start orb sprites"); return Some(s); }
    }
    None
}
pub fn settle_orb_hover_after_click_close(h: &mut bool, p: &mut f32, t: &mut Option<Instant>) { *h = true; *p = 1.0; *t = None; }
pub fn orb_hover_is_animating(p: f32, tgt: bool) -> bool { (p - if tgt { 1.0 } else { 0.0 }).abs() > 0.001 }
pub fn step_orb_hover_progress(p: &mut f32, tgt: bool, dt: f32) -> bool {
    let st = (dt.max(0.0) / ORB_HOVER_FADE_MS).clamp(0.0, 1.0);
    *p = if tgt { (*p + st).min(1.0) } else { (*p - st).max(0.0) };
    orb_hover_is_animating(*p, tgt)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn os_release_maps_all_26_variants_and_fallback() {
        for (c, w) in [("ID=nixos\nNAME=\"NixOS\"\n", "nixos"), ("ID=\"arch\"\n", "arch"), ("ID=fedora\n", "fedora"), ("ID=pop\nID_LIKE=\"ubuntu debian\"\n", "popos"), ("ID=\"opensuse-tumbleweed\"\n", "opensuse"), ("ID=\"opensuse-leap\"\n", "opensuse"), ("ID=ubuntu\nID_LIKE=debian\n", "ubuntu"), ("ID=debian\n", "debian"), ("ID=linuxmint\n", "linuxmint"), ("ID=cachyos\n", "cachyos"), ("ID=endeavouros\n", "endeavouros"), ("ID=manjaro\n", "manjaro"), ("ID=manjaro-arm\n", "manjaro"), ("ID=bazzite\n", "bazzite"), ("ID=nobara\n", "nobara"), ("ID=garuda\n", "garuda"), ("ID=gentoo\n", "gentoo"), ("ID=\"void\"\n", "void"), ("ID=voidlinux\n", "void"), ("ID=alpine\n", "alpine"), ("ID=kali\n", "kali"), ("ID=zorin\n", "zorin"), ("ID=elementary\n", "elementary"), ("ID=elementaryos\n", "elementary"), ("ID=solus\n", "solus"), ("ID=\"rocky\"\n", "rocky"), ("ID=\"almalinux\"\n", "almalinux"), ("ID=mx\n", "mx"), ("ID=mxlinux\n", "mx"), ("ID=slackware\n", "slackware"), ("ID=someubuntuspin\nID_LIKE=\"ubuntu debian\"\n", "ubuntu"), ("ID=archcraft\nID_LIKE=arch\n", "arch"), ("ID=\"ol\"\nID_LIKE=\"rhel fedora\"\n", "fedora"), ("ID=unknownos\n", "cosmic"), ("", "cosmic")] {
            assert_eq!(parse_os_release_orb_variant(c), w);
        }
    }
    #[test] fn known_orb_variants_cover_all_26_and_have_bundled_assets() {
        assert_eq!(KNOWN_ORB_VARIANTS.len(), 26);
        let (mut seen, dir) = (std::collections::HashSet::new(), Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/orbs"));
        for &v in KNOWN_ORB_VARIANTS { assert!(seen.insert(v) && (!dir.is_dir() || dir.join(format!("orb-{v}.png")).exists()) && (v == "cosmic" || parse_os_release_orb_variant(&format!("ID={v}\n")) == v)); }
    }
    #[test] fn start_orb_hover_transitions_normal_hover_pressed() {
        let mut o = OrbState::default();
        o.on_window_hover(true, false, true); assert!(o.hovered); o.on_window_hover(false, false, false); assert!(o.hovered);
        o.on_window_hover(true, true, true); assert!(!o.hovered); o.on_window_hover(true, false, false); assert!(!o.hovered);
    }
    #[test] fn start_orb_hover_crossfade_takes_300ms_and_settles() {
        let mut p = 0.0_f32;
        assert!(!orb_hover_is_animating(p, false) && orb_hover_is_animating(p, true) && step_orb_hover_progress(&mut p, true, 150.0) && (p - 0.5).abs() < 1e-4);
        assert!(!step_orb_hover_progress(&mut p, true, 150.0) && (p - 1.0).abs() < 1e-6 && step_orb_hover_progress(&mut p, false, 150.0) && (p - 0.5).abs() < 1e-4 && !step_orb_hover_progress(&mut p, false, 150.0) && p.abs() < 1e-6);
    }
    #[test] fn start_orb_click_close_drops_pressed_to_hovered_without_replay() {
        let (mut h, mut p, mut t) = (false, 0.0_f32, None);
        assert!(!step_orb_hover_progress(&mut p, true, 300.0)); p = 0.0;
        settle_orb_hover_after_click_close(&mut h, &mut p, &mut t);
        assert!(h && p == 1.0 && t.is_none() && !orb_hover_is_animating(p, h));
        h = false; assert!(step_orb_hover_progress(&mut p, h, 150.0) && (p - 0.5).abs() < 1e-4 && !step_orb_hover_progress(&mut p, h, 150.0) && p.abs() < 1e-6);
    }
    #[test] fn bleed_slicing_keeps_bottom_flush_and_top_only_overhang() {
        let (w, h, mut rgba) = (116u32, 80u32, vec![0u8; 116 * 80 * 4]);
        for y in 0..h { for x in 18..98 { rgba[((y * w + x) * 4) as usize..((y * w + x) * 4 + 4) as usize].copy_from_slice(&[y as u8, x as u8, 200, 255]); } }
        let f = OrbFrameRgba { width: w, height: h, rgba: Arc::new(rgba) };
        let sp = OrbSprites { normal: f.to_handle(), hover: f.to_handle(), pressed: f.to_handle(), normal_rgba: f.clone(), hover_rgba: f.clone(), pressed_rgba: f };
        let sl = sp.slice_for_bleed(30, 35, 55, BleedAnchor::Bottom).unwrap();
        assert_eq!((sl.bleed_sprites.normal.width, sl.bleed_sprites.normal.height, sl.bleed_sprites.input_x_span), (116, 11, (8, 39)));
        if let image::Handle::Rgba { height, pixels, .. } = &sl.body_normal { assert_eq!((*height, pixels[80], pixels[(68 * 116 + 20) * 4]), (69, 11, 79)); } else { panic!(); }
        let top = sp.slice_for_bleed(30, 35, 55, BleedAnchor::Top).unwrap();
        assert_eq!((top.bleed_sprites.normal.height, top.bleed_sprites.normal.rgba[80]), (11, 69));
        if let image::Handle::Rgba { height, pixels, .. } = &top.body_normal { assert_eq!((*height, pixels[80]), (69, 0)); } else { panic!(); }
        assert!(sp.slice_for_bleed(40, 36, 55, BleedAnchor::Bottom).is_none());
    }
    #[test] fn small_mode_top_blip_softens_outer_arc_without_touching_inner_dome() {
        let (w, h, mut rgba) = (116u32, 80u32, vec![0u8; 116 * 80 * 4]);
        for y in 2..77 {
            for x in 20..95 {
                let dist = (x as f32 - 57.0).hypot(y as f32 - 39.0);
                if dist <= 37.5 {
                    let px = if y == 2 { [150, 170, 180, 255] } else if dist > 34.5 { [40, 75, 100, 255] } else { [220, 235, 240, 255] };
                    rgba[((y * w + x) * 4) as usize..((y * w + x) * 4 + 4) as usize].copy_from_slice(&px);
                }
            }
        }
        let f = OrbFrameRgba { width: w, height: h, rgba: Arc::new(rgba) };
        let sp = OrbSprites { normal: f.to_handle(), hover: f.to_handle(), pressed: f.to_handle(), normal_rgba: f.clone(), hover_rgba: f.clone(), pressed_rgba: f };
        let sl = sp.slice_for_bleed(30, 35, 55, BleedAnchor::Bottom).unwrap();
        let b = &sl.bleed_sprites.normal;
        let apex = (57 * 4) as usize;
        assert!(b.rgba[apex] < 100 && b.rgba[apex + 3] < 220);
        let inner = ((6 * w + 57) * 4) as usize;
        assert_eq!(&b.rgba[inner..inner + 4], &[220, 235, 240, 255]);
    }
    #[test] fn seamless_hover_across_panel_and_bleed_boundary() {
        let mut o = OrbState::default();
        o.on_hover(true, false); assert!(o.hovered); o.on_bleed_hover(true, false); o.on_hover(false, false); assert!(o.hovered); o.on_bleed_hover(false, false); assert!(!o.hovered);
    }
}
