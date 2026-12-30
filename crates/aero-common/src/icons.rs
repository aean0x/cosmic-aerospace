//! Shared Aero icon-theme resolution for the applets.
//!
//! COSMIC requests many folder, place, category, and mimetype icons by their
//! `-symbolic` name. The Windows 7 Aero theme ships those icons only under the
//! plain name, so the lookup falls through to the inherited COSMIC symbolic
//! icons. This resolver maps such names back to the Aero icon when the Aero
//! theme provides it in a content context (apps, places, categories,
//! mimetypes, devices, navigation actions), and applies the Win7 app-id
//! overrides so every applet picks the same icon.

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use cosmic::desktop::{DesktopEntryData, fde};
use cosmic::widget::icon::{self, IconFallback};

pub const AERO_ICON_THEME: &str = "Windows 7 Aero";

/// Contexts whose icons carry Aero styling. `preferences` and `status` are
/// deliberately excluded so function and menu buttons keep their symbolic art.
const CONTENT_CONTEXTS: &[&str] = &["apps", "places", "categories", "mimetypes", "devices", "actions", "emblems"];
const SIZES: &[&str] = &["16", "22", "24", "32", "48"];

fn theme_dirs() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(home) = std::env::var_os("HOME") {
        roots.push(PathBuf::from(home).join(".icons"));
    }
    if let Some(data) = std::env::var_os("XDG_DATA_HOME") {
        roots.push(PathBuf::from(data).join("icons"));
    } else if let Some(home) = std::env::var_os("HOME") {
        roots.push(PathBuf::from(home).join(".local/share/icons"));
    }
    let dirs = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    roots.extend(dirs.split(':').filter(|d| !d.is_empty()).map(|d| PathBuf::from(d).join("icons")));
    roots.into_iter().map(|r| r.join(AERO_ICON_THEME)).filter(|p| p.join("index.theme").is_file()).collect()
}

fn scan_content_names(themes: &[PathBuf]) -> HashSet<String> {
    let mut names = HashSet::new();
    for theme in themes {
        for ctx in CONTENT_CONTEXTS {
            let mut dirs = vec![theme.join("scalable").join(ctx)];
            dirs.extend(SIZES.iter().map(|s| theme.join(ctx).join(s)));
            for dir in dirs {
                let Ok(rd) = std::fs::read_dir(&dir) else { continue };
                for e in rd.flatten() {
                    let fname = e.file_name();
                    let Some(fname) = fname.to_str() else { continue };
                    if let Some(stem) = fname.strip_suffix(".svg").or_else(|| fname.strip_suffix(".png")) {
                        names.insert(stem.to_string());
                    }
                }
            }
        }
    }
    names
}

static CONTENT_NAMES: LazyLock<HashSet<String>> = LazyLock::new(|| scan_content_names(&theme_dirs()));

/// Map an icon name to the equivalent Aero icon name when one exists.
pub fn aero_icon_name(name: &str) -> String {
    aero_icon_name_in(name, &CONTENT_NAMES)
}

fn aero_icon_name_in(name: &str, content: &HashSet<String>) -> String {
    let t = name.trim();
    if let Some(base) = t.strip_suffix("-symbolic")
        && !base.is_empty()
        && !content.contains(t)
        && content.contains(base)
    {
        return base.to_string();
    }
    t.to_string()
}

const ICON_HANDLE_CACHE_CAP: usize = 256;
const DESKTOP_INDEX_RESCAN_INTERVAL: Duration = Duration::from_secs(30);

struct CachedIconEntry {
    name: String,
    size: u16,
    fallbacks: Box<[String]>,
    handle: icon::Handle,
}

#[derive(Default)]
struct IconHandleCache {
    buckets: HashMap<u64, Vec<CachedIconEntry>>,
    order: VecDeque<u64>,
    count: usize,
}

fn hash_icon_key(name: &str, size: u16, fallbacks: &[&str]) -> u64 {
    let mut h = DefaultHasher::new();
    name.hash(&mut h);
    size.hash(&mut h);
    fallbacks.len().hash(&mut h);
    for f in fallbacks {
        f.hash(&mut h);
    }
    h.finish()
}

impl IconHandleCache {
    fn get(&self, hash: u64, name: &str, size: u16, fallbacks: &[&str]) -> Option<icon::Handle> {
        self.buckets.get(&hash)?.iter().find(|e| {
            e.size == size
                && e.name == name
                && e.fallbacks.len() == fallbacks.len()
                && e.fallbacks.iter().zip(fallbacks).all(|(a, b)| a == b)
        }).map(|e| e.handle.clone())
    }

