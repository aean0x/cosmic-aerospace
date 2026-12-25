// SPDX-License-Identifier: GPL-3.0-only
use aero_common::prelude::*;
use aero_common::ui::bg_class;
use cosmic::iced::widget::scrollable::{Direction, Scrollbar, Viewport};
use cosmic::widget::scrollable;
use pop_launcher::GpuPreference;
use super::{power_action_icon, power_action_message, view_avatar_tile};
use crate::app::{AeroStart, Message, ScrollPane};
use crate::avatar::{AVATAR_OVERHANG_PX, AVATAR_OVERHANG_SIZE_PX};
use crate::config::{PowerRailAction, SidebarMetrics};
use crate::nav::FocusColumn;
use crate::power::PowerAction;
use crate::theme::{AeroPalette, aero_tooltip, glass_etched_separator, glass_shadow_label, power_rail_button_style, power_split_chevron_style, power_split_primary_style, sidebar_item_style};

#[allow(clippy::too_many_arguments)]
fn sb_row<'a>(icon: Option<Element<'a, Message>>, lbl: String, tip: String, sm: SidebarMetrics, row_h: f32, p: AeroPalette, sel: bool, pv: u16, press: Message, right: Message) -> Element<'a, Message> {
    let has_icon = icon.is_some();
    let body: Element<'a, Message> = match (sm.icon_only, icon) {
        (true, Some(ic)) => ui::centered(ic),
        (false, Some(ic)) => row::with_children(vec![ic, glass_shadow_label(lbl, 12.0, false)]).spacing(8).align_y(Vertical::Center).into(),
        (_, None) => glass_shadow_label(lbl, 12.0, false),
    };
    let pad = if sm.icon_only { [3, 2] } else if !has_icon { [pv, 10] } else { [pv, 8] };
    let b = widget::button::custom(ui::vcentered(body)).width(Length::Fill).height(Length::Fixed(row_h))
        .padding(pad).class(sidebar_item_style(p, sel)).on_press(press);
    aero_tooltip(mouse_area(b).on_right_press(right), tip, widget::tooltip::Position::Right, p)
}

pub fn view_sidebar(app: &AeroStart, p: AeroPalette, width: f32) -> Element<'_, Message> {
    let (sm, row_h) = (app.config.sidebar_metrics(), app.config.sidebar_row_height());
    let show_icons = sm.icon_only || !app.config.hide_sidebar_icons;
    let slen = app.resolved_shortcuts.len();
    let mut items: Vec<Element<'_, Message>> = app.resolved_shortcuts.iter().enumerate().map(|(i, sc)| {
        let sel = app.nav.column == FocusColumn::Sidebar && app.nav.sidebar_idx == i;
        let icon = show_icons.then(|| {
            let h = app.shortcut_icons.get(i).cloned().unwrap_or_else(|| app.icons.default_app.clone());
            widget::icon::icon(h).size(sm.place_icon_px).into()
        });
        let tip = if sc.tooltip.is_empty() || sc.tooltip == sc.label { sc.label.clone() } else { format!("{} — {}", sc.label, sc.tooltip) };
        sb_row(icon, sc.label.clone(), tip, sm, row_h, p, sel, 4, Message::ActivateShortcut(i), Message::OpenShortcutContext(i))
    }).collect();
    if slen > 0 && !app.cached_favorite_indices.is_empty() { items.push(container(glass_etched_separator()).width(Length::Fill).padding([4, 4]).into()); }
    for (pos, &(fi, ci)) in app.cached_favorite_indices.iter().enumerate() {
        let Some(it) = app.catalog.apps.get(ci) else { continue };
        let sel = app.nav.column == FocusColumn::Sidebar && app.nav.sidebar_idx == slen + pos;
        let desc = it.description();
        let tip = if desc.is_empty() { it.name.clone() } else if sm.icon_only { format!("{}\n{desc}", it.name) } else { desc.into() };
        let icon = show_icons.then(|| widget::icon::icon(it.icon_handle.clone()).size(sm.fav_icon_px).into());
        items.push(sb_row(icon, it.name.clone(), tip, sm, row_h, p, sel, 3, Message::LaunchCatalogApp { id: it.id.clone(), gpu: GpuPreference::Default, action: None }, Message::OpenFavoriteContext(fi, it.id.clone())));
    }
    let mut mid = scrollable(column::with_children(items).spacing(2).padding([2, 2, 4, 2])).id(app.scroll_id(ScrollPane::Sidebar))
        .direction(Direction::Vertical(Scrollbar::hidden())).width(Length::Fill).height(Length::Fill);
    if !app.is_surface_resizing() { mid = mid.on_scroll(|v: Viewport| Message::ScrollChanged(ScrollPane::Sidebar, v.absolute_offset().y, v.bounds().height)); }
    container(column::with_children(vec![user_hdr(app, sm, p, width), container(glass_etched_separator()).width(Length::Fill).padding([4, 4]).into(), mid.into(), power_rail(app, p)]).spacing(2).height(Length::Fill))
        .width(Length::Fixed(width)).height(Length::Fill).padding(Padding::from([2.0, 2.0])).into()
}

