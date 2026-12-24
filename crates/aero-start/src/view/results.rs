// SPDX-License-Identifier: GPL-3.0-only
use aero_common::prelude::*;
use aero_common::ui::bg_class;
use cosmic::iced::widget::scrollable::{Direction, Scrollbar, Viewport};
use cosmic::widget::{icon::IconFallback, scrollable};
use pop_launcher::GpuPreference;
use crate::app::{AeroStart, Message, ScrollPane};
use crate::catalog::{AppItem, CategoryId};
use crate::nav::FocusColumn;
use crate::theme::{AeroPalette, aero_tooltip, result_row_style};

const NORMAL_ICON_PX: u16 = 32;
const COMPACT_ICON_PX: u16 = 18;
const RIGHT_INSET: f32 = 18.0;

struct RowSpec<'a> {
    icon: Element<'a, Message>, title: &'a str, bold: bool, sec: Option<&'a str>, cat_icon: Option<widget::icon::Handle>,
    shortcut: Option<usize>, sel: bool, h: f32, sp: u16, compact: bool, press: Message, right: Message, tip: String,
}

fn build_row<'a>(s: RowSpec<'a>, p: AeroPalette) -> Element<'a, Message> {
    let t = ui::txt1(s.title, 12.0, p.text_primary, s.bold, false);
    let col: Element<'a, Message> = match s.sec.filter(|x| !x.is_empty()) {
        Some(sc) => column::with_children(vec![t, ui::txt1(sc, 10.5, p.text_secondary, false, false)]).spacing(1).width(Length::Fill).into(),
        None => container(t).width(Length::Fill).into(),
    };
    let mut kids: Vec<Element<'a, Message>> = vec![s.icon, col];
    if let Some(ch) = s.cat_icon { kids.push(container(widget::icon::icon(ch).size(14)).align_y(Vertical::Center).into()); }
    if let Some(i) = s.shortcut.filter(|&i| i < 9) { kids.push(ui::txt(format!("Ctrl+{}", i + 1), 9.5, p.text_disabled, false)); }
    let b = widget::button::custom(ui::vcentered(row::with_children(kids).spacing(s.sp).align_y(Vertical::Center)))
        .width(Length::Fill).height(Length::Fixed(s.h)).padding(if s.compact { [2, 6] } else { [4, 8] })
        .class(result_row_style(p, s.sel)).on_press(s.press);
    aero_tooltip(mouse_area(b).on_right_press(s.right), s.tip, widget::tooltip::Position::Bottom, p)
}

fn empty<'a>(msg: &'static str, p: AeroPalette) -> Element<'a, Message> {
    container(ui::txt(msg, 12.0, p.text_secondary, false)).width(Length::Fill).padding([16, 12]).align_x(Horizontal::Center).into()
}

#[allow(clippy::too_many_arguments)]
fn app_row<'a>(i: usize, it: &'a AppItem, sel: bool, p: AeroPalette, h: f32, desc_on: bool, ipx: u16, hint: bool) -> Element<'a, Message> {
    let (compact, desc) = (ipx != NORMAL_ICON_PX, it.description());
    build_row(RowSpec {
        icon: widget::icon::icon(it.icon_handle.clone()).size(ipx).into(), title: &it.name, bold: it.is_new,
        sec: desc_on.then_some(desc), cat_icon: None, shortcut: hint.then_some(i), sel, h,
        sp: if compact { 8 } else { 10 }, compact,
        press: Message::LaunchCatalogApp { id: it.id.clone(), gpu: GpuPreference::Default, action: None },
        right: Message::OpenAppContext(it.id.clone()), tip: desc.into(),
    }, p)
}

