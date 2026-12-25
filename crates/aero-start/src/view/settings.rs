// SPDX-License-Identifier: GPL-3.0-only
use aero_common::prelude::*;
use aero_common::tasks_config::CombineMode;
use cosmic::widget::{scrollable, text_input};
use crate::app::{AeroStart, Message, SettingChange, ShortcutAction, ShortcutKindTab};
use crate::config::{BuiltinPlace, MenuSizePreset, SearchPosition};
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

fn contains_ignore_ascii_case(hay: &str, needle: &str) -> bool {
    if needle.is_empty() { return true; }
    let (hb, nb) = (hay.as_bytes(), needle.as_bytes());
    nb.len() <= hb.len() && hb.windows(nb.len()).any(|w| w.eq_ignore_ascii_case(nb))
}

fn shortcut_text_input<'a>(ph: &'static str, val: &'a str, on_ch: fn(String) -> ShortcutAction, p: AeroPalette) -> Element<'a, Message> {
    text_input(ph, val)
        .on_input(move |v| Message::Shortcut(on_ch(v)))
        .on_paste(move |v| Message::Shortcut(on_ch(v)))
        .on_submit(|_| Message::Shortcut(ShortcutAction::SaveEdit))
        .size(11.5).font(segoe_ui()).padding([4, 8]).style(settings_input_style(p)).into()
}

fn view_shortcut_editor(app: &AeroStart, p: AeroPalette) -> Option<Element<'_, Message>> {
    let ed = app.shortcut_editor.as_ref()?;
    let title = if ed.editing_idx.is_some() { "Edit Shortcut" } else { "New Shortcut" };
    let kind_segs: Vec<Element<'_, Message>> = ShortcutKindTab::ALL.into_iter().map(|k| {
        let sel = ed.kind == k;
        widget::button::custom(widget::text::text(k.label()).size(11.0).font(ui::font(sel)))
            .padding([3, 10]).class(settings_segment_style(p, sel)).on_press(Message::Shortcut(ShortcutAction::SetKind(k))).into()
    }).collect();
    let hdr = row::with_children(vec![
        ui::txt(title, 12.0, p.heading, true),
        widget::space::horizontal().width(Length::Fill).into(),
        container(row::with_children(kind_segs).spacing(2)).padding(2).class(settings_segment_track_style(p)).into(),
    ]).spacing(8).align_y(Vertical::Center);

    let mut fields: Vec<Element<'_, Message>> = vec![
        hdr.into(),
        row::with_children(vec![
            container(ui::txt("Label", 11.5, p.text_secondary, false)).width(Length::Fixed(56.0)).into(),
            shortcut_text_input("Custom display label (optional)", &ed.label, ShortcutAction::SetLabel, p),
        ]).spacing(8).align_y(Vertical::Center).into(),
    ];

    match ed.kind {
        ShortcutKindTab::Place => {
            let pill = |bp: BuiltinPlace| -> Element<'_, Message> {
                let sel = ed.place == bp;
                widget::button::custom(widget::text::text(bp.label()).size(11.0).font(ui::font(sel)))
                    .padding([3, 9]).class(settings_segment_style(p, sel)).on_press(Message::Shortcut(ShortcutAction::SetPlace(bp))).into()
            };
            fields.push(row::with_children(vec![
                container(ui::txt("Folder", 11.5, p.text_secondary, false)).width(Length::Fixed(56.0)).into(),
                column::with_children(vec![
                    row::with_children(BuiltinPlace::ALL[..4].iter().copied().map(pill)).spacing(4).into(),
                    row::with_children(BuiltinPlace::ALL[4..].iter().copied().map(pill)).spacing(4).into(),
                ]).spacing(4).into(),
            ]).spacing(8).align_y(Vertical::Top).into());
        }
        ShortcutKindTab::Path => {
            fields.push(row::with_children(vec![
                container(ui::txt("Path", 11.5, p.text_secondary, false)).width(Length::Fixed(56.0)).into(),
                shortcut_text_input("Folder or file path (e.g. ~/Projects)", &ed.target, ShortcutAction::SetTarget, p),
            ]).spacing(8).align_y(Vertical::Center).into());
        }
        ShortcutKindTab::Command => {
            fields.push(row::with_children(vec![
                container(ui::txt("Cmd", 11.5, p.text_secondary, false)).width(Length::Fixed(56.0)).into(),
                shortcut_text_input("Command to run (e.g. foot -e htop)", &ed.target, ShortcutAction::SetTarget, p),
            ]).spacing(8).align_y(Vertical::Center).into());
        }
        ShortcutKindTab::DesktopEntry => {
            fields.push(row::with_children(vec![
                container(ui::txt("App", 11.5, p.text_secondary, false)).width(Length::Fixed(56.0)).into(),
                shortcut_text_input("Filter installed apps or enter .desktop ID / path", &ed.target, ShortcutAction::SetTarget, p),
            ]).spacing(8).align_y(Vertical::Center).into());
            let q = ed.target.trim();
            let matches: Vec<Element<'_, Message>> = app.catalog.apps.iter()
                .filter(|a| contains_ignore_ascii_case(&a.name, q) || contains_ignore_ascii_case(&a.id, q))
                .take(5)
                .map(|a| {
                    widget::button::custom(row::with_children(vec![
                        widget::icon::icon(a.icon_handle.clone()).size(16).into(),
                        ui::txt1(&a.name, 11.5, p.text_primary, false, false),
                        ui::txt1(&a.id, 10.0, p.text_secondary, false, false),
                    ]).spacing(6).align_y(Vertical::Center))
                        .width(Length::Fill).padding([3, 8]).class(result_row_style(p, a.id.eq_ignore_ascii_case(ed.target.trim())))
                        .on_press(Message::Shortcut(ShortcutAction::PickApp(a.id.clone(), a.name.clone()))).into()
                }).collect();
            if !matches.is_empty() {
                fields.push(container(column::with_children(matches).spacing(1)).width(Length::Fill).padding(3).class(settings_shortcut_row_style(p, true)).into());
            }
        }
    }

    fields.push(row::with_children(vec![
        container(ui::txt("Icon", 11.5, p.text_secondary, false)).width(Length::Fixed(56.0)).into(),
        shortcut_text_input("Icon name or file path (optional)", &ed.icon, ShortcutAction::SetIcon, p),
    ]).spacing(8).align_y(Vertical::Center).into());

    if let Some(err) = ed.error {
        fields.push(ui::txt(err, 11.0, Color::from_rgb8(0xD9, 0x38, 0x38), true));
    }
    let save_lbl = if ed.editing_idx.is_some() { "Save Changes" } else { "Add Shortcut" };
    fields.push(row::with_children(vec![
        widget::space::horizontal().width(Length::Fill).into(),
        widget::button::custom(widget::text::text("Cancel").size(11.0).font(ui::font(false)))
            .padding([4, 12]).class(settings_pill_btn_style(p, false)).on_press(Message::Shortcut(ShortcutAction::CancelEdit)).into(),
        widget::button::custom(widget::text::text(save_lbl).size(11.0).font(ui::font(true)))
            .padding([4, 12]).class(settings_pill_btn_style(p, true)).on_press(Message::Shortcut(ShortcutAction::SaveEdit)).into(),
    ]).spacing(6).align_y(Vertical::Center).into());

    Some(container(column::with_children(fields).spacing(7)).width(Length::Fill).padding([8, 10]).class(settings_editor_box_style(p)).into())
}

