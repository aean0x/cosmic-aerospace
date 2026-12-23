// SPDX-License-Identifier: GPL-3.0-only

use aero_common::color::aero_palette;
use aero_common::context_menu::segoe_ui;
use cosmic::Element;
use cosmic::iced::alignment::{Horizontal, Vertical};
use cosmic::iced::border::Radius;
use cosmic::iced::mouse;
use cosmic::iced::widget::scrollable::{Direction, Scrollbar, Viewport};
use cosmic::iced::widget::{image, stack};
use cosmic::iced::{Background, Border, Color, ContentFit, Length, Padding};
use cosmic::theme::Container as ContainerClass;
use cosmic::widget::{self, column, container, mouse_area, row, scrollable};
use pop_launcher::GpuPreference;

use crate::app::{AeroStart, Message, ScrollPane};
use crate::config::{PowerRailAction, SidebarMetrics};
use crate::nav::FocusColumn;
use crate::power::PowerAction;
use crate::theme::{
    AeroPalette, COGWHEEL_SVG, aero_tooltip, glass_etched_separator, glass_shadow_label,
    power_rail_button_style, power_split_chevron_style, power_split_primary_style, rgb8,
    sidebar_item_style,
};

pub fn view_sidebar(app: &AeroStart, palette: AeroPalette, width: f32) -> Element<'_, Message> {
    let sm = app.config.sidebar_metrics();
    let header = view_user_header(app, sm, palette, width);

    let mut scroll_items: Vec<Element<'_, Message>> = Vec::new();
    let places_len = app.places.len();

    for (idx, place) in app.places.iter().enumerate() {
        let selected = app.nav.column == FocusColumn::Sidebar && app.nav.sidebar_idx == idx;
        let icon = widget::icon::from_name(place.icon_name)
            .size(sm.place_icon_px)
            .icon();
        let tip = format!("{} — {}", place.label, place.path.to_string_lossy());

        let content: Element<'_, Message> = if sm.icon_only {
            container(icon)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Horizontal::Center)
                .align_y(Vertical::Center)
                .into()
        } else {
            row::with_children(vec![
                icon.into(),
                glass_shadow_label(place.label.clone(), 12.0, false),
            ])
            .spacing(8)
            .align_y(Vertical::Center)
            .into()
        };

        let btn = widget::button::custom(center_in_row(content))
            .width(Length::Fill)
            .height(Length::Fixed(sm.row_height_px))
            .padding(if sm.icon_only { [3, 2] } else { [4, 8] })
            .class(sidebar_item_style(palette, selected))
            .on_press(Message::OpenPlace(place.path.clone()));

        let interactive = mouse_area(btn).on_right_press(Message::OpenPlaceContext(place.path.clone()));
        scroll_items.push(aero_tooltip(
            interactive,
            tip,
            widget::tooltip::Position::Right,
            palette,
        ));
    }

    let resolved_favs = app.resolved_favorites();

    if !app.places.is_empty() && !resolved_favs.is_empty() {
        scroll_items.push(
            container(glass_etched_separator())
                .width(Length::Fill)
                .padding([4, 4])
                .into(),
        );
    }

    for (pos, (fav_cfg_idx, item)) in resolved_favs.iter().enumerate() {
        let sidebar_idx = places_len + pos;
        let selected =
            app.nav.column == FocusColumn::Sidebar && app.nav.sidebar_idx == sidebar_idx;
        let icon = widget::icon::icon(item.icon_handle.clone()).size(sm.fav_icon_px);
        let desc = item.description();
        let tip = if sm.icon_only {
            if desc.is_empty() {
                item.name.clone()
            } else {
                format!("{}\n{desc}", item.name)
            }
        } else if desc.is_empty() {
            item.name.clone()
        } else {
            desc.to_string()
        };

        let content: Element<'_, Message> = if sm.icon_only {
            container(icon)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Horizontal::Center)
                .align_y(Vertical::Center)
                .into()
        } else {
            row::with_children(vec![
                icon.into(),
                glass_shadow_label(item.name.clone(), 12.0, false),
            ])
            .spacing(8)
            .align_y(Vertical::Center)
            .into()
        };

        let btn = widget::button::custom(center_in_row(content))
            .width(Length::Fill)
            .height(Length::Fixed(sm.row_height_px))
            .padding(if sm.icon_only { [3, 2] } else { [3, 8] })
            .class(sidebar_item_style(palette, selected))
            .on_press(Message::LaunchCatalogApp {
                id: item.id.clone(),
                gpu: GpuPreference::Default,
                action: None,
            });

        let interactive = mouse_area(btn).on_right_press(Message::OpenFavoriteContext(
            *fav_cfg_idx,
            item.id.clone(),
        ));
        scroll_items.push(aero_tooltip(
            interactive,
            tip,
            widget::tooltip::Position::Right,
            palette,
        ));
    }

    let middle_scroll = scrollable(
        column::with_children(scroll_items)
            .spacing(2)
            .padding([2, 2, 4, 2]),
    )
    .id(app.sidebar_scroll_id.clone())
    .direction(Direction::Vertical(Scrollbar::hidden()))
    .on_scroll(|vp: Viewport| {
        Message::ScrollChanged(
            ScrollPane::Sidebar,
            vp.absolute_offset().y,
            vp.bounds().height,
        )
    })
    .width(Length::Fill)
    .height(Length::Fill);

    let power_rail = view_power_rail(app, palette);

    container(
        column::with_children(vec![
            header,
            container(glass_etched_separator())
                .width(Length::Fill)
                .padding([4, 4])
                .into(),
            middle_scroll.into(),
            power_rail,
        ])
        .spacing(2)
        .height(Length::Fill),
    )
    .width(Length::Fixed(width))
    .height(Length::Fill)
    .padding(Padding::from([2.0, 2.0]))
    .into()
}

