// SPDX-License-Identifier: GPL-3.0-only
use aero_common::prelude::*;
use aero_common::ui::bg_class;
use cosmic::iced::widget::scrollable::{Direction, Scrollbar, Viewport};
use cosmic::widget::scrollable;
use crate::app::{AeroStart, Message, ScrollPane};
use crate::nav::{CATEGORY_ROW_H, FocusColumn};
use crate::theme::{AeroPalette, category_item_style};

pub fn view_categories(app: &AeroStart, p: AeroPalette, width: f32) -> Element<'_, Message> {
    let sa = app.search_active();
    let mut rows = Vec::with_capacity(app.categories.len() + 2);
    for (i, e) in app.categories.iter().enumerate() {
        if e.separator_before { rows.push(container(ui::hline(p.divider)).width(Length::Fill).padding([3, 8]).into()); }
        let (act, kb) = (!sa && app.active_category == e.id, !sa && app.nav.column == FocusColumn::Categories && app.nav.category_idx == i);
        let mut kids: Vec<Element<'_, Message>> = vec![
            widget::icon::icon(app.icons.category(e.id)).size(16).into(),
            ui::txt1(e.id.label(), 12.0, if sa { p.text_disabled } else { p.text_primary }, act, false),
        ];
        {
            // Subdued chevron: this category sweeps the third column out to the right.
            let base = if sa { p.text_disabled } else { p.text_secondary };
            let chev = Color { a: base.a * if act && !app.drawer_compact_settled() { 0.85 } else { 0.55 }, ..base };
            kids.push(widget::space::horizontal().width(Length::Fill).into());
            kids.push(ui::txt(">", 13.0, chev, false));
        }
        let b = widget::button::custom(ui::vcentered(row::with_children(kids).spacing(8).align_y(Vertical::Center)))
            .width(Length::Fill).height(Length::Fixed(CATEGORY_ROW_H)).padding([4, 8])
            .class(category_item_style(p, act, kb, sa)).on_press_maybe((!sa).then_some(Message::CategorySelected(e.id)));
        rows.push(if !sa && app.config.category_hover { mouse_area(b).on_enter(Message::CategoryHovered(e.id)).on_exit(Message::CategoryHoverLeft(e.id)).into() } else { b.into() });
    }
    let mut list = scrollable(column::with_children(rows).spacing(1).padding(5)).id(app.scroll_id(ScrollPane::Categories))
        .direction(Direction::Vertical(Scrollbar::hidden())).width(Length::Fill).height(Length::Fill);
    if !app.is_surface_resizing() { list = list.on_scroll(|v: Viewport| Message::ScrollChanged(ScrollPane::Categories, v.absolute_offset().y, v.bounds().height)); }
    container(list).width(Length::Fixed(width)).height(Length::Fill).class(bg_class(p.col2_bg)).into()
}
