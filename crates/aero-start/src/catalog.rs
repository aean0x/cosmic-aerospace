// SPDX-License-Identifier: GPL-3.0-only

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use cosmic::desktop::{DesktopEntryData, IconSourceExt, fde};
use cosmic::widget::icon;

/// Desktop entries excluded from the application catalog (matches `pop-launcher`).
const EXCLUSIONS: &[&str] = &["GNOME Shell", "Initial Setup"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CategoryId {
    All,
    Accessories,
    Education,
    Games,
    Graphics,
    Internet,
    Office,
    SoundVideo,
    Development,
    Other,
    Preferences,
    Administration,
    RecentApps,
    RecentFiles,
}

impl CategoryId {
    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All Applications",
            Self::Accessories => "Accessories",
            Self::Education => "Education",
            Self::Games => "Games",
            Self::Graphics => "Graphics",
            Self::Internet => "Internet",
            Self::Office => "Office",
            Self::SoundVideo => "Sound & Video",
            Self::Development => "Programming",
            Self::Other => "Other",
            Self::Preferences => "Preferences",
            Self::Administration => "Administration",
            Self::RecentApps => "Recent Apps",
            Self::RecentFiles => "Recent Files",
        }
    }

    pub const fn icon_name(self) -> &'static str {
        match self {
            Self::All => "view-app-grid-symbolic",
            Self::Accessories => "applications-utilities-symbolic",
            Self::Education => "applications-science-symbolic",
            Self::Games => "applications-games-symbolic",
            Self::Graphics => "applications-graphics-symbolic",
            Self::Internet => "applications-internet-symbolic",
            Self::Office => "applications-office-symbolic",
            Self::SoundVideo => "applications-multimedia-symbolic",
            Self::Development => "applications-development-symbolic",
            Self::Other => "applications-other-symbolic",
            Self::Preferences => "preferences-system-symbolic",
            Self::Administration => "applications-system-symbolic",
            Self::RecentApps => "document-open-recent-symbolic",
            Self::RecentFiles => "folder-recent-symbolic",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CategoryEntry {
    pub id: CategoryId,
    pub separator_before: bool,
}

#[derive(Debug, Clone)]
pub struct AppItem {
    pub id: String,
    pub name: String,
    pub generic_name: String,
    pub comment: String,
    pub keywords: String,
    pub categories: Vec<CategoryId>,
    pub is_new: bool,
    pub icon_handle: icon::Handle,
    pub entry: DesktopEntryData,
}

impl AppItem {
    pub fn description(&self) -> &str {
        if !self.comment.is_empty() {
            &self.comment
        } else {
            &self.generic_name
        }
    }
}

/// Maps all XDG `Categories=` tokens for a `.desktop` file into Cinnamon-style top-level
/// categories (multi-category aware, deduplicated, falling back to `CategoryId::Other`).
pub fn classify_xdg_categories(cats: &[String]) -> Vec<CategoryId> {
    let mut out = Vec::new();
    for raw in cats {
        let mapped = match raw.as_str() {
            "Utility" => Some(CategoryId::Accessories),
            "Education" | "Science" => Some(CategoryId::Education),
            "Game" => Some(CategoryId::Games),
            "Graphics" => Some(CategoryId::Graphics),
            "Network" => Some(CategoryId::Internet),
            "Office" => Some(CategoryId::Office),
            "AudioVideo" | "Audio" | "Video" => Some(CategoryId::SoundVideo),
            "Development" => Some(CategoryId::Development),
            "Settings" => Some(CategoryId::Preferences),
            "System" => Some(CategoryId::Administration),
            _ => None,
        };
        if let Some(cat) = mapped
            && !out.contains(&cat)
        {
            out.push(cat);
        }
    }
    if out.is_empty() {
        out.push(CategoryId::Other);
    }
    out
}

/// Orders categories following Cinnamon `appUtils.js:28-47` (`dirSort`):
/// 1. `All Applications` pinned first.
/// 2. Standard XDG categories sorted alphabetically by label.
/// 3. Separator + Cinnamon `bottomOrder` (`Development`, `Other`, `Preferences`, `Administration`).
/// 4. Separator + special categories (`RecentApps`, and `RecentFiles` when enabled).
pub fn sort_categories(present: &[CategoryId], include_recent_files: bool) -> Vec<CategoryEntry> {
    const STANDARD_ORDER: [CategoryId; 7] = [
        CategoryId::Accessories,
        CategoryId::Education,
        CategoryId::Games,
        CategoryId::Graphics,
        CategoryId::Internet,
        CategoryId::Office,
        CategoryId::SoundVideo,
    ];
    const BOTTOM_ORDER: [CategoryId; 4] = [
        CategoryId::Development,
        CategoryId::Other,
        CategoryId::Preferences,
        CategoryId::Administration,
    ];

    let mut entries = vec![CategoryEntry {
        id: CategoryId::All,
        separator_before: false,
    }];

    for cat in STANDARD_ORDER {
        if present.contains(&cat) {
            entries.push(CategoryEntry {
                id: cat,
                separator_before: false,
            });
        }
    }

    let mut added_bottom_sep = false;
    for cat in BOTTOM_ORDER {
        if present.contains(&cat) {
            entries.push(CategoryEntry {
                id: cat,
                separator_before: !added_bottom_sep,
            });
            added_bottom_sep = true;
        }
    }

    entries.push(CategoryEntry {
        id: CategoryId::RecentApps,
        separator_before: true,
    });
    if include_recent_files {
        entries.push(CategoryEntry {
            id: CategoryId::RecentFiles,
            separator_before: false,
        });
    }

    entries
}

#[derive(Debug, Clone, Default)]
pub struct Catalog {
    pub apps: Vec<AppItem>,
}

impl Catalog {
    pub fn scan(locales: &[String], known_ids: &mut HashSet<String>, mark_new: bool) -> Self {
        let current_desktop = fde::current_desktop();
        let mut by_key: BTreeMap<String, AppItem> = BTreeMap::new();

        for path in fde::Iter::new(fde::default_paths()) {
            let Ok(de) = fde::DesktopEntry::from_path(path, Some(locales)) else {
                continue;
            };
            if de.hidden() {
                continue;
            }
            let Some(exec) = de.exec() else {
                continue;
            };
            match exec.split_ascii_whitespace().next() {
                Some("false") | None => continue,
                Some(_) => {}
            }
            if de
                .name(&[] as &[&str])
                .is_some_and(|n| EXCLUSIONS.contains(&n.as_ref()))
            {
                continue;
            }

            if let Some(not_show_in) = de.not_show_in()
                && let Some(curr) = &current_desktop
                && not_show_in.iter().any(|ns| {
                    let lower = ns.to_ascii_lowercase();
                    curr.iter().any(|d| d == &lower)
                })
            {
                continue;
            }

            if let Some(only_show_in) = de.only_show_in() {
                if let Some(curr) = &current_desktop
                    && !only_show_in.iter().any(|os| {
                        let lower = os.to_ascii_lowercase();
                        curr.iter().any(|d| d == &lower)
                    })
                {
                    continue;
                }
            } else if de.no_display() {
                continue;
            }

            let dedup_key = match de.flatpak() {
                Some(base) => format!("{base}.{}", de.appid),
                None => de.appid.clone(),
            };
            if by_key.contains_key(&dedup_key) {
                continue;
            }

            let Some(name_cow) = de.name(locales) else {
                continue;
            };
            let name = name_cow.into_owned();
            let id = de.appid.clone();
            let generic_name = de
                .generic_name(locales)
                .map(|c| c.into_owned())
                .unwrap_or_default();
            let comment = de
                .comment(locales)
                .map(|c| c.into_owned())
                .unwrap_or_default();
            let keywords = de
                .keywords(locales)
                .map(|kw| {
                    kw.into_iter()
                        .map(|s| s.into_owned())
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .unwrap_or_default();
            let raw_cats: Vec<String> = de
                .categories()
                .map(|cats| cats.into_iter().map(str::to_string).collect())
                .unwrap_or_default();
            let categories = classify_xdg_categories(&raw_cats);
            let entry = DesktopEntryData::from_desktop_entry(locales, de);
            let icon_handle = entry.icon.as_cosmic_icon();

            let is_new = if mark_new {
                !known_ids.contains(&id)
            } else {
                known_ids.insert(id.clone());
                false
            };

            by_key.insert(
                dedup_key,
                AppItem {
                    id,
                    name,
                    generic_name,
                    comment,
                    keywords,
                    categories,
                    is_new,
                    icon_handle,
                    entry,
                },
            );
        }

        let mut apps: Vec<AppItem> = by_key.into_values().collect();
        apps.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.id.cmp(&b.id))
        });

        Self { apps }
    }

    pub fn categories(&self, include_recent_files: bool) -> Vec<CategoryEntry> {
        let mut present = Vec::new();
        for app in &self.apps {
            for &cat in &app.categories {
                if !present.contains(&cat) {
                    present.push(cat);
                }
            }
        }
        sort_categories(&present, include_recent_files)
    }

    pub fn apps_for_category<'a>(
        &'a self,
        category: CategoryId,
        recent_ids: &[String],
    ) -> Vec<&'a AppItem> {
        match category {
            CategoryId::All => self.apps.iter().collect(),
            CategoryId::RecentApps => {
                let mut out = Vec::new();
                for recent in recent_ids {
                    if let Some(found) = self.find_by_id(recent)
                        && !out.iter().any(|existing: &&AppItem| existing.id == found.id)
                    {
                        out.push(found);
                    }
                }
                out
            }
            CategoryId::RecentFiles => Vec::new(),
            other => self
                .apps
                .iter()
                .filter(|app| app.categories.contains(&other))
                .collect(),
        }
    }

    pub fn find_by_id(&self, id: &str) -> Option<&AppItem> {
        self.apps
            .iter()
            .find(|a| a.id.eq_ignore_ascii_case(id) || a.name.eq_ignore_ascii_case(id))
    }

    pub fn find_by_path(&self, path: &Path) -> Option<&AppItem> {
        self.apps
            .iter()
            .find(|a| a.entry.path.as_deref() == Some(path))
    }

    pub fn find_by_name(&self, name: &str) -> Option<&AppItem> {
        self.apps.iter().find(|a| a.name.eq_ignore_ascii_case(name))
    }

    pub fn mark_launched(&mut self, id: &str, known_ids: &mut HashSet<String>) {
        known_ids.insert(id.to_string());
        for app in &mut self.apps {
            if app.id.eq_ignore_ascii_case(id) {
                app.is_new = false;
            }
        }
    }

    /// Graceful in-process fallback search used only when out-of-process `pop-launcher`
    /// is unavailable. Follows Cinnamon's match-bucket ordering (name -> keywords/generic
    /// -> description -> desktop id) with punctuation-stripped matching.
    pub fn search_local(&self, query: &str) -> Vec<&AppItem> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let q_stripped = strip_non_alnum(&q);

        let mut scored: Vec<(u32, usize, &AppItem)> = self
            .apps
            .iter()
            .filter_map(|app| {
                local_match_score(app, &q, &q_stripped)
                    .map(|(bucket, idx)| (bucket, idx, app))
            })
            .collect();

        scored.sort_by(|(ba, ia, a), (bb, ib, b)| {
            ba.cmp(bb)
                .then_with(|| ia.cmp(ib))
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        scored.into_iter().take(25).map(|(_, _, app)| app).collect()
    }
}

