// SPDX-License-Identifier: GPL-3.0-only
use aero_common::prelude::*;
use aero_common::ui::box_class;
use cosmic::widget::text_input;
use crate::app::{AeroStart, Message};
use crate::config::{SEARCH_WELL_H, SearchPosition};
use crate::theme::{AeroPalette, aero_tooltip, result_row_style, search_input_style};

pub fn view_search_well(app: &AeroStart, p: AeroPalette) -> Element<'_, Message> {
    let (top, has_q) = (app.config.search_position == SearchPosition::Top, !app.search_query.is_empty());
    let keep_active = !app.customizer_open && app.action_menu.is_none() && !app.power_overflow_open;
    let input = text_input("Search apps, files, =calc, ?help", &app.search_query).id(app.search_input_id.clone())
        .on_input(Message::SearchChanged).on_paste(Message::SearchChanged).on_tab(Message::Noop)
        .size(12.0).font(segoe_ui()).padding([2, 6]).style(search_input_style(p));
    let input = if keep_active { input.always_active() } else { input };
    let trail: Element<'_, Message> = if has_q {
        aero_tooltip(widget::button::custom(ui::centered(ui::txt("×", 14.0, p.text_secondary, false))).width(Length::Fixed(22.0)).height(Length::Fixed(22.0)).padding(0).class(result_row_style(p, false)).on_press(Message::ClearSearch), "Clear search", widget::tooltip::Position::Top, p)
    } else {
        container(ui::centered(widget::icon::icon(app.icons.search_glass(p.is_dark)).size(16))).width(Length::Fixed(22.0)).height(Length::Fixed(22.0)).into()
    };
    let sbox = container(row::with_children(vec![container(input).width(Length::Fill).height(Length::Fixed(22.0)).align_y(Vertical::Center).into(), trail]).spacing(0).align_y(Vertical::Center))
        .width(Length::Fill).height(Length::Fixed(26.0)).padding([1, 2])
        .class(box_class(Some(Background::Color(p.input_bg)), if has_q { p.input_border_focus } else { p.input_border_rest }, 1.0, 2.0));
    let (sep, pad) = (ui::hline(p.divider), container(sbox).width(Length::Fill).height(Length::Fixed(SEARCH_WELL_H - 1.0)).padding([8, 10]).align_y(Vertical::Center).into());
    container(column::with_children(if top { vec![pad, sep] } else { vec![sep, pad] }).spacing(0))
        .width(Length::Fill).height(Length::Fixed(SEARCH_WELL_H))
        .class(box_class(Some(Background::Color(p.search_well_bg)), Color::TRANSPARENT, 0.0, if top { [3.0, 3.0, 0.0, 0.0] } else { [0.0, 0.0, 3.0, 3.0] })).into()
}