/// Centers a sidebar row's content vertically inside its button (custom buttons top-align).
fn center_in_row<'a>(content: Element<'a, Message>) -> Element<'a, Message> {
    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_y(Vertical::Center)
        .into()
}

fn view_user_header(
    app: &AeroStart,
    sm: SidebarMetrics,
    palette: AeroPalette,
    width: f32,
) -> Element<'_, Message> {
    let tip = format!("{} — Account Settings", app.user_display_name());

    if app.config.avatar_overhang {
        if sm.icon_only {
            return container(widget::space::vertical().height(Length::Fixed(34.0)))
                .width(Length::Fill)
                .into();
        }
        let name_btn = widget::button::custom(
            container(glass_shadow_label(app.user_display_name(), 13.0, true))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(if width >= 136.0 {
                    Horizontal::Left
                } else {
                    Horizontal::Center
                })
                .align_y(Vertical::Center),
        )
        .width(Length::Fill)
        .height(Length::Fixed(30.0))
        .padding([3, 8])
        .class(sidebar_item_style(palette, false))
        .on_press(Message::OpenUserSettings);

        let wrapped = if width >= 136.0 {
            // Protruding avatar sits at top-left (x = 10..74); align highlightable username
            // button flush to the top of the menu border beside it to free vertical column space.
            container(name_btn)
                .width(Length::Fill)
                .height(Length::Fixed(34.0))
                .padding(Padding {
                    top: 0.0,
                    right: 2.0,
                    bottom: 2.0,
                    left: 68.0,
                })
                .align_y(Vertical::Top)
        } else {
            container(name_btn)
                .width(Length::Fill)
                .padding(Padding {
                    top: 34.0,
                    right: 2.0,
                    bottom: 2.0,
                    left: 2.0,
                })
        };
        return aero_tooltip(wrapped, tip, widget::tooltip::Position::Right, palette);
    }

    let frame_sz = sm.avatar_frame_px;
    let inner_sz = sm.avatar_inner_px;
    let mut layers: Vec<Element<'_, Message>> = Vec::new();
    if let Some(avatar) = &app.avatar.avatar {
        layers.push(
            container(
                image(avatar.clone())
                    .width(Length::Fixed(inner_sz))
                    .height(Length::Fixed(inner_sz))
                    .content_fit(ContentFit::Cover),
            )
            .width(Length::Fixed(frame_sz))
            .height(Length::Fixed(frame_sz))
            .align_x(Horizontal::Center)
            .align_y(Vertical::Center)
            .into(),
        );
    } else {
        layers.push(
            container(
                container(
                    widget::icon::from_name("avatar-default-symbolic")
                        .size((inner_sz * 0.68).round() as u16)
                        .icon(),
                )
                .width(Length::Fixed(inner_sz))
                .height(Length::Fixed(inner_sz))
                .align_x(Horizontal::Center)
                .align_y(Vertical::Center)
                .class(ContainerClass::custom(|_| container::Style {
                    background: Some(Background::Color(rgb8(aero_palette::LIST_HOVER_FILL_RGB))),
                    border: Border {
                        color: Color::from_rgba(1.0, 1.0, 1.0, 0.7),
                        width: 1.0,
                        radius: Radius::from(3.0),
                    },
                    ..Default::default()
                })),
            )
            .width(Length::Fixed(frame_sz))
            .height(Length::Fixed(frame_sz))
            .align_x(Horizontal::Center)
            .align_y(Vertical::Center)
            .into(),
        );
    }
    if let Some(frame) = &app.avatar.frame {
        layers.push(
            image(frame.clone())
                .width(Length::Fixed(frame_sz))
                .height(Length::Fixed(frame_sz))
                .into(),
        );
    }

    let badge = stack(layers)
        .width(Length::Fixed(frame_sz))
        .height(Length::Fixed(frame_sz));

    let inner: Element<'_, Message> = if sm.icon_only {
        container(badge)
            .width(Length::Fill)
            .padding([2, 0, 2, 0])
            .align_x(Horizontal::Center)
            .into()
    } else {
        container(
            row::with_children(vec![
                badge.into(),
                glass_shadow_label(app.user_display_name(), 13.0, true),
            ])
            .spacing(8)
            .align_y(Vertical::Center),
        )
        .width(Length::Fill)
        .padding([2, 4, 2, 4])
        .into()
    };

    let clickable = mouse_area(inner)
        .interaction(mouse::Interaction::Pointer)
        .on_press(Message::OpenUserSettings);

    aero_tooltip(clickable, tip, widget::tooltip::Position::Right, palette)
}

