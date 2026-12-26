// SPDX-License-Identifier: GPL-3.0-only
pub mod categories;
pub mod results;
pub mod search_bar;
pub mod settings;
pub mod sidebar;

use aero_common::color::aero_palette;
use aero_common::prelude::*;
use aero_common::ui::{bg_class, box_class, vgrad};
use cosmic::iced::ContentFit;
use cosmic::iced::widget::scrollable::{Direction, Scrollbar, Viewport};
use cosmic::widget::scrollable;
use crate::app::{ActionMenu, AeroStart, Message, ScrollPane};
use crate::avatar::{AVATAR_OVERHANG_PX, AVATAR_OVERHANG_SIZE_PX};
use crate::config::{COLUMN_DIVIDER_W, PowerRailAction, SIDEBAR_DIVIDER_W, SearchPosition};
use crate::orb_bleed::BleedAnchor;
use crate::power::PowerAction;
use crate::theme::{AeroPalette, corner_glow_opacity, cosmic_menu_card_style, result_row_style, rgb8, theme_divider_hline};

pub(crate) fn power_action_icon<'a>(app: &AeroStart, a: PowerRailAction) -> Element<'a, Message> {
    widget::icon::icon(app.icons.power(a)).size(15).into()
}
pub(crate) fn pane_scroll<'a>(app: &AeroStart, pane: ScrollPane, bar: Scrollbar, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    let mut sc = scrollable(content).id(app.scroll_id(pane)).direction(Direction::Vertical(bar)).width(Length::Fill).height(Length::Fill);
    if !app.is_surface_resizing() { sc = sc.on_scroll(move |v: Viewport| Message::ScrollChanged(pane, v.absolute_offset().y, v.bounds().height)); }
    sc.into()
}
pub(crate) fn power_action_message(a: PowerRailAction) -> Message {
    match a {
        PowerRailAction::Lock => Message::Power(PowerAction::Lock), PowerRailAction::Suspend => Message::Power(PowerAction::Suspend),
        PowerRailAction::Reboot => Message::Power(PowerAction::Reboot), PowerRailAction::LogOff => Message::Power(PowerAction::LogOff),
        PowerRailAction::PowerOff => Message::Power(PowerAction::PowerOff), PowerRailAction::Settings => Message::ToggleCustomizer,
    }
}
pub(crate) fn view_avatar_tile(app: &AeroStart, frame_sz: f32, inner_sz: f32, fb_ratio: f32) -> Element<'_, Message> {
    let inner: Element<'_, Message> = if let Some(av) = &app.avatar.avatar {
        image(av.clone()).width(Length::Fixed(inner_sz)).height(Length::Fixed(inner_sz)).content_fit(ContentFit::Cover).into()
    } else {
        container(widget::icon::icon(app.icons.default_avatar.clone()).size((inner_sz * fb_ratio).round() as u16))
            .width(Length::Fixed(inner_sz)).height(Length::Fixed(inner_sz)).align_x(Horizontal::Center).align_y(Vertical::Center)
            .class(box_class(Some(Background::Color(rgb8(aero_palette::LIST_HOVER_FILL_RGB))), Color::from_rgba(1.0, 1.0, 1.0, 0.7), 1.0, 3.0)).into()
    };
    let mut ls: Vec<Element<'_, Message>> = vec![container(inner).width(Length::Fixed(frame_sz)).height(Length::Fixed(frame_sz)).align_x(Horizontal::Center).align_y(Vertical::Center).into()];
    if let Some(f) = &app.avatar.frame { ls.push(image(f.clone()).width(Length::Fixed(frame_sz)).height(Length::Fixed(frame_sz)).into()); }
    stack(ls).width(Length::Fixed(frame_sz)).height(Length::Fixed(frame_sz)).into()
}

