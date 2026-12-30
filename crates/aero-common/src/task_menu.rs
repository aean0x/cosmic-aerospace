// SPDX-License-Identifier: GPL-3.0-only
//! Stock `cosmic-app-list` right-click menu structure for the Aero taskbar.

use std::rc::Rc;

use cosmic::iced::advanced::text::{Ellipsize, EllipsizeHeightLimit};
use cosmic::iced::{Alignment, Background, Color, Length, Limits};
use cosmic::theme::{self, Button, Svg};
use cosmic::widget::{
    self, button, container, divider, icon, menu::menu_column::MenuColumn, row, svg, text,
};
use cosmic::Element;

use crate::ui;

pub const TASK_MENU_WIDTH: f32 = 300.0;
const MENU_CARD_PAD: f32 = 4.0;
const DIVIDER_HEIGHT: f32 = 1.0;

#[derive(Debug, Clone)]
pub struct TaskMenuEntry<M> {
    pub label: String,
    pub message: Option<M>,
    pub checked: bool,
}

impl<M> TaskMenuEntry<M> {
    pub fn new(label: impl Into<String>, message: M) -> Self {
        Self { label: label.into(), message: Some(message), checked: false }
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        if !enabled {
            self.message = None;
        }
        self
    }
}

#[derive(Debug, Clone)]
pub struct TaskMenu<M> {
    pub launch: Vec<TaskMenuEntry<M>>,
    pub windows: Vec<TaskMenuEntry<M>>,
    pub window_actions: Vec<TaskMenuEntry<M>>,
    pub pin: Option<TaskMenuEntry<M>>,
    pub quit: Option<TaskMenuEntry<M>>,
}

impl<M> Default for TaskMenu<M> {
    fn default() -> Self {
        Self { launch: Vec::new(), windows: Vec::new(), window_actions: Vec::new(), pin: None, quit: None }
    }
}

fn row_height() -> f32 {
    20.0 + 2.0 * theme::spacing().space_xxs as f32
}

fn layout_counts<M>(menu: &TaskMenu<M>) -> (usize, usize) {
    let mut rows = 0;
    let mut dividers = 0;
    if !menu.launch.is_empty() {
        rows += menu.launch.len();
        dividers += 1;
    }
    if !menu.windows.is_empty() {
        rows += menu.windows.len();
        dividers += 1;
    }
    if !menu.window_actions.is_empty() {
        rows += menu.window_actions.len();
        dividers += 1;
    }
    if menu.pin.is_some() {
        rows += 1;
    }
    if menu.quit.is_some() {
        rows += 1;
        if !menu.windows.is_empty() {
            dividers += 1;
        }
    }
    (rows, dividers)
}

impl<M> TaskMenu<M> {
    pub fn height(&self) -> f32 {
        let (rows, dividers) = layout_counts(self);
        rows as f32 * row_height() + dividers as f32 * DIVIDER_HEIGHT + 2.0 * MENU_CARD_PAD
    }
}

fn menu_button<M: Clone + 'static>(entry: TaskMenuEntry<M>) -> Element<'static, M> {
    let spacing = theme::spacing();
    let body = text::body(entry.label).ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)));
    let content: Element<'static, M> = if entry.checked {
        let svg_accent = Rc::new(|theme: &cosmic::Theme| {
            let color = theme.cosmic().accent_color().into();
            svg::Style { color: Some(color) }
        });
        row::with_children(vec![
            icon::icon(icon::from_name("checkbox-checked-symbolic").into())
                .size(16)
                .class(Svg::Custom(svg_accent))
                .into(),
            body.into(),
        ])
        .spacing(8)
        .into()
    } else {
        body.into()
    };
    let button = button::custom(content)
        .height(20 + 2 * spacing.space_xxs)
        .class(Button::MenuItem)
        .padding([spacing.space_xxs, spacing.space_s])
        .width(Length::Fill);
    match entry.message {
        Some(message) => button.on_press(message).into(),
        None => button.into(),
    }
}

impl<M: Clone + 'static> TaskMenu<M> {
    pub fn view(self, id: widget::Id, width: f32) -> Element<'static, M> {
        let height = self.height();
        let has_windows = !self.windows.is_empty();
        let mut content = MenuColumn::with_capacity(8).align_x(Alignment::Center);
        let push_entries = |mut column: MenuColumn<'static, M>, entries: Vec<TaskMenuEntry<M>>| {
            for entry in entries {
                column = column.push(menu_button(entry));
            }
            column
        };
        if !self.launch.is_empty() {
            content = push_entries(content, self.launch);
            content = content.push(divider::horizontal::light());
        }
        if !self.windows.is_empty() {
            content = push_entries(content, self.windows);
            content = content.push(divider::horizontal::light());
        }
        if !self.window_actions.is_empty() {
            content = push_entries(content, self.window_actions);
            content = content.push(divider::horizontal::light());
        }
        if let Some(pin) = self.pin {
            content = content.push(menu_button(pin));
        }
        if let Some(quit) = self.quit {
            if has_windows {
                content = content.push(divider::horizontal::light());
            }
            content = content.push(menu_button(quit));
        }
        let card = container(content)
            .width(Length::Fill)
            .padding(MENU_CARD_PAD)
            .class(ui::box_class(
                Some(Background::Color(Color::WHITE)),
                Color::from_rgb8(75, 100, 120),
                1.0,
                4.0,
            ));
        widget::autosize::autosize(card, id)
            .limits(
                Limits::NONE
                    .min_width(width)
                    .max_width(width)
                    .min_height(height)
                    .max_height(height),
            )
            .into()
    }
}