    fn insert(&mut self, hash: u64, name: &str, size: u16, fallbacks: &[&str], handle: icon::Handle) {
        if self.get(hash, name, size, fallbacks).is_some() {
            return;
        }
        while self.count >= ICON_HANDLE_CACHE_CAP {
            let Some(old_hash) = self.order.pop_front() else { break };
            let empty = if let Some(bucket) = self.buckets.get_mut(&old_hash) {
                if !bucket.is_empty() {
                    bucket.remove(0);
                    self.count -= 1;
                }
                bucket.is_empty()
            } else {
                false
            };
            if empty {
                self.buckets.remove(&old_hash);
            }
        }
        self.buckets.entry(hash).or_default().push(CachedIconEntry {
            name: name.to_string(),
            size,
            fallbacks: fallbacks.iter().map(|s| (*s).to_string()).collect(),
            handle,
        });
        self.order.push_back(hash);
        self.count += 1;
    }
}

static ICON_HANDLE_CACHE: LazyLock<Mutex<IconHandleCache>> = LazyLock::new(|| Mutex::new(IconHandleCache::default()));

fn build_icon_handle(t: &str, size: u16, fallbacks: &[&str]) -> icon::Handle {
    if t.contains('/') {
        let p = Path::new(t);
        if p.is_file() {
            return icon::from_path(p.to_path_buf());
        }
    }
    let primary = if t.is_empty() { fallbacks.first().copied().unwrap_or("application-x-executable") } else { t };
    let mut names: Vec<String> = vec![aero_icon_name(primary)];
    for f in fallbacks {
        let r = aero_icon_name(f);
        if !names.contains(&r) {
            names.push(r);
        }
    }
    let primary = names.remove(0);
    let mut n = icon::from_name(primary).size(size);
    if !names.is_empty() {
        n = n.fallback(Some(IconFallback::Names(names.into_iter().map(Into::into).collect())));
    }
    n.handle()
}

/// Resolve an icon name (or absolute path) through the Aero icon theme.
pub fn icon_handle(name: &str, size: u16, fallbacks: &[&str]) -> icon::Handle {
    let t = name.trim();
    let hash = hash_icon_key(t, size, fallbacks);
    if let Some(hit) = ICON_HANDLE_CACHE.lock().unwrap_or_else(|e| e.into_inner()).get(hash, t, size, fallbacks) {
        return hit;
    }
    let handle = build_icon_handle(t, size, fallbacks);
    ICON_HANDLE_CACHE.lock().unwrap_or_else(|e| e.into_inner()).insert(hash, t, size, fallbacks, handle.clone());
    handle
}

/// Resolve an application icon from its app id, applying Win7 overrides first.
pub fn app_icon_name(app_id: &str, desktop_icon: Option<&str>) -> String {
    if let Some(o) = crate::color::win7_icon_override(app_id) {
        return o.to_string();
    }
    let base = desktop_icon.map(str::trim).filter(|s| !s.is_empty()).unwrap_or(app_id);
    aero_icon_name(base)
}

struct DesktopPathIndex {
    by_key: HashMap<String, PathBuf>,
    scanned_at: Instant,
}

fn scan_desktop_paths(locales: &[String]) -> DesktopPathIndex {
    let mut by_key = HashMap::new();
    for p in fde::Iter::new(fde::default_paths()) {
        let Ok(de) = fde::DesktopEntry::from_path(p.clone(), Some(locales)) else { continue };
        let id_lower = de.appid.to_lowercase();
        if !id_lower.is_empty() {
            by_key.entry(id_lower).or_insert_with(|| p.clone());
        }
        if let Some(wm) = de.startup_wm_class() {
            let wm_lower = wm.to_lowercase();
            if !wm_lower.is_empty() {
                by_key.entry(wm_lower).or_insert(p);
            }
        }
    }
    DesktopPathIndex { by_key, scanned_at: Instant::now() }
}

static DESKTOP_PATHS: LazyLock<Mutex<Option<DesktopPathIndex>>> = LazyLock::new(|| Mutex::new(None));

fn lookup_desktop_path(locales: &[String], lower: &str) -> Option<PathBuf> {
    let mut guard = DESKTOP_PATHS.lock().unwrap_or_else(|e| e.into_inner());
    let idx = guard.get_or_insert_with(|| scan_desktop_paths(locales));
    if idx.scanned_at.elapsed() >= DESKTOP_INDEX_RESCAN_INTERVAL {
        *idx = scan_desktop_paths(locales);
    }
    idx.by_key.get(lower).cloned()
}

/// Find the desktop entry whose app id or StartupWMClass matches `app_id`.
pub fn find_desktop_entry(locales: &[String], app_id: &str) -> Option<DesktopEntryData> {
    let lower = app_id.to_lowercase();
    if lower.is_empty() {
        return None;
    }
    if let Some(path) = lookup_desktop_path(locales, &lower) {
        if let Ok(de) = fde::DesktopEntry::from_path(path, Some(locales)) {
            return Some(DesktopEntryData::from_desktop_entry(locales, de));
        }
        let mut guard = DESKTOP_PATHS.lock().unwrap_or_else(|e| e.into_inner());
        let idx = scan_desktop_paths(locales);
        let path = idx.by_key.get(&lower).cloned();
        *guard = Some(idx);
        drop(guard);
        if let Some(p) = path
            && let Ok(de) = fde::DesktopEntry::from_path(p, Some(locales))
        {
            return Some(DesktopEntryData::from_desktop_entry(locales, de));
        }
    }
    None
}

