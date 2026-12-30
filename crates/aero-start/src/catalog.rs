// SPDX-License-Identifier: GPL-3.0-only
use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use cosmic::desktop::{DesktopEntryData, IconSourceExt, fde};
use cosmic::widget::icon;

const EXCLUSIONS: &[&str] = &["GNOME Shell", "Initial Setup"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CategoryId { All, Accessories, Education, Games, Graphics, Internet, Office, SoundVideo, Development, Other, Preferences, Administration, RecentApps, RecentFiles }
impl CategoryId {
    pub const fn meta(self) -> (&'static str, &'static str) {
        match self {
            Self::All => ("All Applications", "view-app-grid-symbolic"), Self::Accessories => ("Accessories", "applications-utilities-symbolic"),
            Self::Education => ("Education", "applications-science-symbolic"), Self::Games => ("Games", "applications-games-symbolic"),
            Self::Graphics => ("Graphics", "applications-graphics-symbolic"), Self::Internet => ("Internet", "applications-internet-symbolic"),
            Self::Office => ("Office", "applications-office-symbolic"), Self::SoundVideo => ("Sound & Video", "applications-multimedia-symbolic"),
            Self::Development => ("Programming", "applications-development-symbolic"), Self::Other => ("Other", "applications-other-symbolic"),
            Self::Preferences => ("Preferences", "preferences-system-symbolic"), Self::Administration => ("Administration", "applications-system-symbolic"),
            Self::RecentApps => ("Recent Apps", "document-open-recent-symbolic"), Self::RecentFiles => ("Recent Files", "folder-recent-symbolic"),
        }
    }
    pub const fn label(self) -> &'static str { self.meta().0 }
    pub const fn icon_name(self) -> &'static str { self.meta().1 }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub struct CategoryEntry { pub id: CategoryId, pub separator_before: bool }
#[derive(Debug, Clone)]
pub struct AppItem {
    pub id: String, pub name: String, pub generic_name: String, pub comment: String, pub keywords: String,
    pub categories: Vec<CategoryId>, pub is_new: bool, pub icon_handle: icon::Handle, pub entry: DesktopEntryData,
    name_lower: String, name_alnum: String, generic_lower: String, comment_lower: String, keywords_lower: String, id_lower: String,
}
impl AppItem {
    #[allow(clippy::too_many_arguments)]
    fn new(
        id: String, name: String, generic_name: String, comment: String, keywords: String,
        categories: Vec<CategoryId>, is_new: bool, icon_handle: icon::Handle, entry: DesktopEntryData,
    ) -> Self {
        let name_lower = name.to_lowercase();
        let name_alnum = name_lower.chars().filter(|c| c.is_alphanumeric()).collect();
        let generic_lower = generic_name.to_lowercase();
        let comment_lower = comment.to_lowercase();
        let keywords_lower = keywords.to_lowercase();
        let id_lower = id.to_lowercase();
        Self { id, name, generic_name, comment, keywords, categories, is_new, icon_handle, entry, name_lower, name_alnum, generic_lower, comment_lower, keywords_lower, id_lower }
    }
    pub fn description(&self) -> &str { if !self.comment.is_empty() { &self.comment } else { &self.generic_name } }
}

pub fn classify_xdg_categories(cats: &[String]) -> Vec<CategoryId> {
    let mut out = Vec::new();
    for r in cats {
        let m = match r.as_str() {
            "Utility" => Some(CategoryId::Accessories), "Education" | "Science" => Some(CategoryId::Education),
            "Game" => Some(CategoryId::Games), "Graphics" => Some(CategoryId::Graphics), "Network" => Some(CategoryId::Internet),
            "Office" => Some(CategoryId::Office), "AudioVideo" | "Audio" | "Video" => Some(CategoryId::SoundVideo),
            "Development" => Some(CategoryId::Development), "Settings" => Some(CategoryId::Preferences), "System" => Some(CategoryId::Administration), _ => None,
        };
        if let Some(c) = m && !out.contains(&c) { out.push(c); }
    }
    if out.is_empty() { out.push(CategoryId::Other); }
    out
}

pub fn sort_categories(present: &[CategoryId], include_recent_files: bool) -> Vec<CategoryEntry> {
    const STD: [CategoryId; 7] = [CategoryId::Accessories, CategoryId::Education, CategoryId::Games, CategoryId::Graphics, CategoryId::Internet, CategoryId::Office, CategoryId::SoundVideo];
    const BOT: [CategoryId; 4] = [CategoryId::Development, CategoryId::Other, CategoryId::Preferences, CategoryId::Administration];
    let mut e = vec![CategoryEntry { id: CategoryId::All, separator_before: false }];
    e.extend(STD.into_iter().filter(|c| present.contains(c)).map(|id| CategoryEntry { id, separator_before: false }));
    e.extend(BOT.into_iter().filter(|c| present.contains(c)).enumerate().map(|(i, id)| CategoryEntry { id, separator_before: i == 0 }));
    e.push(CategoryEntry { id: CategoryId::RecentApps, separator_before: true });
    if include_recent_files { e.push(CategoryEntry { id: CategoryId::RecentFiles, separator_before: false }); }
    e
}

#[derive(Debug, Clone, Default)] pub struct Catalog { pub apps: Vec<AppItem> }
impl Catalog {
    pub fn scan(locales: &[String], known: &mut HashSet<String>, mark_new: bool) -> Self {
        let cur = fde::current_desktop();
        let has_de = |l: &[&str]| cur.as_ref().is_some_and(|c| l.iter().any(|x| c.iter().any(|d| d.eq_ignore_ascii_case(x))));
        let mut by_key = BTreeMap::new();
        for p in fde::Iter::new(fde::default_paths()) {
            let Ok(de) = fde::DesktopEntry::from_path(p, Some(locales)) else { continue };
            if de.hidden() || matches!(de.exec().and_then(|e| e.split_ascii_whitespace().next()), None | Some("false")) { continue; }
            if de.name(&[] as &[&str]).is_some_and(|n| EXCLUSIONS.contains(&n.as_ref())) || de.not_show_in().is_some_and(|ns| has_de(&ns)) { continue; }
            if let Some(o) = de.only_show_in() { if cur.is_some() && !has_de(&o) { continue; } } else if de.no_display() { continue; }
            let key = de.flatpak().map_or_else(|| de.appid.clone(), |b| format!("{b}.{}", de.appid));
            if by_key.contains_key(&key) { continue; }
            let Some(name) = de.name(locales).map(|c| c.into_owned()) else { continue };
            let (id, gn, cm) = (de.appid.clone(), de.generic_name(locales).map(|c| c.into_owned()).unwrap_or_default(), de.comment(locales).map(|c| c.into_owned()).unwrap_or_default());
            let kw = de.keywords(locales).map(|k| k.into_iter().map(|s| s.into_owned()).collect::<Vec<_>>().join(" ")).unwrap_or_default();
            let raw_cats: Vec<String> = de.categories().map(|c| c.into_iter().map(str::to_string).collect()).unwrap_or_default();
            let cats = classify_xdg_categories(&raw_cats);
            let entry = DesktopEntryData::from_desktop_entry(locales, de);
            let ih = match &entry.icon {
                fde::IconSource::Name(n) => aero_common::icons::icon_handle(n, 128, &["application-default", "application-x-executable"]),
                _ => entry.icon.as_cosmic_icon(),
            };
            let is_new = if mark_new { !known.contains(&id) } else { known.insert(id.clone()); false };
            by_key.insert(key, AppItem::new(id, name, gn, cm, kw, cats, is_new, ih, entry));
        }
        let mut apps: Vec<_> = by_key.into_values().collect();
        apps.sort_by(|a, b| a.name_lower.cmp(&b.name_lower).then_with(|| a.id.cmp(&b.id)));
        Self { apps }
    }
    pub fn categories(&self, recent_files: bool) -> Vec<CategoryEntry> {
        let mut p = Vec::new();
        for &c in self.apps.iter().flat_map(|a| &a.categories) { if !p.contains(&c) { p.push(c); } }
        sort_categories(&p, recent_files)
    }
    pub fn index_by_id(&self, id: &str) -> Option<usize> { self.apps.iter().position(|a| a.id.eq_ignore_ascii_case(id) || a.name.eq_ignore_ascii_case(id)) }
    pub fn app_indices_for_category(&self, cat: CategoryId, recent: &[String]) -> Vec<usize> {
        match cat {
            CategoryId::All => (0..self.apps.len()).collect(),
            CategoryId::RecentApps => { let mut out = Vec::new(); for r in recent { if let Some(idx) = self.index_by_id(r) && !out.contains(&idx) { out.push(idx); } } out }
            CategoryId::RecentFiles => Vec::new(),
            o => self.apps.iter().enumerate().filter_map(|(i, a)| a.categories.contains(&o).then_some(i)).collect(),
        }
    }
    #[cfg(test)]
    pub fn apps_for_category(&self, cat: CategoryId, recent: &[String]) -> Vec<&AppItem> {
        self.app_indices_for_category(cat, recent).into_iter().map(|i| &self.apps[i]).collect()
    }
    pub fn find_by_id(&self, id: &str) -> Option<&AppItem> { self.index_by_id(id).map(|i| &self.apps[i]) }
    pub fn find_by_path(&self, p: &Path) -> Option<&AppItem> { self.apps.iter().find(|a| a.entry.path.as_deref() == Some(p)) }
    pub fn find_by_name(&self, n: &str) -> Option<&AppItem> { self.apps.iter().find(|a| a.name.eq_ignore_ascii_case(n)) }
    pub fn mark_launched(&mut self, id: &str, known: &mut HashSet<String>) { known.insert(id.into()); for a in &mut self.apps { if a.id.eq_ignore_ascii_case(id) { a.is_new = false; } } }
    pub fn search_local_indices(&self, query: &str) -> Vec<usize> {
        let q = query.trim().to_lowercase();
        if q.is_empty() { return Vec::new(); }
        let qs: String = q.chars().filter(|c| c.is_alphanumeric()).collect();
        let mut sc: Vec<_> = self.apps.iter().enumerate().filter_map(|(idx, a)| {
            let nl = a.name_lower.as_str();
            let s = if nl == q { Some((0, 0)) }
                else if let Some(p) = nl.find(&q) { Some((if p == 0 { 10 } else { 50 }, p)) }
                else if !qs.is_empty() && let Some(p) = a.name_alnum.find(&qs) { Some((if p == 0 { 20 } else { 80 }, p)) }
                else { [(&a.generic_lower, 1000), (&a.keywords_lower, 1000), (&a.comment_lower, 2000), (&a.id_lower, 3000)].into_iter().find_map(|(f, b)| f.find(&q).map(|p| (b, p))) };
            s.map(|(b, i)| (b, i, idx, nl))
        }).collect();
        sc.sort_by(|(ba, ia, _, na), (bb, ib, _, nb)| ba.cmp(bb).then(ia.cmp(ib)).then_with(|| na.cmp(nb)));
        sc.into_iter().take(25).map(|(_, _, idx, _)| idx).collect()
    }
    #[cfg(test)]
    pub fn search_local(&self, query: &str) -> Vec<&AppItem> {
        self.search_local_indices(query).into_iter().map(|i| &self.apps[i]).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dummy(id: &str, name: &str, cm: &str, kw: &str, cats: Vec<CategoryId>) -> AppItem {
        AppItem::new(id.into(), name.into(), String::new(), cm.into(), kw.into(), cats, false, icon::from_name("application-default").handle(), DesktopEntryData::default())
    }
    #[test] fn classify_xdg_categories_supports_multi_category_and_other_fallback() {
        assert_eq!(classify_xdg_categories(&["Graphics".into(), "Development".into(), "Graphics".into(), "GTK".into()]), vec![CategoryId::Graphics, CategoryId::Development]);
        assert_eq!(classify_xdg_categories(&["GTK".into(), "Qt".into()]), vec![CategoryId::Other]);
    }
    #[test] fn sort_categories_matches_cinnamon_dir_sort_bottom_order() {
        let s = sort_categories(&[CategoryId::Administration, CategoryId::Internet, CategoryId::Development, CategoryId::Accessories, CategoryId::Preferences, CategoryId::Other, CategoryId::Graphics], true);
        assert_eq!(s.iter().map(|e| e.id).collect::<Vec<_>>(), vec![CategoryId::All, CategoryId::Accessories, CategoryId::Graphics, CategoryId::Internet, CategoryId::Development, CategoryId::Other, CategoryId::Preferences, CategoryId::Administration, CategoryId::RecentApps, CategoryId::RecentFiles]);
        let sep = |id| s.iter().find(|e| e.id == id).unwrap().separator_before;
        assert!(sep(CategoryId::Development) && !sep(CategoryId::Other) && sep(CategoryId::RecentApps) && !sep(CategoryId::RecentFiles));
    }
    #[test] fn local_search_fallback_ranks_and_strips_punctuation() {
        let c = Catalog { apps: vec![dummy("org.foo.wrap", "My Firefox Wrapper", "", "web", vec![CategoryId::Internet]), dummy("firefox", "Firefox", "Web Browser", "internet", vec![CategoryId::Internet]), dummy("libreoffice-writer", "LibreOffice Writer", "Word Processor", "", vec![CategoryId::Office])] };
        let (r, s) = (c.search_local("firefox"), c.search_local("libre office"));
        assert_eq!((r[0].id.as_str(), r[1].id.as_str(), s.len(), s[0].id.as_str()), ("firefox", "org.foo.wrap", 1, "libreoffice-writer"));
    }
    #[test] fn new_app_highlight_clears_on_launch() {
        let (mut known, mut cat) = (HashSet::from(["firefox".into()]), Catalog { apps: vec![AppItem { is_new: true, ..dummy("org.new.app", "New App", "", "", vec![CategoryId::Accessories]) }] });
        assert!(cat.apps[0].is_new); cat.mark_launched("org.new.app", &mut known);
        assert!(!cat.apps[0].is_new && known.contains("org.new.app"));
    }
}
