// SPDX-License-Identifier: GPL-3.0-only

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use cosmic::iced::widget::image;

/// ~35% vertical overhang of the 64x64 Windows 7 Aero glass-bezel user avatar
/// when `StartConfig::avatar_overhang` is enabled (22px / 64px = 34.4%).
/// The compositor blurs only the inset `main_glass` rect (`y = AVATAR_OVERHANG_PX..total_h`),
/// leaving the protruding avatar frame crystal clear above the top glass border.
pub const AVATAR_OVERHANG_PX: u32 = 22;
pub const AVATAR_OVERHANG_SIZE_PX: u32 = 64;

pub type StampedAvatar = (PathBuf, Option<SystemTime>, image::Handle);

pub struct AvatarState {
    pub frame: Option<image::Handle>,
    pub avatar: Option<image::Handle>,
    pub stamp: Option<(PathBuf, Option<SystemTime>)>,
}

impl AvatarState {
    pub fn load() -> Self {
        let frame = load_user_frame();
        let initial = load_user_avatar_stamped(None, None);
        let (avatar, stamp) = match initial {
            Some((p, mtime, handle)) => (Some(handle), Some((p, mtime))),
            None => (None, None),
        };
        Self {
            frame,
            avatar,
            stamp,
        }
    }

    pub fn refresh_sync(&mut self) {
        if let Some((path, mtime, handle)) =
            load_user_avatar_stamped(None, self.stamp.as_ref())
        {
            self.avatar = Some(handle);
            self.stamp = Some((path, mtime));
        }
    }

    pub fn apply_loaded(&mut self, loaded: Option<StampedAvatar>) {
        if let Some((path, mtime, handle)) = loaded {
            self.avatar = Some(handle);
            self.stamp = Some((path, mtime));
        }
    }
}

/// Decodes an image file via magic-byte format detection so extensionless user profile
/// photos (`/var/lib/AccountsService/icons/$USER`, `~/.face`) load cleanly regardless
/// of whether they are PNG or JPEG.
pub fn load_image_handle(path: &Path) -> Option<image::Handle> {
    let img = ::image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?
        .to_rgba8();
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    Some(image::Handle::from_rgba(w, h, img.into_raw()))
}

/// Loads and center-crops a user avatar to a square with subtle SDF rounded-corner alpha
/// masking so bright avatar corners never bleed behind the translucent Proposal D v2 bezel.
pub fn load_rounded_avatar_handle(path: &Path) -> Option<image::Handle> {
    let img = ::image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?
        .to_rgba8();
    let (w, h) = img.dimensions();
    let side = w.min(h);
    if side == 0 {
        return None;
    }
    let x0 = (w - side) / 2;
    let y0 = (h - side) / 2;
    let half = side as f32 * 0.5;
    let r = (side as f32 * 0.085).max(1.0);
    let inner = half - r;
    let mut raw = vec![0u8; (side * side * 4) as usize];
    for y in 0..side {
        let dy = ((y as f32 + 0.5) - half).abs() - inner;
        for x in 0..side {
            let dx = ((x as f32 + 0.5) - half).abs() - inner;
            let px = img.get_pixel(x0 + x, y0 + y).0;
            let d = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r;
            let cov = (0.5 - d).clamp(0.0, 1.0);
            let idx = ((y * side + x) * 4) as usize;
            raw[idx] = px[0];
            raw[idx + 1] = px[1];
            raw[idx + 2] = px[2];
            raw[idx + 3] = ((px[3] as f32) * cov).round() as u8;
        }
    }
    Some(image::Handle::from_rgba(side, side, raw))
}

pub fn load_user_frame() -> Option<image::Handle> {
    let path = aero_common::find_asset("start-user-frame.png")?;
    load_image_handle(&path)
}

/// Parses `Icon=<path>` from `/var/lib/AccountsService/users/$USER` (INI keyfile written
/// by AccountsService / COSMIC Settings Users panel).
pub fn parse_accounts_service_icon(user: &str) -> Option<PathBuf> {
    let raw = std::fs::read_to_string(format!("/var/lib/AccountsService/users/{user}")).ok()?;
    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Icon=") {
            let p = rest.trim();
            if !p.is_empty() {
                let path = PathBuf::from(p);
                if path.is_file() {
                    return Some(path);
                }
            }
        }
    }
    None
}

/// Queries `org.freedesktop.Accounts` on the system bus for the current user's `IconFile`.
pub async fn query_dbus_accounts_icon(user: String) -> Option<PathBuf> {
    let conn = zbus::Connection::system().await.ok()?;
    let accounts = zbus::Proxy::new(
        &conn,
        "org.freedesktop.Accounts",
        "/org/freedesktop/Accounts",
        "org.freedesktop.Accounts",
    )
    .await
    .ok()?;
    let user_obj: zbus::OwnedObjectPath = accounts
        .call("FindUserByName", &(user.as_str(),))
        .await
        .ok()?;
    let user_proxy = zbus::Proxy::new(
        &conn,
        "org.freedesktop.Accounts",
        user_obj.as_str(),
        "org.freedesktop.Accounts.User",
    )
    .await
    .ok()?;
    let icon_file: String = user_proxy.get_property("IconFile").await.ok()?;
    let p = PathBuf::from(icon_file.trim());
    p.is_file().then_some(p)
}

fn avatar_candidates(dbus_icon: Option<PathBuf>) -> Vec<PathBuf> {
    let home = std::env::var("HOME").ok();
    let user = std::env::var("USER").ok();
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(p) = dbus_icon {
        candidates.push(p);
    }
    if let Some(u) = &user {
        if let Some(p) = parse_accounts_service_icon(u) {
            candidates.push(p);
        }
        candidates.push(PathBuf::from(format!("/var/lib/AccountsService/icons/{u}")));
    }
    if let Some(h) = &home {
        candidates.push(PathBuf::from(format!("{h}/.face")));
        candidates.push(PathBuf::from(format!("{h}/.face.icon")));
    }
    candidates
}

pub fn load_user_avatar_stamped(
    dbus_icon: Option<PathBuf>,
    cached: Option<&(PathBuf, Option<SystemTime>)>,
) -> Option<StampedAvatar> {
    for path in avatar_candidates(dbus_icon) {
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let mtime = meta.modified().ok();
        // Skip re-decoding if this exact path + mtime is already cached.
        if let Some((prev_path, prev_mtime)) = cached
            && prev_path == &path
            && *prev_mtime == mtime
        {
            return None;
        }
        if let Some(handle) = load_rounded_avatar_handle(&path) {
            return Some((path, mtime, handle));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_image_handle_decodes_extensionless_png_by_magic_bytes() {
        let path = std::env::temp_dir().join(format!("aero-avatar-noext-{}", std::process::id()));
        let img = ::image::RgbaImage::from_pixel(4, 4, ::image::Rgba([0x33, 0x99, 0xFF, 0xFF]));
        let mut file = std::fs::File::create(&path).unwrap();
        img.write_to(&mut file, ::image::ImageFormat::Png).unwrap();
        drop(file);

        let handle = load_image_handle(&path);
        let _ = std::fs::remove_file(&path);
        assert!(
            handle.is_some(),
            "extensionless PNG avatar must decode via magic-byte detection"
        );
    }
}