pub fn view_results(app: &AeroStart, p: AeroPalette) -> Element<'_, Message> {
    let (rh, compact) = (app.result_row_height(), app.config.compact_right_list);
    let (desc_on, ipx) = (app.config.show_descriptions && !compact, if compact { COMPACT_ICON_PX } else { NORMAL_ICON_PX });
    let is_sel = |i| app.nav.column == FocusColumn::Results && app.nav.result_idx == i;
    let mut rows: Vec<Element<'_, Message>> = Vec::new();

    if app.search_active() {
        if !app.launcher_unavailable && !app.search_results.is_empty() {
            for (i, it) in app.search_results.iter().enumerate() {
                let (pri, sec) = if it.window.is_some() { (&it.description, &it.name) } else { (&it.name, &it.description) };
                let icon = app.search_icons.get(i).and_then(Option::as_ref)
                    .map_or_else(|| widget::icon::from_name("application-x-executable").size(ipx).icon().into(), |h| widget::icon::icon(h.clone()).size(ipx).into());
                let tip = if sec.trim().is_empty() { pri.into() } else { format!("{pri}\n{sec}") };
                rows.push(build_row(RowSpec {
                    icon, title: pri.lines().next().unwrap_or(pri), bold: false, sec: desc_on.then(|| sec.lines().next().unwrap_or(sec)),
                    cat_icon: app.search_category_icons.get(i).and_then(|c| c.clone()), shortcut: Some(i), sel: is_sel(i), h: rh, sp: 8, compact,
                    press: Message::ActivateSearchResult(i), right: Message::RequestSearchContext(i), tip,
                }, p));
            }
        } else if !app.launcher_unavailable && !app.search_pending {
            rows.push(empty("No items match your search.", p));
        } else {
            let local = app.visible_local_search_apps();
            if local.is_empty() { rows.push(empty(if app.search_pending { "Searching..." } else { "No items match your search." }, p)); }
            else { rows.extend(local.iter().enumerate().map(|(i, it)| app_row(i, it, is_sel(i), p, rh, desc_on, ipx, true))); }
        }
    } else if app.active_category == CategoryId::RecentFiles {
        if app.recent_files.is_empty() { rows.push(empty("No recent documents.", p)); } else {
            for (i, f) in app.recent_files.iter().enumerate() {
                let icon = widget::icon::from_name(f.mime_type.replace('/', "-")).prefer_svg(true).size(ipx)
                    .fallback(Some(IconFallback::Names(vec!["text-x-generic".into(), "application-x-executable".into()]))).icon().into();
                rows.push(build_row(RowSpec {
                    icon, title: &f.name, bold: false, sec: desc_on.then_some(f.short_parent.as_str()), cat_icon: None, shortcut: None, sel: is_sel(i),
                    h: rh, sp: if compact { 8 } else { 10 }, compact, press: Message::OpenRecentFile(f.uri.clone()), right: Message::OpenRecentFileContext(f.uri.clone()),
                    tip: f.path.to_string_lossy().into_owned(),
                }, p));
            }
            let cb = widget::button::custom(ui::vcentered(row::with_children(vec![widget::icon::from_name("edit-clear-all-symbolic").size(16).icon().into(), ui::txt("Clear Recent Files", 11.5, p.text_secondary, false)]).spacing(8).align_y(Vertical::Center)))
                .width(Length::Fill).height(Length::Fixed(if compact { rh } else { 32.0 })).padding([4, 10])
                .class(result_row_style(p, is_sel(app.recent_files.len()))).on_press(Message::ClearRecentFiles);
            rows.push(aero_tooltip(cb, "Clear the recent documents list", widget::tooltip::Position::Top, p));
        }
    } else {
        let apps = app.visible_browse_apps();
        if apps.is_empty() { rows.push(empty(if app.active_category == CategoryId::RecentApps { "No recently launched applications yet." } else { "No applications in this category." }, p)); }
        else { rows.extend(apps.iter().enumerate().map(|(i, it)| app_row(i, it, is_sel(i), p, rh, desc_on, ipx, false))); }
    }

    let list = scrollable(column::with_children(rows).spacing(1).padding(Padding { top: 5.0, right: RIGHT_INSET, bottom: 5.0, left: 6.0 }))
        .id(app.scroll_id(ScrollPane::Results)).direction(Direction::Vertical(Scrollbar::new().width(6).scroller_width(6).margin(2)))
        .on_scroll(|v: Viewport| Message::ScrollChanged(ScrollPane::Results, v.absolute_offset().y, v.bounds().height)).width(Length::Fill).height(Length::Fill);
    container(list).width(Length::Fill).height(Length::Fill).class(bg_class(p.col3_bg)).into()
}