fn strip_non_alnum(input: &str) -> String {
    input.chars().filter(|c| c.is_alphanumeric()).collect()
}

fn local_match_score(app: &AppItem, q: &str, q_stripped: &str) -> Option<(u32, usize)> {
    let name_l = app.name.to_lowercase();
    if name_l == q {
        return Some((0, 0));
    }
    if let Some(pos) = name_l.find(q) {
        return Some((if pos == 0 { 10 } else { 50 }, pos));
    }
    if !q_stripped.is_empty() {
        let name_s = strip_non_alnum(&name_l);
        if let Some(pos) = name_s.find(q_stripped) {
            return Some((if pos == 0 { 20 } else { 80 }, pos));
        }
    }
    let gen_l = app.generic_name.to_lowercase();
    if let Some(pos) = gen_l.find(q) {
        return Some((1000, pos));
    }
    let kw_l = app.keywords.to_lowercase();
    if let Some(pos) = kw_l.find(q) {
        return Some((1000, pos));
    }
    let com_l = app.comment.to_lowercase();
    if let Some(pos) = com_l.find(q) {
        return Some((2000, pos));
    }
    let id_l = app.id.to_lowercase();
    if let Some(pos) = id_l.find(q) {
        return Some((3000, pos));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_app(id: &str, name: &str, comment: &str, keywords: &str, cats: Vec<CategoryId>) -> AppItem {
        AppItem {
            id: id.into(),
            name: name.into(),
            generic_name: String::new(),
            comment: comment.into(),
            keywords: keywords.into(),
            categories: cats,
            is_new: false,
            icon_handle: icon::from_name("application-default").handle(),
            entry: DesktopEntryData::default(),
        }
    }

    #[test]
    fn classify_xdg_categories_supports_multi_category_and_other_fallback() {
        let multi = classify_xdg_categories(&[
            "Graphics".into(),
            "Development".into(),
            "Graphics".into(),
            "GTK".into(),
        ]);
        assert_eq!(multi, vec![CategoryId::Graphics, CategoryId::Development]);

        let fallback = classify_xdg_categories(&["GTK".into(), "Qt".into()]);
        assert_eq!(fallback, vec![CategoryId::Other]);
    }

    #[test]
    fn sort_categories_matches_cinnamon_dir_sort_bottom_order() {
        let present = vec![
            CategoryId::Administration,
            CategoryId::Internet,
            CategoryId::Development,
            CategoryId::Accessories,
            CategoryId::Preferences,
            CategoryId::Other,
            CategoryId::Graphics,
        ];
        let sorted = sort_categories(&present, true);
        let ids: Vec<CategoryId> = sorted.iter().map(|e| e.id).collect();
        assert_eq!(
            ids,
            vec![
                CategoryId::All,
                CategoryId::Accessories,
                CategoryId::Graphics,
                CategoryId::Internet,
                CategoryId::Development,
                CategoryId::Other,
                CategoryId::Preferences,
                CategoryId::Administration,
                CategoryId::RecentApps,
                CategoryId::RecentFiles,
            ]
        );
        // Separator immediately precedes Development (first bottomOrder entry) and RecentApps.
        assert!(sorted.iter().find(|e| e.id == CategoryId::Development).unwrap().separator_before);
        assert!(!sorted.iter().find(|e| e.id == CategoryId::Other).unwrap().separator_before);
        assert!(sorted.iter().find(|e| e.id == CategoryId::RecentApps).unwrap().separator_before);
        assert!(!sorted.iter().find(|e| e.id == CategoryId::RecentFiles).unwrap().separator_before);
    }

    #[test]
    fn local_search_fallback_ranks_and_strips_punctuation() {
        let catalog = Catalog {
            apps: vec![
                dummy_app("org.foo.wrap", "My Firefox Wrapper", "", "web", vec![CategoryId::Internet]),
                dummy_app("firefox", "Firefox", "Web Browser", "internet", vec![CategoryId::Internet]),
                dummy_app("libreoffice-writer", "LibreOffice Writer", "Word Processor", "", vec![CategoryId::Office]),
            ],
        };
        let ranked = catalog.search_local("firefox");
        assert_eq!(ranked[0].id, "firefox");
        assert_eq!(ranked[1].id, "org.foo.wrap");

        let stripped = catalog.search_local("libre office");
        assert_eq!(stripped.len(), 1);
        assert_eq!(stripped[0].id, "libreoffice-writer");
    }

    #[test]
    fn new_app_highlight_clears_on_launch() {
        let mut known = HashSet::from(["firefox".to_string()]);
        let mut catalog = Catalog {
            apps: vec![AppItem {
                is_new: true,
                ..dummy_app("org.new.app", "New App", "", "", vec![CategoryId::Accessories])
            }],
        };
        assert!(catalog.apps[0].is_new);
        catalog.mark_launched("org.new.app", &mut known);
        assert!(!catalog.apps[0].is_new);
        assert!(known.contains("org.new.app"));
    }
}