/// Resolve a desktop entry's `Icon=` source to the icon name or absolute path
/// that `icon_handle` accepts. Names keep the Win7 app-id overrides.
pub fn icon_source_name(source: &fde::IconSource, app_id: &str) -> String {
    match source {
        fde::IconSource::Path(path) => path.to_string_lossy().into_owned(),
        fde::IconSource::Name(name) => app_icon_name(app_id, Some(name)),
    }
}

/// Resolve an app id to its desktop entry icon name or absolute path.
pub fn desktop_icon_name_for_app(locales: &[String], app_id: &str) -> String {
    match find_desktop_entry(locales, app_id) {
        Some(entry) => icon_source_name(&entry.icon, app_id),
        None => app_icon_name(app_id, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(names: &[&str]) -> HashSet<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn symbolic_place_and_category_names_map_to_aero_content_icons() {
        let c = set(&["folder", "user-home", "applications-games", "text-x-generic", "go-previous"]);
        assert_eq!(aero_icon_name_in("folder-symbolic", &c), "folder");
        assert_eq!(aero_icon_name_in("user-home-symbolic", &c), "user-home");
        assert_eq!(aero_icon_name_in("applications-games-symbolic", &c), "applications-games");
        assert_eq!(aero_icon_name_in("text-x-generic-symbolic", &c), "text-x-generic");
        assert_eq!(aero_icon_name_in("go-previous-symbolic", &c), "go-previous");
    }

    #[test]
    fn function_buttons_and_unknown_names_keep_their_symbolic_art() {
        let c = set(&["folder"]);
        assert_eq!(aero_icon_name_in("edit-clear-all-symbolic", &c), "edit-clear-all-symbolic");
        assert_eq!(aero_icon_name_in("system-shutdown-symbolic", &c), "system-shutdown-symbolic");
        assert_eq!(aero_icon_name_in("firefox", &c), "firefox");
        assert_eq!(aero_icon_name_in("-symbolic", &c), "-symbolic");
    }

    #[test]
    fn an_aero_symbolic_icon_is_kept_when_the_theme_ships_it() {
        let c = set(&["folder", "folder-symbolic"]);
        assert_eq!(aero_icon_name_in("folder-symbolic", &c), "folder-symbolic");
    }

    #[test]
    fn app_ids_use_win7_overrides_then_desktop_icon() {
        assert_eq!(app_icon_name("foot", Some("foot")), "utilities-terminal");
        assert_eq!(app_icon_name("com.system76.CosmicFiles", None), "system-file-manager");
        assert_eq!(app_icon_name("firefox", Some("firefox")), "firefox");
        assert_eq!(app_icon_name("org.example.App", Some("")), "org.example.App");
    }

    #[test]
    fn icon_source_keeps_absolute_paths_and_overrides_names() {
        let path = PathBuf::from("/opt/bottles/custom-icon.png");
        assert_eq!(icon_source_name(&fde::IconSource::Path(path.clone()), "foot"), path.to_string_lossy());
        assert_eq!(icon_source_name(&fde::IconSource::Name("foot".into()), "foot"), "utilities-terminal");
        assert_eq!(icon_source_name(&fde::IconSource::Name(String::new()), "firefox"), "firefox");
    }

    #[test]
    fn icon_handle_cache_distinguishes_keys_and_evicts_fifo_at_cap() {
        let mut cache = IconHandleCache::default();
        let h16 = build_icon_handle("firefox", 16, &["application-x-executable"]);
        let h24 = build_icon_handle("firefox", 24, &["application-x-executable"]);
        let k16 = hash_icon_key("firefox", 16, &["application-x-executable"]);
        let k24 = hash_icon_key("firefox", 24, &["application-x-executable"]);
        cache.insert(k16, "firefox", 16, &["application-x-executable"], h16);
        cache.insert(k24, "firefox", 24, &["application-x-executable"], h24);
        assert!(cache.get(k16, "firefox", 16, &["application-x-executable"]).is_some());
        assert!(cache.get(k24, "firefox", 24, &["application-x-executable"]).is_some());
        assert!(cache.get(hash_icon_key("firefox", 16, &[]), "firefox", 16, &[]).is_none());
        for i in 0..ICON_HANDLE_CACHE_CAP + 4 {
            let name = format!("app-{i}");
            let h = hash_icon_key(&name, 16, &[]);
            cache.insert(h, &name, 16, &[], build_icon_handle(&name, 16, &[]));
        }
        assert_eq!(cache.count, ICON_HANDLE_CACHE_CAP);
        assert!(cache.get(k16, "firefox", 16, &["application-x-executable"]).is_none());
    }
}