fn power_action_icon(action: PowerRailAction) -> Element<'static, Message> {
    if action == PowerRailAction::Settings {
        widget::icon::icon(widget::icon::from_svg_bytes(COGWHEEL_SVG).symbolic(false))
            .size(15)
            .into()
    } else {
        widget::icon::from_name(action.icon_name())
            .size(15)
            .icon()
            .into()
    }
}

fn power_action_message(action: PowerRailAction) -> Message {
    match action {
        PowerRailAction::Lock => Message::Power(PowerAction::Lock),
        PowerRailAction::Suspend => Message::Power(PowerAction::Suspend),
        PowerRailAction::Reboot => Message::Power(PowerAction::Reboot),
        PowerRailAction::LogOff => Message::Power(PowerAction::LogOff),
        PowerRailAction::PowerOff => Message::Power(PowerAction::PowerOff),
        PowerRailAction::Settings => Message::ToggleCustomizer,
    }
}

fn view_power_rail(app: &AeroStart, palette: AeroPalette) -> Element<'_, Message> {
    let layout = app.config.power_rail_layout();
    let focused_idx = (app.nav.column == FocusColumn::PowerRail).then_some(app.nav.power_idx);

    let mut buttons: Vec<Element<'_, Message>> =
        Vec::with_capacity(layout.inline_secondary.len() + 1);

    for (slot_idx, &action) in layout.inline_secondary.iter().enumerate() {
        let btn = widget::button::custom(
            container(power_action_icon(action))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Horizontal::Center)
                .align_y(Vertical::Center),
        )
        .width(Length::Fixed(25.0))
        .height(Length::Fixed(25.0))
        .padding(0)
        .class(power_rail_button_style(
            palette,
            false,
            focused_idx == Some(slot_idx),
        ))
        .on_press(power_action_message(action));

        buttons.push(aero_tooltip(
            btn,
            action.label(),
            widget::tooltip::Position::Top,
            palette,
        ));
    }

    let shutdown_slot = layout.inline_secondary.len();
    if !layout.has_overflow() {
        let shutdown_btn = widget::button::custom(
            container(power_action_icon(PowerRailAction::PowerOff))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Horizontal::Center)
                .align_y(Vertical::Center),
        )
        .width(Length::Fixed(25.0))
        .height(Length::Fixed(25.0))
        .padding(0)
        .class(power_rail_button_style(
            palette,
            true,
            focused_idx == Some(shutdown_slot),
        ))
        .on_press(Message::Power(PowerAction::PowerOff));

        buttons.push(aero_tooltip(
            shutdown_btn,
            PowerRailAction::PowerOff.label(),
            widget::tooltip::Position::Top,
            palette,
        ));
    } else {
        // Win7-style split button: primary crimson Shut Down + joined `▴` overflow chevron.
        let chevron_slot = shutdown_slot + 1;
        let primary_btn = widget::button::custom(
            container(power_action_icon(PowerRailAction::PowerOff))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Horizontal::Center)
                .align_y(Vertical::Center),
        )
        .width(Length::Fixed(25.0))
        .height(Length::Fixed(25.0))
        .padding(0)
        .class(power_split_primary_style(
            palette,
            focused_idx == Some(shutdown_slot),
        ))
        .on_press(Message::Power(PowerAction::PowerOff));

        let seam = container(widget::space::vertical().height(Length::Fill))
            .width(Length::Fixed(1.0))
            .height(Length::Fixed(25.0))
            .class(ContainerClass::custom(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.30))),
                ..Default::default()
            }));

        let chevron_btn = widget::button::custom(
            container(
                widget::text::text("▴")
                    .size(11.0)
                    .font(segoe_ui())
                    .class(cosmic::theme::Text::Color(Color::WHITE)),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Horizontal::Center)
            .align_y(Vertical::Center),
        )
        .width(Length::Fixed(16.0))
        .height(Length::Fixed(25.0))
        .padding(0)
        .class(power_split_chevron_style(
            palette,
            focused_idx == Some(chevron_slot),
            app.power_overflow_open,
        ))
        .on_press(Message::TogglePowerOverflow);

        let split_pill = row::with_children(vec![
            aero_tooltip(
                primary_btn,
                PowerRailAction::PowerOff.label(),
                widget::tooltip::Position::Top,
                palette,
            ),
            seam.into(),
            aero_tooltip(
                chevron_btn,
                "More power options",
                widget::tooltip::Position::Top,
                palette,
            ),
        ])
        .spacing(0)
        .align_y(Vertical::Center);

        buttons.push(split_pill.into());
    }

    container(
        row::with_children(buttons)
            .spacing(4)
            .align_y(Vertical::Center),
    )
    .width(Length::Fill)
    .padding([3, 1, 2, 1])
    .align_x(Horizontal::Center)
    .into()
}