pub fn view_start_menu(app: &AeroStart) -> Element<'_, Message> {
    let (g, pal) = (app.view_geometry(), AeroPalette::resolve(app.is_dark, app.follow_cosmic_accent.then_some(app.system_accent_rgb)));
    // `fw` is the full 3-column layout width; `mw` is the visible glass width, which is narrower
    // while the collapsible third column is hidden or sweeping. The layout itself never reflows.
    let (fw, mgh, th) = (g.width as f32, g.main_glass_h as f32, g.total_h as f32);
    let mw = (app.visible_menu_width() as f32).min(fw);
    let main_body: Element<'_, Message> = if app.customizer_open {
        let fixed_settings = container(settings::view_settings(app, pal, mgh)).width(Length::Fixed((fw - 16.0).max(1.0))).height(Length::Fill);
        container(fixed_settings).width(Length::Fill).height(Length::Fill).clip(true).align_x(Horizontal::Left).into()
    } else {
        let dhot = app.divider_hovered || app.is_dragging_sidebar();
        let sdiv = mouse_area(
            container(container(widget::space::vertical().height(Length::Fill)).width(Length::Fixed(if dhot { 2.0 } else { 1.0 })).height(Length::Fill)
                .class(box_class(Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, if dhot { 0.56 } else { 0.12 }))), Color::TRANSPARENT, 0.0, 1.0)))
                .width(Length::Fixed(SIDEBAR_DIVIDER_W)).height(Length::Fill).padding([10, 0]).align_x(Horizontal::Center),
        ).interaction(mouse::Interaction::ResizingHorizontally).on_press(Message::StartSidebarResize).on_enter(Message::DividerHover(true)).on_exit(Message::DividerHover(false));
        let cols: Element<'_, Message> = if app.search_active() {
            let fixed_search = container(results::view_results(app, pal)).width(Length::Fixed(g.results_w)).height(Length::Fill);
            container(fixed_search).width(Length::Fill).height(Length::Fill).clip(true).align_x(Horizontal::Left).into()
        } else {
            // When the 3rd column is fully collapsed, render an empty placeholder inside the
            // same fixed-width container so iced's Tree::diff stays invariant (preserving search
            // focus) without building, laying out, or CPU-rasterizing 20+ hidden app rows.
            let third_col: Element<'_, Message> = if app.third_column_visible() {
                results::view_results(app, pal)
            } else {
                widget::space::horizontal().width(Length::Fill).height(Length::Fill).into()
            };
            let full_cols = row::with_children(vec![
                categories::view_categories(app, pal, g.categories_w),
                ui::vline(pal.divider),
                container(third_col).width(Length::Fixed(g.results_w)).height(Length::Fill).into(),
            ]).spacing(0).width(Length::Fixed(g.categories_w + COLUMN_DIVIDER_W + g.results_w)).height(Length::Fill);
            container(full_cols).width(Length::Fill).height(Length::Fill).clip(true).align_x(Horizontal::Left).into()
        };
        let sw = search_bar::view_search_well(app, pal);
        let rkids = if app.config.search_position == SearchPosition::Top { vec![sw, cols] } else { vec![cols, sw] };
        let rcard = container(container(column::with_children(rkids).spacing(0).width(Length::Fill).height(Length::Fill)).width(Length::Fill).height(Length::Fill).padding(1)
            .class(box_class(Some(Background::Color(pal.col3_bg)), pal.card_dark_border, 1.0, 4.0))).width(Length::Fill).height(Length::Fill).padding(1)
            .class(box_class(None, pal.card_white_halo, 1.0, 5.0));
        row::with_children(vec![sidebar::view_sidebar(app, pal, g.sidebar_w), sdiv.into(), rcard.into()]).spacing(0).width(Length::Fill).height(Length::Fill).into()
    };

    // Keep corner glow sprites at stable dimensions during sweep/resize so tiny_skia avoids per-frame CPU bilinear rescaling.
    let (ga, gw, gh) = (corner_glow_opacity(pal.is_dark), app.corner_glow.tex_w.min(194.0), app.corner_glow.tex_h.min(175.0));
    let gimg = |h: &image::Handle| image(h.clone()).width(Length::Fixed(gw)).height(Length::Fixed(gh)).content_fit(ContentFit::Fill).opacity(ga).into();
    // Stable ancestor container across compact, sweeping, and expanded states so iced's Tree::diff
    // never resets text_input focus or scrollable state during animations.
    let body_el: Element<'_, Message> = container(main_body).width(Length::Fill).height(Length::Fill).padding(7).into();
    let gc = stack(vec![
        container(row::with_children(vec![gimg(&app.corner_glow.top_left), widget::space::horizontal().width(Length::Fill).into(), gimg(&app.corner_glow.top_right)]).width(Length::Fill).height(Length::Fixed(gh)))
            .width(Length::Fill).height(Length::Fill).align_y(Vertical::Top).into(),
        body_el,
    ]).width(Length::Fill).height(Length::Fill);
    let gbg = vgrad(&pal.glass_stops.map(|(o, c)| (o, Color::from_rgba(c[0], c[1], c[2], c[3]))));
    let glass = container(container(gc).width(Length::Fill).height(Length::Fill).padding(0).class(box_class(Some(gbg), Color::from_rgba(1.0, 1.0, 1.0, 0.45), 1.0, [7.0, 7.0, 0.0, 0.0])))
        .width(Length::Fixed(mw)).height(Length::Fixed(mgh)).padding([1, 1, 0, 1]).class(box_class(None, Color::from_rgba(0.0, 0.0, 0.0, 0.62), 1.0, [8.0, 8.0, 0.0, 0.0]));

    let mut layers: Vec<Element<'_, Message>> = vec![container(glass).width(Length::Fixed(mw)).height(Length::Fixed(th)).padding(Padding::new(0.0).top(g.overhang_px as f32)).into()];
    if app.config.avatar_overhang && !app.customizer_open {
        let av_sz = (AVATAR_OVERHANG_SIZE_PX as f32).min(g.sidebar_w.max(40.0));
        let av_l = if g.sidebar_w >= 136.0 { 10.0 } else { (8.0 + (g.sidebar_w - av_sz) * 0.5).max(8.0) };
        let av_top = (g.overhang_px as f32 - (av_sz * (AVATAR_OVERHANG_PX as f32 / AVATAR_OVERHANG_SIZE_PX as f32)).round()).max(0.0);
        let tile = container(mouse_area(view_avatar_tile(app, av_sz, (av_sz * 0.8125).round(), 0.72)).interaction(mouse::Interaction::Pointer).on_press(Message::OpenUserSettings))
            .width(Length::Fixed(av_sz)).height(Length::Fixed(av_sz));
        layers.push(container(tile).width(Length::Fixed(mw)).height(Length::Fixed(th)).align_x(Horizontal::Left).align_y(Vertical::Top).padding(Padding { top: av_top, right: 0.0, bottom: 0.0, left: av_l }).into());
    }
    if app.can_resize_height() {
        let ghot = app.corner_grip_hovered || app.is_dragging_popup();
        let grip = mouse_area(container(ui::txt(if ghot { "↕" } else { "" }, 11.0, Color::from_rgba(1.0, 1.0, 1.0, 0.85), false))
            .width(Length::Fixed(24.0)).height(Length::Fixed(24.0)).align_x(Horizontal::Right).align_y(Vertical::Top).padding([2, 4, 0, 0])
            .class(box_class(Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, if ghot { 0.16 } else { 0.0 }))), if ghot { Color::from_rgba(1.0, 1.0, 1.0, 0.45) } else { Color::TRANSPARENT }, if ghot { 1.0 } else { 0.0 }, [0.0, 7.0, 0.0, 4.0])))
            .interaction(mouse::Interaction::ResizingVertically).on_press(Message::StartPopupResize).on_enter(Message::CornerGripHover(true)).on_exit(Message::CornerGripHover(false));
        layers.push(container(grip).width(Length::Fixed(mw)).height(Length::Fixed(th)).align_x(Horizontal::Right).align_y(Vertical::Top).padding(Padding::new(0.0).top(g.overhang_px as f32)).into());
    }

    if app.power_overflow_open && !app.customizer_open {
        let l = app.config.power_rail_layout();
        if l.has_overflow() { layers.push(view_power_overflow(app, &l.overflow, app.power_overflow_selected, pal, mw, th)); }
    }
    if app.context_popup.is_none() && let Some(m) = &app.action_menu { layers.push(view_action_overlay(m, pal, mw, th)); }
    let (pm, ba) = (PanelMetrics::for_height(app.panel_height), app.bleed_anchor());
    if ba != BleedAnchor::None && let Some(be) = app.orb.view_bleed_overlay(&pm) {
        let hit = mouse_area(be).on_press(Message::ToggleMenu).on_enter(Message::OrbHover(true)).on_exit(Message::OrbHover(false));
        layers.push(container(hit).width(Length::Fixed(mw)).height(Length::Fixed(th)).align_x(Horizontal::Left).align_y(if ba == BleedAnchor::Top { Vertical::Top } else { Vertical::Bottom }).into());
    }
    let root: Element<'_, Message> = container(stack(layers).width(Length::Fixed(mw)).height(Length::Fixed(th)))
        .width(Length::Fixed(mw)).height(Length::Fixed(th)).padding(0).into();
    // Always fill the fixed-size popup surface with transparent click-to-dismiss backdrops above and
    // to the right of the visible menu so we never need xdg_popup.reposition or swap root wrappers.
    let v_backdrop: Element<'_, Message> = mouse_area(widget::space::horizontal().width(Length::Fill).height(Length::Fill))
        .on_press(Message::ClosePopupOutside).into();
    let r_backdrop: Element<'_, Message> = mouse_area(widget::space::horizontal().width(Length::Fill).height(Length::Fixed(th)))
        .on_press(Message::ClosePopupOutside).into();
    let menu_band: Element<'_, Message> = row::with_children(vec![root, r_backdrop]).spacing(0).width(Length::Fill).height(Length::Fixed(th)).into();
    let canvas: Element<'_, Message> = if ba == BleedAnchor::Top {
        column::with_children(vec![menu_band, v_backdrop]).spacing(0).width(Length::Fill).height(Length::Fill).into()
    } else {
        column::with_children(vec![v_backdrop, menu_band]).spacing(0).width(Length::Fill).height(Length::Fill).into()
    };
    let ma = mouse_area(canvas);
    if app.is_dragging_popup() {
        ma.interaction(mouse::Interaction::ResizingVertically).into()
    } else if app.is_dragging_sidebar() {
        ma.interaction(mouse::Interaction::ResizingHorizontally).into()
    } else {
        ma.into()
    }
}

