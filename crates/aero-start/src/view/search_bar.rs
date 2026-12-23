// SPDX-License-Identifier: GPL-3.0-only

use aero_common::context_menu::segoe_ui;
use cosmic::Element;
use cosmic::iced::alignment::{Horizontal, Vertical};
use cosmic::iced::border::Radius;
use cosmic::iced::widget::canvas;
use cosmic::iced::{Background, Border, Color, Length};
use cosmic::theme::Container as ContainerClass;
use cosmic::widget::{self, column, container, row, text_input};

use crate::app::{AeroStart, Message};
use crate::config::{SEARCH_WELL_H, SearchPosition};
use crate::theme::{
    AeroPalette, SearchGlassIcon, aero_tooltip, result_row_style, search_input_style,
};

pub fn view_search_well(app: &AeroStart, palette: AeroPalette) -> Element<'_, Message> {
    let at_top = app.config.search_position == SearchPosition::Top;
    let has_query = !app.search_query.is_empty();

    // Note: `.on_tab(Message::Noop)` keeps text_input focused (never sets `is_read_only = true`)
    // while `listen_raw` handles Tab completion / column cycling and Enter / Shift+Enter / Ctrl+Enter.
    let input = text_input("Search apps, files, =calc, ?help", &app.search_query)
        .id(app.search_input_id.clone())
        .on_input(Message::SearchChanged)
        .on_paste(Message::SearchChanged)
        .on_tab(Message::Noop)
        .size(12.0)
        .font(segoe_ui())
        .padding([2, 6])
        .style(search_input_style(palette));

    let trailing: Element<'_, Message> = if has_query {
        let clear_btn = widget::button::custom(
            container(
                widget::text::text("×")
                    .size(14.0)
                    .font(segoe_ui())
                    .class(cosmic::theme::Text::Color(palette.text_secondary)),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Horizontal::Center)
            .align_y(Vertical::Center),
        )
        .width(Length::Fixed(22.0))
        .height(Length::Fixed(22.0))
        .padding(0)
        .class(result_row_style(palette, false))
        .on_press(Message::ClearSearch);
        aero_tooltip(
            clear_btn,
            "Clear search",
            widget::tooltip::Position::Top,
            palette,
        )
    } else {
        container(
            canvas(SearchGlassIcon {
                is_dark: palette.is_dark,
            })
            .width(Length::Fixed(16.0))
            .height(Length::Fixed(16.0)),
        )
        .width(Length::Fixed(22.0))
        .height(Length::Fixed(22.0))
        .align_x(Horizontal::Center)
        .align_y(Vertical::Center)
        .into()
    };

    let search_box = container(
        row::with_children(vec![
            container(input)
                .width(Length::Fill)
                .height(Length::Fixed(22.0))
                .align_y(Vertical::Center)
                .into(),
            trailing,
        ])
        .spacing(0)
        .align_y(Vertical::Center),
    )
    .width(Length::Fill)
    .height(Length::Fixed(26.0))
    .padding([1, 2, 1, 2])
    .class(ContainerClass::custom(move |_| container::Style {
        background: Some(Background::Color(palette.input_bg)),
        border: Border {
            color: if has_query {
                palette.input_border_focus
            } else {
                palette.input_border_rest
            },
            width: 1.0,
            radius: Radius::from(2.0),
        },
        ..Default::default()
    }));

    let sep = container(widget::space::horizontal().width(Length::Fill))
        .width(Length::Fill)
        .height(Length::Fixed(1.0))
        .class(ContainerClass::custom(move |_| container::Style {
            background: Some(Background::Color(palette.divider)),
            ..Default::default()
        }));

    let box_pad = container(search_box)
        .width(Length::Fill)
        .height(Length::Fixed(SEARCH_WELL_H - 1.0))
        .padding([8, 10, 8, 10])
        .align_y(Vertical::Center);

    let children = if at_top {
        vec![box_pad.into(), sep.into()]
    } else {
        vec![sep.into(), box_pad.into()]
    };

    container(column::with_children(children).spacing(0))
        .width(Length::Fill)
        .height(Length::Fixed(SEARCH_WELL_H))
        .class(ContainerClass::custom(move |_| container::Style {
            background: Some(Background::Color(palette.search_well_bg)),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: if at_top {
                    Radius::from([3.0, 3.0, 0.0, 0.0])
                } else {
                    Radius::from([0.0, 0.0, 3.0, 3.0])
                },
            },
            ..Default::default()
        }))
        .into()
}