fn view_shortcuts_card(app: &AeroStart, p: AeroPalette) -> Element<'_, Message> {
    let shortcuts = app.config.shortcuts();
    let total = shortcuts.len();
    let mut rows: Vec<Element<'_, Message>> = Vec::new();

    let add_btn = widget::button::custom(widget::text::text("+ Add Shortcut").size(11.0).font(ui::font(true)))
        .padding([4, 12]).class(settings_pill_btn_style(p, app.shortcut_editor.as_ref().is_some_and(|e| e.editing_idx.is_none())))
        .on_press(Message::Shortcut(ShortcutAction::OpenAdd));
    let missing_places: Vec<BuiltinPlace> = BuiltinPlace::ALL.into_iter().filter(|&bp| !app.config.has_builtin_place(bp)).collect();
    if missing_places.is_empty() {
        rows.push(row::with_children(vec![widget::space::horizontal().width(Length::Fill).into(), add_btn.into()]).align_y(Vertical::Center).into());
    } else {
        let mut qrows: Vec<Element<'_, Message>> = Vec::new();
        for chunk in missing_places.chunks(4) {
            let pills: Vec<Element<'_, Message>> = chunk.iter().map(|&bp| {
                widget::button::custom(widget::text::text(format!("+ {}", bp.label())).size(10.5).font(ui::font(false)))
                    .padding([3, 8]).class(settings_icon_btn_style(p, true)).on_press(Message::Shortcut(ShortcutAction::QuickAddPlace(bp))).into()
            }).collect();
            qrows.push(row::with_children(pills).spacing(5).align_y(Vertical::Center).into());
        }
        rows.push(row::with_children(vec![
            column::with_children(qrows).spacing(4).width(Length::Fill).into(),
            add_btn.into(),
        ]).spacing(8).align_y(Vertical::Top).into());
    }

    if let Some(editor) = view_shortcut_editor(app, p) { rows.push(editor); }

    if shortcuts.is_empty() {
        rows.push(container(ui::txt("No shortcuts yet. Add a built-in folder above or create a custom shortcut.", 11.0, p.text_secondary, false)).width(Length::Fill).padding([8, 6]).into());
    } else {
        let mut list_rows: Vec<Element<'_, Message>> = Vec::with_capacity(total);
        for (i, sc) in shortcuts.iter().enumerate() {
            let editing = app.shortcut_editor.as_ref().is_some_and(|e| e.editing_idx == Some(i));
            let badge = container(ui::txt(sc.kind.badge_label(), 9.5, p.heading, true)).padding([1, 5]).class(settings_badge_style(p));
            let title_col = column::with_children(vec![
                row::with_children(vec![ui::txt1(&sc.label, 11.5, if sc.enabled { p.text_primary } else { p.text_disabled }, true, false), badge.into()]).spacing(6).align_y(Vertical::Center).into(),
                ui::txt1(sc.kind.target_summary(), 10.0, p.text_secondary, false, false),
            ]).spacing(1).width(Length::Fill);
            let up = widget::button::custom(ui::centered(widget::text::text("▲").size(9.5))).width(Length::Fixed(22.0)).height(Length::Fixed(22.0)).padding(0)
                .class(settings_icon_btn_style(p, i > 0)).on_press_maybe((i > 0).then_some(Message::Shortcut(ShortcutAction::Move(i, -1))));
            let dn = widget::button::custom(ui::centered(widget::text::text("▼").size(9.5))).width(Length::Fixed(22.0)).height(Length::Fixed(22.0)).padding(0)
                .class(settings_icon_btn_style(p, i + 1 < total)).on_press_maybe((i + 1 < total).then_some(Message::Shortcut(ShortcutAction::Move(i, 1))));
            let en = widget::button::custom(widget::text::text(if sc.enabled { "On" } else { "Off" }).size(10.5).font(ui::font(sc.enabled)))
                .padding([3, 7]).class(settings_segment_style(p, sc.enabled)).on_press(Message::Shortcut(ShortcutAction::Toggle(i)));
            let ed_b = widget::button::custom(widget::text::text("Edit").size(10.5).font(ui::font(editing)))
                .padding([3, 8]).class(if editing { settings_pill_btn_style(p, true) } else { settings_icon_btn_style(p, true) }).on_press(Message::Shortcut(ShortcutAction::OpenEdit(i)));
            let del = widget::button::custom(ui::centered(widget::text::text("×").size(13.0))).width(Length::Fixed(22.0)).height(Length::Fixed(22.0)).padding(0)
                .class(settings_danger_btn_style(p)).on_press(Message::Shortcut(ShortcutAction::Delete(i)));
            list_rows.push(container(row::with_children(vec![title_col.into(), up.into(), dn.into(), en.into(), ed_b.into(), del.into()]).spacing(4).align_y(Vertical::Center))
                .width(Length::Fill).padding([5, 8]).class(settings_shortcut_row_style(p, sc.enabled)).into());
        }
        rows.push(column::with_children(list_rows).spacing(4).width(Length::Fill).into());
    }

    rows.push(toggle("Include GTK bookmarks", Some("Append bookmarked folders from Files below custom shortcuts."), app.config.gtk_bookmarks_enabled(), Message::Shortcut(ShortcutAction::ToggleGtkBookmarks), p));
    card("Sidebar Shortcuts", Some("Add, edit, rename, reorder, or hide left-column shortcuts."), rows, p)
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
        ("Hide left-column icons", "Show text-only labels in the left column (icons stay visible in narrow icon-rail mode).", app.config.hide_sidebar_icons, SettingChange::HideSidebarIcons),
        ("Show Recent Files", "Add a Recent Files category to the menu.", app.config.show_recent_files, SettingChange::ShowRecentFiles),
        ("Profile picture above the menu", "Let your profile picture overlap the top edge of the Start menu.", app.config.avatar_overhang, SettingChange::AvatarOverhang),
        ("Collapsible third column", "Open as two columns; click a category to sweep its apps out to the right, and click it again to fold them back.", app.config.collapsible_third_column, SettingChange::CollapsibleThirdColumn),
    ] { srows.push(toggle(l, Some(d), on, Message::Setting(sc), p)); }
    let shortcuts = view_shortcuts_card(app, p);
    let body = scrollable(column::with_children(vec![taskbar, card("Start Menu", None, srows, p), shortcuts]).spacing(10).padding([2, 8, 4, 2])).width(Length::Fill).height(Length::Fill);
    let ftr = container(row::with_children(vec![
        widget::text::text("Tip: drag the top-right corner or the sidebar divider to resize the Start menu.").size(10.5).font(ui::font(false)).class(cosmic::theme::Text::Color(p.text_secondary)).width(Length::Fill).into(),
        widget::button::custom(widget::text::text("Reset to defaults").size(11.0).font(ui::font(false))).padding([4, 12]).class(settings_pill_btn_style(p, false)).on_press(Message::Setting(SettingChange::ResetDefaults)).into(),
    ]).spacing(10).align_y(Vertical::Center)).width(Length::Fill).padding([4, 8]).align_x(Horizontal::Right);
    container(column::with_children(vec![hdr.into(), body.into(), ftr.into()]).spacing(8).height(Length::Fill))
        .width(Length::Fill).height(Length::Fixed((mgh - 18.0).max(200.0))).padding(8).class(settings_glass_pane_style(p)).into()
}