fn view_power_overflow<'a>(app: &AeroStart, acts: &[PowerRailAction], sel: usize, p: AeroPalette, mw: f32, th: f32) -> Element<'a, Message> {
    let rows: Vec<Element<'a, Message>> = acts.iter().enumerate().map(|(i, &a)| {
        widget::button::custom(row::with_children(vec![power_action_icon(app, a), ui::txt(a.label(), 12.0, p.text_primary, false)]).spacing(8).align_y(Vertical::Center))
            .width(Length::Fill).padding([6, 10]).class(result_row_style(p, i == sel)).on_press(power_action_message(a)).into()
    }).collect();
    let card = container(column::with_children(rows).spacing(1)).width(Length::Fixed(164.0)).padding(4).class(cosmic_menu_card_style(Some(12.0)));
    let bg = mouse_area(container(widget::space::horizontal().width(Length::Fill)).width(Length::Fixed(mw)).height(Length::Fixed(th)).class(bg_class(Color::TRANSPARENT))).on_press(Message::ClosePowerOverflow).on_right_press(Message::ClosePowerOverflow);
    stack(vec![bg.into(), container(card).width(Length::Fixed(mw)).height(Length::Fixed(th)).align_x(Horizontal::Left).align_y(Vertical::Bottom).padding(Padding::new(0.0).bottom(42.0).left(10.0)).into()]).width(Length::Fixed(mw)).height(Length::Fixed(th)).into()
}

