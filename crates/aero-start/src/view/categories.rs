// SPDX-License-Identifier: GPL-3.0-only

use aero_common::context_menu::{segoe_ui, segoe_ui_semibold};
use cosmic::Element;
use cosmic::iced::alignment::Vertical;
use cosmic::iced::core::text::{Ellipsize, EllipsizeHeightLimit, Wrapping};
use cosmic::iced::widget::scrollable::{Direction, Scrollbar, Viewport};
use cosmic::iced::{Background, Length};
use cosmic::theme::Container as ContainerClass;
use cosmic::widget::{self, column, container, mouse_area, row, scrollable};

use crate::app::{AeroStart, Message, ScrollPane};
use crate::nav::{CATEGORY_ROW_H, FocusColumn};
use crate::theme::{AeroPalette, category_item_style};

/// Centers a row's content vertically inside its button. libcosmic's custom button
/// lays content out at the top padding (top-aligned), so rows taller than their content
/// leave the icon/label sitting high inside the selection/hover container.
fn center_in_row<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_y(Vertical::Center)
        .into()
}

pub fn view_categories(
    app: &AeroStart,
    palette: AeroPalette,
    width: f32,
) -> Element<'_, Message> {
    let search_active = app.search_active();
    let mut rows: Vec<Element<'_, Message>> = Vec::with_capacity(app.categories.len() + 2);

    for (idx, entry) in app.categories.iter().enumerate() {
        if entry.separator_before {
            rows.push(
                container(
                    container(widget::space::horizontal().width(Length::Fill))
                        .width(Length::Fill)
                        .height(Length::Fixed(1.0))
                        .class(ContainerClass::custom(move |_| container::Style {
                            background: Some(Background::Color(palette.divider)),
                            ..Default::default()
                        })),
                )
                .width(Length::Fill)
                .padding([3, 8])
                .into(),
            );
        }

        let is_active = !search_active && app.active_category == entry.id;
        let kb_focused = !search_active
            && app.nav.column == FocusColumn::Categories
            && app.nav.category_idx == idx;

        let icon = widget::icon::from_name(entry.id.icon_name())
            .size(16)
            .icon();

        let text_color = if search_active {
            palette.text_disabled
        } else {
            palette.text_primary
        };

        let label = widget::text::text(entry.id.label())
            .size(12.0)
            .font(if is_active {
                segoe_ui_semibold()
            } else {
                segoe_ui()
            })
            .wrapping(Wrapping::None)
            .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)))
            .class(cosmic::theme::Text::Color(text_color));

        let btn = widget::button::custom(center_in_row(
            row::with_children(vec![icon.into(), label.into()])
                .spacing(8)
                .align_y(Vertical::Center),
        ))
        .width(Length::Fill)
        .height(Length::Fixed(CATEGORY_ROW_H))
        .padding([4, 8])
        .class(category_item_style(
            palette,
            is_active,
            kb_focused,
            search_active,
        ))
        .on_press_maybe((!search_active).then_some(Message::CategorySelected(entry.id)));

        let row_elem: Element<'_, Message> = if !search_active && app.config.category_hover {
            mouse_area(btn)
                .on_enter(Message::CategoryHovered(entry.id))
                .into()
        } else {
            btn.into()
        };

        rows.push(row_elem);
    }

    let list = scrollable(
        column::with_children(rows)
            .spacing(1)
            .padding([5, 5, 5, 5]),
    )
    .id(app.categories_scroll_id.clone())
    .direction(Direction::Vertical(Scrollbar::hidden()))
    .on_scroll(|vp: Viewport| {
        Message::ScrollChanged(
            ScrollPane::Categories,
            vp.absolute_offset().y,
            vp.bounds().height,
        )
    })
    .width(Length::Fill)
    .height(Length::Fill);

    container(list)
        .width(Length::Fixed(width))
        .height(Length::Fill)
        .class(ContainerClass::custom(move |_| container::Style {
            background: Some(Background::Color(palette.col2_bg)),
            ..Default::default()
        }))
        .into()
}
