// SPDX-License-Identifier: GPL-3.0-only
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use cosmic::iced::widget::image;

pub const AVATAR_OVERHANG_PX: u32 = 22;
pub const AVATAR_OVERHANG_SIZE_PX: u32 = 64;
pub type StampedAvatar = (PathBuf, Option<SystemTime>, image::Handle);

pub struct AvatarState { pub frame: Option<image::Handle>, pub avatar: Option<image::Handle>, pub stamp: Option<(PathBuf, Option<SystemTime>)> }
impl AvatarState {
    pub fn load() -> Self { let mut s = Self { frame: load_user_frame(), avatar: None, stamp: None }; s.refresh_sync(); s }
    pub fn refresh_sync(&mut self) { self.apply_loaded(load_user_avatar_stamped(None, self.stamp.as_ref())); }
    pub fn apply_loaded(&mut self, l: Option<StampedAvatar>) { if let Some((p, m, h)) = l { self.avatar = Some(h); self.stamp = Some((p, m)); } }
}

fn decode_rgba(p: &Path) -> Option<::image::RgbaImage> { Some(::image::ImageReader::open(p).ok()?.with_guessed_format().ok()?.decode().ok()?.to_rgba8()) }
pub fn load_image_handle(p: &Path) -> Option<image::Handle> { let im = decode_rgba(p)?; let (w, h) = im.dimensions(); (w > 0 && h > 0).then(|| image::Handle::from_rgba(w, h, im.into_raw())) }

pub fn load_rounded_avatar_handle(p: &Path) -> Option<image::Handle> {
    let im = decode_rgba(p)?;
    let ((w, h), side) = (im.dimensions(), im.width().min(im.height()));
    if side == 0 { return None; }
    let ((x0, y0), half, r) = (((w - side) / 2, (h - side) / 2), side as f32 * 0.5, (side as f32 * 0.085).max(1.0));
    let (inner, mut raw) = (half - r, vec![0u8; (side * side * 4) as usize]);
    for y in 0..side {
        let dy = ((y as f32 + 0.5) - half).abs() - inner;
        for x in 0..side {
            let (dx, px) = (((x as f32 + 0.5) - half).abs() - inner, im.get_pixel(x0 + x, y0 + y).0);
            let cov = (0.5 - (dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r)).clamp(0.0, 1.0);
            let i = ((y * side + x) * 4) as usize;
            raw[i..i + 3].copy_from_slice(&px[..3]); raw[i + 3] = (px[3] as f32 * cov).round() as u8;
        }
    }
    Some(image::Handle::from_rgba(side, side, raw))
}
pub fn load_user_frame() -> Option<image::Handle> { load_image_handle(&aero_common::find_asset("start-user-frame.png")?) }
pub fn parse_accounts_service_icon(u: &str) -> Option<PathBuf> {
    std::fs::read_to_string(format!("/var/lib/AccountsService/users/{u}")).ok()?
        .lines().find_map(|l| l.trim().strip_prefix("Icon=").map(str::trim).filter(|s| !s.is_empty()).map(PathBuf::from).filter(|p| p.is_file()))
}
pub async fn query_dbus_accounts_icon(u: String) -> Option<PathBuf> {
    let c = zbus::Connection::system().await.ok()?;
    let a = zbus::Proxy::new(&c, "org.freedesktop.Accounts", "/org/freedesktop/Accounts", "org.freedesktop.Accounts").await.ok()?;
    let obj: zbus::OwnedObjectPath = a.call("FindUserByName", &(u.as_str(),)).await.ok()?;
    let up = zbus::Proxy::new(&c, "org.freedesktop.Accounts", obj.as_str(), "org.freedesktop.Accounts.User").await.ok()?;
    let p = PathBuf::from(up.get_property::<String>("IconFile").await.ok()?.trim());
    p.is_file().then_some(p)
}
pub fn load_user_avatar_stamped(dbus: Option<PathBuf>, cached: Option<&(PathBuf, Option<SystemTime>)>) -> Option<StampedAvatar> {
    let mut cands: Vec<PathBuf> = dbus.into_iter().collect();
    if let Ok(u) = std::env::var("USER") { if let Some(p) = parse_accounts_service_icon(&u) { cands.push(p); } cands.push(PathBuf::from(format!("/var/lib/AccountsService/icons/{u}"))); }
    if let Ok(h) = std::env::var("HOME") { cands.push(PathBuf::from(format!("{h}/.face"))); cands.push(PathBuf::from(format!("{h}/.face.icon"))); }
    for p in cands {
        let Ok(m) = std::fs::metadata(&p) else { continue };
        if !m.is_file() { continue; }
        let mt = m.modified().ok();
        if cached.is_some_and(|(pp, pm)| pp == &p && *pm == mt) { return None; }
        if let Some(h) = load_rounded_avatar_handle(&p) { return Some((p, mt, h)); }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn load_image_handle_decodes_extensionless_png_by_magic_bytes() {
        let p = std::env::temp_dir().join(format!("aero-avatar-noext-{}", std::process::id()));
        ::image::RgbaImage::from_pixel(4, 4, ::image::Rgba([0x33, 0x99, 0xFF, 0xFF])).write_to(&mut std::fs::File::create(&p).unwrap(), ::image::ImageFormat::Png).unwrap();
        let ok = load_image_handle(&p).is_some();
        let _ = std::fs::remove_file(&p);
        assert!(ok);
    }
}