fn action_menu_rows<'a>(m: &'a ActionMenu, p: AeroPalette, popup: bool) -> Vec<Element<'a, Message>> {
    let mut rows = Vec::with_capacity(m.items.len() + 2);
    if !m.title.is_empty() {
        rows.push(container(ui::txt(&m.title, if popup { 11.0 } else { 11.5 }, if popup { p.text_secondary } else { p.heading }, true)).width(Length::Fill).padding([4, 10]).into());
        rows.push(theme_divider_hline());
    }
    for (i, it) in m.items.iter().enumerate() {
        let mut b = widget::button::custom(ui::txt(&it.label, 12.0, p.text_primary, false)).width(Length::Fill).padding(if popup { [4, 10] } else { [6, 10] }).class(result_row_style(p, i == m.selected)).on_press(Message::ExecuteActionMenuItem(i));
        if popup { b = b.height(Length::Fixed(28.0)); }
        rows.push(b.into());
    }
    rows
}

fn view_action_overlay<'a>(m: &'a ActionMenu, p: AeroPalette, mw: f32, th: f32) -> Element<'a, Message> {
    let card = container(column::with_children(action_menu_rows(m, p, false)).spacing(1)).width(Length::Fixed(240.0)).padding(4).class(cosmic_menu_card_style(Some(14.0)));
    let bg = mouse_area(container(widget::space::horizontal().width(Length::Fill)).width(Length::Fixed(mw)).height(Length::Fixed(th)).class(bg_class(Color::from_rgba(0.0, 0.0, 0.0, 0.14)))).on_press(Message::CloseActionMenu).on_right_press(Message::CloseActionMenu);
    stack(vec![bg.into(), container(card).width(Length::Fixed(mw)).height(Length::Fixed(th)).align_x(Horizontal::Center).align_y(Vertical::Center).into()]).width(Length::Fixed(mw)).height(Length::Fixed(th)).into()
}

pub fn view_context_menu_popup(app: &AeroStart) -> Element<'_, Message> {
    let p = AeroPalette::resolve(app.is_dark, app.follow_cosmic_accent.then_some(app.system_accent_rgb));
    let Some(m) = &app.action_menu else { return container(widget::space::horizontal().width(Length::Fixed(1.0))).width(Length::Fixed(1.0)).height(Length::Fixed(1.0)).into() };
    container(column::with_children(action_menu_rows(m, p, true)).spacing(1)).width(Length::Fill).height(Length::Fill).padding(4).class(cosmic_menu_card_style(None)).into()
}
