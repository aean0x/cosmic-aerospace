// SPDX-License-Identifier: GPL-3.0-only
use aero_common::prelude::*;
use aero_common::tasks_config::CombineMode;
use cosmic::widget::scrollable;
use crate::app::{AeroStart, Message, SettingChange};
use crate::config::{MenuSizePreset, PlaceToggle, SearchPosition};
use crate::theme::*;

fn card<'a>(title: &'static str, hint: Option<&'static str>, rows: Vec<Element<'a, Message>>, p: AeroPalette) -> Element<'a, Message> {
    let mut head = vec![ui::txt(title, 13.0, p.heading, true)];
    if let Some(h) = hint { head.push(ui::txt(h, 11.0, p.text_secondary, false)); }
    let mut kids = vec![row::with_children(head).spacing(10).align_y(Vertical::Center).into()];
    kids.extend(rows);
    container(column::with_children(kids).spacing(9)).width(Length::Fill).padding([10, 14]).class(settings_card_style(p)).into()
}
fn lbl<'a>(l: &'static str, d: Option<&'static str>, p: AeroPalette) -> Element<'a, Message> {
    let mut v = vec![ui::txt(l, 12.0, p.text_primary, false)];
    if let Some(d) = d { v.push(ui::txt(d, 10.5, p.text_secondary, false)); }
    column::with_children(v).spacing(1).width(Length::Fill).into()
}
fn choice<'a>(l: &'static str, d: Option<&'static str>, opts: Vec<(&'static str, bool, Message)>, p: AeroPalette) -> Element<'a, Message> {
    let segs: Vec<Element<'a, Message>> = opts.into_iter().map(|(s, sel, m)| widget::button::custom(widget::text::text(s).size(11.5).font(ui::font(sel))).padding([4, 14]).class(settings_segment_style(p, sel)).on_press(m).into()).collect();
    row::with_children(vec![lbl(l, d, p), container(row::with_children(segs).spacing(2)).padding(2).class(settings_segment_track_style(p)).into()]).spacing(12).align_y(Vertical::Center).into()
}
fn toggle<'a>(l: &'static str, d: Option<&'static str>, on: bool, m: Message, p: AeroPalette) -> Element<'a, Message> {
    let (k, sp): (Element<'a, Message>, Element<'a, Message>) = (container(widget::space::horizontal()).width(Length::Fixed(14.0)).height(Length::Fixed(14.0)).class(settings_switch_knob_style(p)).into(), widget::space::horizontal().width(Length::Fill).into());
    let tr = container(row::with_children(if on { vec![sp, k] } else { vec![k, sp] }).align_y(Vertical::Center)).width(Length::Fixed(38.0)).height(Length::Fixed(20.0)).padding(2).class(settings_switch_track_style(p, on));
    row::with_children(vec![lbl(l, d, p), widget::button::custom(tr).padding(0).class(settings_bare_btn_style()).on_press(m).into()]).spacing(12).align_y(Vertical::Center).into()
}