fn user_hdr(app: &AeroStart, sm: SidebarMetrics, p: AeroPalette, w: f32) -> Element<'_, Message> {
    let tip = format!("{} — Account Settings", app.user_display_name());
    if app.config.avatar_overhang {
        if sm.icon_only {
            let av_sz = (AVATAR_OVERHANG_SIZE_PX as f32).min(w.max(40.0));
            let overhang_part = (av_sz * (AVATAR_OVERHANG_PX as f32 / AVATAR_OVERHANG_SIZE_PX as f32)).round();
            let inner_h = (av_sz - overhang_part - 6.0).max(20.0);
            return container(widget::space::vertical().height(Length::Fixed(inner_h))).width(Length::Fill).into();
        }
        let nb = widget::button::custom(container(glass_shadow_label(app.user_display_name(), 13.0, true)).width(Length::Fill).height(Length::Fill).align_x(if w >= 136.0 { Horizontal::Left } else { Horizontal::Center }).align_y(Vertical::Center))
            .width(Length::Fill).height(Length::Fixed(26.0)).padding(Padding { top: 0.0, right: 8.0, bottom: 4.0, left: 8.0 }).class(sidebar_item_style(p, false)).on_press(Message::OpenUserSettings);
        let wr = if w >= 136.0 { container(nb).width(Length::Fill).height(Length::Fixed(34.0)).padding(Padding { top: 0.0, right: 2.0, bottom: 2.0, left: 68.0 }).align_y(Vertical::Top) }
            else { container(nb).width(Length::Fill).padding(Padding { top: 34.0, right: 2.0, bottom: 2.0, left: 2.0 }) };
        return aero_tooltip(wr, tip, widget::tooltip::Position::Right, p);
    }
    let badge = view_avatar_tile(app, sm.avatar_frame_px, sm.avatar_inner_px, 0.68);
    let inner: Element<'_, Message> = if sm.icon_only { container(badge).width(Length::Fill).padding([2, 0]).align_x(Horizontal::Center).into() }
        else { container(row::with_children(vec![badge, glass_shadow_label(app.user_display_name(), 13.0, true)]).spacing(8).align_y(Vertical::Center)).width(Length::Fill).padding([2, 4]).into() };
    aero_tooltip(mouse_area(inner).interaction(mouse::Interaction::Pointer).on_press(Message::OpenUserSettings), tip, widget::tooltip::Position::Right, p)
}

fn pbtn<'a>(c: Element<'a, Message>, w: f32, cls: ButtonClass, m: Message, tip: &'static str, p: AeroPalette) -> Element<'a, Message> {
    aero_tooltip(widget::button::custom(ui::centered(c)).width(Length::Fixed(w)).height(Length::Fixed(25.0)).padding(0).class(cls).on_press(m), tip, widget::tooltip::Position::Top, p)
}

fn power_rail(app: &AeroStart, p: AeroPalette) -> Element<'_, Message> {
    let (l, foc) = (app.config.power_rail_layout(), (app.nav.column == FocusColumn::PowerRail).then_some(app.nav.power_idx));
    let mut btns: Vec<_> = l.inline_secondary.iter().enumerate().map(|(i, &a)| pbtn(power_action_icon(app, a), 25.0, power_rail_button_style(p, false, foc == Some(i)), power_action_message(a), a.label(), p)).collect();
    let sd = l.inline_secondary.len();
    if !l.has_overflow() {
        btns.push(pbtn(power_action_icon(app, PowerRailAction::PowerOff), 25.0, power_rail_button_style(p, true, foc == Some(sd)), Message::Power(PowerAction::PowerOff), PowerRailAction::PowerOff.label(), p));
    } else {
        let pri = pbtn(power_action_icon(app, PowerRailAction::PowerOff), 25.0, power_split_primary_style(p, foc == Some(sd)), Message::Power(PowerAction::PowerOff), PowerRailAction::PowerOff.label(), p);
        let seam = container(widget::space::vertical().height(Length::Fill)).width(Length::Fixed(1.0)).height(Length::Fixed(25.0)).class(bg_class(Color::from_rgba(1.0, 1.0, 1.0, 0.30)));
        let chev = pbtn(ui::txt("▴", 11.0, Color::WHITE, false), 16.0, power_split_chevron_style(p, foc == Some(sd + 1), app.power_overflow_open), Message::TogglePowerOverflow, "More power options", p);
        btns.push(row::with_children(vec![pri, seam.into(), chev]).spacing(0).align_y(Vertical::Center).into());
    }
    container(row::with_children(btns).spacing(4).align_y(Vertical::Center)).width(Length::Fill).padding([3, 1, 2, 1]).align_x(Horizontal::Center).into()
}
