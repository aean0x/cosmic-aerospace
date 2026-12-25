// SPDX-License-Identifier: GPL-3.0-only
use aero_common::prelude::*;
use aero_common::ui::bg_class;
use cosmic::iced::widget::scrollable::{Direction, Scrollbar, Viewport};
use cosmic::widget::scrollable;
use pop_launcher::GpuPreference;
use crate::app::{AeroStart, Message, ScrollPane};
use crate::catalog::{AppItem, CategoryId};
use crate::config::compute_virtual_window;
use crate::nav::FocusColumn;
use crate::theme::{AeroPalette, aero_tooltip, result_row_style};

const NORMAL_ICON_PX: u16 = 32;
const COMPACT_ICON_PX: u16 = 18;
const HORIZ_INSET: f32 = 6.0;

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

fn virtualized_list<'a, F>(total: usize, scroll_y: f32, viewport_h: f32, row_h: f32, mut make_row: F, trailing: Option<Element<'a, Message>>) -> Element<'a, Message>
where
    F: FnMut(usize) -> Element<'a, Message>,
{
    let stride = row_h + 1.0;
    let (mut start, mut end) = compute_virtual_window(total, scroll_y, viewport_h, stride, 5);
    if total > 0 && start >= end {
        start = start.min(total - 1);
        end = (start + 1).min(total);
    }
    let top_h = start as f32 * stride;
    let bot_h = if end < total { (total - end) as f32 * stride } else { 0.0 };
    let vis: Vec<Element<'a, Message>> = (start..end).map(&mut make_row).collect();
    let mut kids: Vec<Element<'a, Message>> = Vec::with_capacity(4);
    kids.push(widget::space::vertical().height(Length::Fixed(top_h)).into());
    kids.push(column::with_children(vis).spacing(1).width(Length::Fill).into());
    kids.push(widget::space::vertical().height(Length::Fixed(bot_h)).into());
    if let Some(tr) = trailing {
        kids.push(container(tr).width(Length::Fill).padding(Padding::new(0.0).top(1.0)).into());
    }
    column::with_children(kids).spacing(0).padding(Padding { top: 5.0, right: HORIZ_INSET, bottom: 5.0, left: HORIZ_INSET }).into()
}

pub fn view_results(app: &AeroStart, p: AeroPalette) -> Element<'_, Message> {
    let (rh, compact) = (app.result_row_height(), app.config.compact_right_list);
    let (desc_on, ipx) = (app.config.show_descriptions && !compact, if compact { COMPACT_ICON_PX } else { NORMAL_ICON_PX });
    let is_sel = |i| app.nav.column == FocusColumn::Results && app.nav.result_idx == i;
    let sy = app.scroll_y(ScrollPane::Results);
    let vp_h = { let v = app.viewport_h(ScrollPane::Results); if v > 10.0 { v } else { app.view_geometry().list_viewport_h } };

    let content: Element<'_, Message> = if app.search_active() {
        if !app.launcher_unavailable && !app.search_results.is_empty() {
            virtualized_list(app.search_results.len(), sy, vp_h, rh, |i| {
                let it = &app.search_results[i];
                let (pri, sec) = if it.window.is_some() { (&it.description, &it.name) } else { (&it.name, &it.description) };
                let icon_h = app.search_icons.get(i).and_then(Option::as_ref).cloned().unwrap_or_else(|| app.icons.default_app.clone());
                let tip = if sec.trim().is_empty() { pri.into() } else { format!("{pri}\n{sec}") };
                build_row(RowSpec {
                    icon: widget::icon::icon(icon_h).size(ipx).into(), title: pri.lines().next().unwrap_or(pri), bold: false,
                    sec: desc_on.then(|| sec.lines().next().unwrap_or(sec)), cat_icon: app.search_category_icons.get(i).cloned().flatten(),
                    shortcut: Some(i), sel: is_sel(i), h: rh, sp: 8, compact,
                    press: Message::ActivateSearchResult(i), right: Message::RequestSearchContext(i), tip,
                }, p)
            }, None)
        } else if !app.launcher_unavailable && !app.search_pending {
            empty("No items match your search.", p)
        } else if app.cached_local_search_indices.is_empty() {
            empty(if !app.launcher_unavailable && app.search_pending { "Searching..." } else { "No items match your search." }, p)
        } else {
            virtualized_list(app.cached_local_search_indices.len(), sy, vp_h, rh, |i| {
                let it = &app.catalog.apps[app.cached_local_search_indices[i]];
                app_row(i, it, is_sel(i), p, rh, desc_on, ipx, true)
            }, None)
        }
    } else if app.active_category == CategoryId::RecentFiles {
        if app.recent_files.is_empty() {
            empty("No recent documents.", p)
        } else {
            let cb = widget::button::custom(ui::vcentered(row::with_children(vec![widget::icon::icon(app.icons.clear_recent.clone()).size(16).into(), ui::txt("Clear Recent Files", 11.5, p.text_secondary, false)]).spacing(8).align_y(Vertical::Center)))
                .width(Length::Fill).height(Length::Fixed(if compact { rh } else { 32.0 })).padding([4, 10])
                .class(result_row_style(p, is_sel(app.recent_files.len()))).on_press(Message::ClearRecentFiles);
            let clear_el = aero_tooltip(cb, "Clear the recent documents list", widget::tooltip::Position::Top, p);
            virtualized_list(app.recent_files.len(), sy, vp_h, rh, |i| {
                let f = &app.recent_files[i];
                let ih = app.recent_file_icons.get(i).cloned().unwrap_or_else(|| app.icons.default_app.clone());
                build_row(RowSpec {
                    icon: widget::icon::icon(ih).size(ipx).into(), title: &f.name, bold: false, sec: desc_on.then_some(f.short_parent.as_str()),
                    cat_icon: None, shortcut: None, sel: is_sel(i), h: rh, sp: if compact { 8 } else { 10 }, compact,
                    press: Message::OpenRecentFile(f.uri.clone()), right: Message::OpenRecentFileContext(f.uri.clone()),
                    tip: f.path.to_string_lossy().into_owned(),
                }, p)
            }, Some(clear_el))
        }
    } else if app.cached_browse_indices.is_empty() {
        empty(if app.active_category == CategoryId::RecentApps { "No recently launched applications yet." } else { "No applications in this category." }, p)
    } else {
        virtualized_list(app.cached_browse_indices.len(), sy, vp_h, rh, |i| {
            let it = &app.catalog.apps[app.cached_browse_indices[i]];
            app_row(i, it, is_sel(i), p, rh, desc_on, ipx, false)
        }, None)
    };

    let mut list = scrollable(content)
        .id(app.scroll_id(ScrollPane::Results)).direction(Direction::Vertical(Scrollbar::new().width(4).scroller_width(4).margin(1)))
        .width(Length::Fill).height(Length::Fill);
    if !app.is_surface_resizing() { list = list.on_scroll(|v: Viewport| Message::ScrollChanged(ScrollPane::Results, v.absolute_offset().y, v.bounds().height)); }
    container(list).width(Length::Fill).height(Length::Fill).class(bg_class(p.col3_bg)).into()
}