pub fn view_settings(app: &AeroStart, p: AeroPalette, mgh: f32) -> Element<'_, Message> {
    let (small, cm, g) = (PanelMetrics::for_height(app.panel_height).small_icons, app.tasks_config.combine_mode, app.config.geometry());
    let back = widget::button::custom(row::with_children(vec![widget::text::text("\u{2039}").size(15.0).font(ui::font(true)).into(), widget::text::text("Back").size(11.5).font(ui::font(false)).into()]).spacing(5).align_y(Vertical::Center))
        .padding([4, 12]).class(settings_pill_btn_style(p, false)).on_press(Message::ToggleCustomizer);
    let hdr = container(row::with_children(vec![back.into(), widget::text::text("Taskbar & Start Menu Settings").size(15.0).font(ui::font(true)).class(cosmic::theme::Text::Color(p.text_primary)).width(Length::Fill).into()]).spacing(12).align_y(Vertical::Center))
        .width(Length::Fill).padding([6, 8]).class(settings_header_bar_style(p));
    let taskbar = card("Taskbar", None, vec![
        choice("Taskbar size", None, vec![("Standard", !small, Message::Setting(SettingChange::SmallIcons(false))), ("Small", small, Message::Setting(SettingChange::SmallIcons(true)))], p),
        choice("Combine taskbar buttons", Some("Group windows from the same app under one button."), [CombineMode::AlwaysCombine, CombineMode::CombineWhenFull, CombineMode::NeverCombine].into_iter().map(|m| (m.label(), cm == m, Message::Setting(SettingChange::CombineMode(m)))).collect(), p),
    ], p);
    let mut srows = vec![
        choice("Menu size", None, MenuSizePreset::ALL.into_iter().map(|pr| (pr.label(), pr.matches(g.width, g.main_glass_h), Message::Setting(SettingChange::SizePreset(pr)))).collect(), p),
        choice("Search bar position", None, [SearchPosition::Bottom, SearchPosition::Top].into_iter().map(|sp| (sp.label(), app.config.search_position == sp, Message::Setting(SettingChange::SearchPosition(sp)))).collect(), p),
    ];
    for (l, d, on, sc) in [
        ("Switch categories on hover", "Point at a category to open it, without clicking.", app.config.category_hover, SettingChange::CategoryHover),
        ("Show app descriptions", "Show a short description under each app name.", app.config.show_descriptions, SettingChange::ShowDescriptions),
        ("Compact app list", "Use smaller icons and hide descriptions in the app list.", app.config.compact_right_list, SettingChange::CompactRightList),
        ("Show Recent Files", "Add a Recent Files category to the menu.", app.config.show_recent_files, SettingChange::ShowRecentFiles),
        ("Profile picture above the menu", "Let your profile picture overlap the top edge of the Start menu.", app.config.avatar_overhang, SettingChange::AvatarOverhang),
    ] { srows.push(toggle(l, Some(d), on, Message::Setting(sc), p)); }
    let ppill = |t: PlaceToggle| -> Element<'_, Message> {
        let on = app.config.places.is_enabled(t);
        widget::button::custom(row::with_children(vec![widget::text::text(if on { "\u{2713}" } else { "+" }).size(11.0).font(ui::font(true)).into(), widget::text::text(t.label()).size(11.5).font(ui::font(on)).into()]).spacing(5).align_y(Vertical::Center))
            .padding([4, 12]).class(settings_segment_style(p, on)).on_press(Message::Setting(SettingChange::Place(t))).into()
    };
    let places = card("Sidebar Places", Some("Choose which shortcuts appear in the left sidebar."), vec![
        row::with_children(PlaceToggle::ALL[..4].iter().copied().map(ppill)).spacing(6).into(),
        row::with_children(PlaceToggle::ALL[4..].iter().copied().map(ppill)).spacing(6).into(),
    ], p);
    let body = scrollable(column::with_children(vec![taskbar, card("Start Menu", None, srows, p), places]).spacing(10).padding([2, 8, 4, 2])).width(Length::Fill).height(Length::Fill);
    let ftr = container(row::with_children(vec![
        widget::text::text("Tip: drag the top-right corner or the sidebar divider to resize the Start menu.").size(10.5).font(ui::font(false)).class(cosmic::theme::Text::Color(p.text_secondary)).width(Length::Fill).into(),
        widget::button::custom(widget::text::text("Reset to defaults").size(11.0).font(ui::font(false))).padding([4, 12]).class(settings_pill_btn_style(p, false)).on_press(Message::Setting(SettingChange::ResetDefaults)).into(),
    ]).spacing(10).align_y(Vertical::Center)).width(Length::Fill).padding([4, 8]).align_x(Horizontal::Right);
    container(column::with_children(vec![hdr.into(), body.into(), ftr.into()]).spacing(8).height(Length::Fill))
        .width(Length::Fill).height(Length::Fixed((mgh - 18.0).max(200.0))).padding(8).class(settings_glass_pane_style(p)).into()
}
