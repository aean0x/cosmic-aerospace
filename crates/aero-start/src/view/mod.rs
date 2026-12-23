// SPDX-License-Identifier: GPL-3.0-only

pub mod categories;
pub mod results;
pub mod search_bar;
pub mod settings;
pub mod sidebar;

use std::f32::consts::PI;

use aero_common::color::aero_palette;
use aero_common::context_menu::{segoe_ui, segoe_ui_semibold};
use aero_common::panel::PanelMetrics;
use cosmic::Element;
use cosmic::iced::alignment::{Horizontal, Vertical};
use cosmic::iced::border::Radius;
use cosmic::iced::gradient::{ColorStop, Linear};
use cosmic::iced::mouse;
use cosmic::iced::widget::{image, stack};
use cosmic::iced::{
    Background, Border, Color, ContentFit, Gradient, Length, Padding, Radians, Shadow, Vector,
};
use cosmic::theme::Container as ContainerClass;
use cosmic::widget::{self, column, container, mouse_area, row};

use crate::app::{ActionMenu, AeroStart, Message};
use crate::avatar::AVATAR_OVERHANG_SIZE_PX;
use crate::config::{PowerRailAction, SIDEBAR_DIVIDER_W, SearchPosition};
use crate::orb_bleed::BleedAnchor;
use crate::power::PowerAction;
use crate::theme::{
    AeroPalette, COGWHEEL_SVG, corner_glow_opacity, result_row_style, rgb8,
};

pub fn view_start_menu(app: &AeroStart) -> Element<'_, Message> {
    let geom = app.config.geometry();
    let menu_w = geom.width as f32;
    let main_glass_h = geom.main_glass_h as f32;
    let total_h = geom.total_h as f32;

    let glass_accent = app.follow_cosmic_accent.then_some(app.system_accent_rgb);
    let palette = AeroPalette::resolve(app.is_dark, glass_accent);
    let glass_stops = palette.glass_stops;

    let main_body: Element<'_, Message> = if app.customizer_open {
        settings::view_settings(app, palette, main_glass_h)
    } else {
        let col1 = sidebar::view_sidebar(app, palette, geom.sidebar_w);
        let col2 = categories::view_categories(app, palette, geom.categories_w);
        let col3 = results::view_results(app, palette);

        let divider_hot = app.divider_hovered || app.is_dragging_sidebar();
        let divider_bar = container(
            container(widget::space::vertical().height(Length::Fill))
                .width(Length::Fixed(if divider_hot { 2.0 } else { 1.0 }))
                .height(Length::Fill)
                .class(ContainerClass::custom(move |_| container::Style {
                    background: Some(Background::Color(if divider_hot {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.56)
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.12)
                    })),
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: Radius::from(1.0),
                    },
                    ..Default::default()
                })),
        )
        .width(Length::Fixed(SIDEBAR_DIVIDER_W))
        .height(Length::Fill)
        .padding([10, 0, 10, 0])
        .align_x(Horizontal::Center);

        let sidebar_divider = mouse_area(divider_bar)
            .interaction(mouse::Interaction::ResizingHorizontally)
            .on_press(Message::StartSidebarResize)
            .on_enter(Message::DividerHover(true))
            .on_exit(Message::DividerHover(false));

        let col_divider = container(widget::space::vertical().height(Length::Fill))
            .width(Length::Fixed(1.0))
            .height(Length::Fill)
            .class(ContainerClass::custom(move |_| container::Style {
                background: Some(Background::Color(palette.divider)),
                ..Default::default()
            }));

        let columns_row = row::with_children(vec![col2, col_divider.into(), col3])
            .spacing(0)
            .width(Length::Fill)
            .height(Length::Fill);

        let search_well = search_bar::view_search_well(app, palette);
        let right_children: Vec<Element<'_, Message>> = match app.config.search_position {
            SearchPosition::Top => vec![search_well, columns_row.into()],
            SearchPosition::Bottom => vec![columns_row.into(), search_well],
        };

        let right_card_inner = container(
            column::with_children(right_children)
                .spacing(0)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(1)
        .class(ContainerClass::custom(move |_| container::Style {
            background: Some(Background::Color(palette.col3_bg)),
            border: Border {
                color: palette.card_dark_border,
                width: 1.0,
                radius: Radius::from(4.0),
            },
            ..Default::default()
        }));

        let right_card = container(right_card_inner)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(1)
            .class(ContainerClass::custom(move |_| container::Style {
                border: Border {
                    color: palette.card_white_halo,
                    width: 1.0,
                    radius: Radius::from(5.0),
                },
                ..Default::default()
            }));

        row::with_children(vec![col1, sidebar_divider.into(), right_card.into()])
            .spacing(0)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    };

    // Focused-window Aero corner glow (`AERO_CORNER_GLOW_INTENSITY = 0.62`, matching `cosmic-comp`
    // patch 0001) rendered symmetrically onto the top-left & top-right corners of the glass shell
    // underneath `main_body` so interactive controls and text stay crisp and unobstructed.
    let glow_alpha = corner_glow_opacity(palette.is_dark);
    let glow_w = (menu_w * 0.48).min(app.corner_glow.tex_w).max(64.0);
    let glow_h = (main_glass_h * 0.45).min(app.corner_glow.tex_h).max(48.0);
    let corner_glow_layer = row::with_children(vec![
        image(app.corner_glow.top_left.clone())
            .width(Length::Fixed(glow_w))
            .height(Length::Fixed(glow_h))
            .content_fit(ContentFit::Fill)
            .opacity(glow_alpha)
            .into(),
        widget::space::horizontal().width(Length::Fill).into(),
        image(app.corner_glow.top_right.clone())
            .width(Length::Fixed(glow_w))
            .height(Length::Fixed(glow_h))
            .content_fit(ContentFit::Fill)
            .opacity(glow_alpha)
            .into(),
    ])
    .width(Length::Fill)
    .height(Length::Fixed(glow_h));

    let glass_content = stack(vec![
        container(corner_glow_layer)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_y(Vertical::Top)
            .into(),
        container(main_body)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding([7, 7, 7, 7])
            .into(),
    ])
    .width(Length::Fill)
    .height(Length::Fill);

    let main_glass_inner = container(
        container(glass_content)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(0)
            .class(ContainerClass::custom(move |_| container::Style {
                background: Some(Background::Gradient(Gradient::Linear(
                    Linear::new(Radians(PI)).add_stops([
                        ColorStop {
                            offset: glass_stops[0].0,
                            color: Color::from_rgba(
                                glass_stops[0].1[0],
                                glass_stops[0].1[1],
                                glass_stops[0].1[2],
                                glass_stops[0].1[3],
                            ),
                        },
                        ColorStop {
                            offset: glass_stops[1].0,
                            color: Color::from_rgba(
                                glass_stops[1].1[0],
                                glass_stops[1].1[1],
                                glass_stops[1].1[2],
                                glass_stops[1].1[3],
                            ),
                        },
                        ColorStop {
                            offset: glass_stops[2].0,
                            color: Color::from_rgba(
                                glass_stops[2].1[0],
                                glass_stops[2].1[1],
                                glass_stops[2].1[2],
                                glass_stops[2].1[3],
                            ),
                        },
                    ]),
                ))),
                border: Border {
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.45),
                    width: 1.0,
                    radius: Radius::from([7.0, 7.0, 0.0, 0.0]),
                },
                ..Default::default()
            })),
    )
    .width(Length::Fixed(menu_w))
    .height(Length::Fixed(main_glass_h))
    .padding([1, 1, 0, 1])
    .class(ContainerClass::custom(|_| container::Style {
        border: Border {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.62),
            width: 1.0,
            radius: Radius::from([8.0, 8.0, 0.0, 0.0]),
        },
        ..Default::default()
    }));

    let main_glass = container(main_glass_inner)
        .width(Length::Fixed(menu_w))
        .height(Length::Fixed(total_h))
        .padding(Padding {
            top: geom.overhang_px as f32,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        });

    let mut root_layers: Vec<Element<'_, Message>> = vec![main_glass.into()];

    if app.config.avatar_overhang && !app.customizer_open {
        let avatar_sz = (AVATAR_OVERHANG_SIZE_PX as f32).min(geom.sidebar_w.max(40.0));
        let inner_sz = (avatar_sz * 0.80).round();
        let avatar_left = if geom.sidebar_w >= 136.0 {
            10.0
        } else {
            (8.0 + (geom.sidebar_w - avatar_sz) * 0.5).max(8.0)
        };
        let mut tile_layers: Vec<Element<'_, Message>> = Vec::new();
        if let Some(avatar) = &app.avatar.avatar {
            tile_layers.push(
                container(
                    image(avatar.clone())
                        .width(Length::Fixed(inner_sz))
                        .height(Length::Fixed(inner_sz))
                        .content_fit(ContentFit::Cover),
                )
                .width(Length::Fixed(avatar_sz))
                .height(Length::Fixed(avatar_sz))
                .align_x(Horizontal::Center)
                .align_y(Vertical::Center)
                .into(),
            );
        } else {
            tile_layers.push(
                container(
                    container(
                        widget::icon::from_name("avatar-default-symbolic")
                            .size((inner_sz * 0.72).round() as u16)
                            .icon(),
                    )
                    .width(Length::Fixed(inner_sz))
                    .height(Length::Fixed(inner_sz))
                    .align_x(Horizontal::Center)
                    .align_y(Vertical::Center)
                    .class(ContainerClass::custom(|_| container::Style {
                        background: Some(Background::Color(rgb8(
                            aero_palette::LIST_HOVER_FILL_RGB,
                        ))),
                        border: Border {
                            color: Color::from_rgba(1.0, 1.0, 1.0, 0.7),
                            width: 1.0,
                            radius: Radius::from(3.0),
                        },
                        ..Default::default()
                    })),
                )
                .width(Length::Fixed(avatar_sz))
                .height(Length::Fixed(avatar_sz))
                .align_x(Horizontal::Center)
                .align_y(Vertical::Center)
                .into(),
            );
        }
        if let Some(frame) = &app.avatar.frame {
            tile_layers.push(
                image(frame.clone())
                    .width(Length::Fixed(avatar_sz))
                    .height(Length::Fixed(avatar_sz))
                    .into(),
            );
        }
        let user_tile = mouse_area(
            container(
                stack(tile_layers)
                    .width(Length::Fixed(avatar_sz))
                    .height(Length::Fixed(avatar_sz)),
            )
            .width(Length::Fixed(avatar_sz))
            .height(Length::Fixed(avatar_sz)),
        )
        .interaction(mouse::Interaction::Pointer)
        .on_press(Message::OpenUserSettings);

        let tile_layer = container(user_tile)
            .width(Length::Fixed(menu_w))
            .height(Length::Fixed(total_h))
            .padding(Padding {
                top: 0.0,
                left: avatar_left,
                right: 0.0,
                bottom: 0.0,
            });
        root_layers.push(tile_layer.into());
    }

    // Generous 24x24 top-right corner diagonal resize hitbox (topmost interactive layer over
    // the top-right glass corner) with subtle Aero corner highlight on hover/drag.
    let grip_hot = app.corner_grip_hovered || app.is_dragging_popup();
    let resize_grip = mouse_area(
        container(
            widget::text::text(if grip_hot { "⤢" } else { "" })
                .size(11.0)
                .font(segoe_ui())
                .class(cosmic::theme::Text::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.85))),
        )
        .width(Length::Fixed(24.0))
        .height(Length::Fixed(24.0))
        .align_x(Horizontal::Right)
        .align_y(Vertical::Top)
        .padding([2, 4, 0, 0])
        .class(ContainerClass::custom(move |_| container::Style {
            background: Some(Background::Color(if grip_hot {
                Color::from_rgba(1.0, 1.0, 1.0, 0.16)
            } else {
                Color::from_rgba(0.0, 0.0, 0.0, 0.0)
            })),
            border: Border {
                color: if grip_hot {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.45)
                } else {
                    Color::TRANSPARENT
                },
                width: if grip_hot { 1.0 } else { 0.0 },
                radius: Radius::from([0.0, 7.0, 0.0, 4.0]),
            },
            ..Default::default()
        })),
    )
    .interaction(mouse::Interaction::ResizingDiagonallyUp)
    .on_press(Message::StartPopupResize)
    .on_enter(Message::CornerGripHover(true))
    .on_exit(Message::CornerGripHover(false));

    let grip_layer = container(resize_grip)
        .width(Length::Fixed(menu_w))
        .height(Length::Fixed(total_h))
        .align_x(Horizontal::Right)
        .align_y(Vertical::Top)
        .padding(Padding {
            top: geom.overhang_px as f32,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        });
    root_layers.push(grip_layer.into());

    if app.power_overflow_open && !app.customizer_open {
        let layout = app.config.power_rail_layout();
        if layout.has_overflow() {
            root_layers.push(view_power_overflow_overlay(
                &layout.overflow,
                app.power_overflow_selected,
                palette,
                menu_w,
                total_h,
            ));
        }
    }

    // Fallback in-surface overlay only if a context menu is open without a child Wayland popup.
    if app.context_popup.is_none()
        && let Some(menu) = &app.action_menu
    {
        root_layers.push(view_action_menu_overlay(menu, palette, menu_w, total_h));
    }

    // Windows 7 small-taskbar orb bleed: overlay the protruding pressed-orb arc on top of the
    // Start menu's taskbar-adjacent corner so the orb sits cleanly in front of the open menu.
    let pm = PanelMetrics::for_height(app.panel_height);
    let bleed_anchor = app.bleed_anchor();
    if !matches!(bleed_anchor, BleedAnchor::None)
        && let Some(bleed_elem) = app.orb.view_bleed_overlay(&pm)
    {
        let bleed_hit = mouse_area(bleed_elem)
            .on_press(Message::ToggleMenu)
            .on_enter(Message::OrbHover(true))
            .on_exit(Message::OrbHover(false));
        let align_y = match bleed_anchor {
            BleedAnchor::Top => Vertical::Top,
            BleedAnchor::Bottom | BleedAnchor::None => Vertical::Bottom,
        };
        let bleed_layer = container(bleed_hit)
            .width(Length::Fixed(menu_w))
            .height(Length::Fixed(total_h))
            .align_x(Horizontal::Left)
            .align_y(align_y);
        root_layers.push(bleed_layer.into());
    }

    let root_stack = container(
        stack(root_layers)
            .width(Length::Fixed(menu_w))
            .height(Length::Fixed(total_h)),
    )
    .width(Length::Fixed(menu_w))
    .height(Length::Fixed(total_h))
    .padding(0);

    // Lock resize cursor across the entire surface while an active drag is in progress so the
    // cursor never flickers back to default if the pointer outruns the divider or corner hitbox.
    if app.is_dragging_sidebar() {
        mouse_area(root_stack)
            .interaction(mouse::Interaction::ResizingHorizontally)
            .into()
    } else if app.is_dragging_popup() {
        mouse_area(root_stack)
            .interaction(mouse::Interaction::ResizingDiagonallyUp)
            .into()
    } else {
        root_stack.into()
    }
}

fn view_power_overflow_overlay(
    actions: &[PowerRailAction],
    selected_idx: usize,
    palette: AeroPalette,
    menu_w: f32,
    total_h: f32,
) -> Element<'static, Message> {
    let mut rows: Vec<Element<'static, Message>> = Vec::with_capacity(actions.len());
    for (idx, &action) in actions.iter().enumerate() {
        let icon: Element<'static, Message> = if action == PowerRailAction::Settings {
            widget::icon::icon(widget::icon::from_svg_bytes(COGWHEEL_SVG).symbolic(false))
                .size(15)
                .into()
        } else {
            widget::icon::from_name(action.icon_name())
                .size(15)
                .icon()
                .into()
        };
        let msg = match action {
            PowerRailAction::Lock => Message::Power(PowerAction::Lock),
            PowerRailAction::Suspend => Message::Power(PowerAction::Suspend),
            PowerRailAction::Reboot => Message::Power(PowerAction::Reboot),
            PowerRailAction::LogOff => Message::Power(PowerAction::LogOff),
            PowerRailAction::PowerOff => Message::Power(PowerAction::PowerOff),
            PowerRailAction::Settings => Message::ToggleCustomizer,
        };
        let btn = widget::button::custom(
            row::with_children(vec![
                icon,
                widget::text::text(action.label())
                    .size(12.0)
                    .font(segoe_ui())
                    .class(cosmic::theme::Text::Color(palette.text_primary))
                    .into(),
            ])
            .spacing(8)
            .align_y(Vertical::Center),
        )
        .width(Length::Fill)
        .padding([6, 10])
        .class(result_row_style(palette, idx == selected_idx))
        .on_press(msg);
        rows.push(btn.into());
    }

    let card = container(column::with_children(rows).spacing(1))
        .width(Length::Fixed(164.0))
        .padding(4)
        .class(ContainerClass::custom(|theme| {
            let c = theme.cosmic();
            let bg = c.background(false);
            container::Style {
                background: Some(Color::from(bg.base).into()),
                text_color: Some(Color::from(bg.on)),
                border: Border {
                    color: Color::from(bg.divider),
                    width: 1.0,
                    radius: c.corner_radii.radius_s.into(),
                },
                shadow: Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.42),
                    offset: Vector::new(0.0, 4.0),
                    blur_radius: 12.0,
                },
                ..Default::default()
            }
        }));

    let backdrop = mouse_area(
        container(widget::space::horizontal().width(Length::Fill))
            .width(Length::Fixed(menu_w))
            .height(Length::Fixed(total_h))
            .class(ContainerClass::custom(|_| container::Style {
                background: Some(Background::Color(Color::TRANSPARENT)),
                ..Default::default()
            })),
    )
    .on_press(Message::ClosePowerOverflow)
    .on_right_press(Message::ClosePowerOverflow);

    let positioned = container(card)
        .width(Length::Fixed(menu_w))
        .height(Length::Fixed(total_h))
        .align_x(Horizontal::Left)
        .align_y(Vertical::Bottom)
        .padding(Padding {
            top: 0.0,
            right: 0.0,
            bottom: 42.0,
            left: 10.0,
        });

    stack(vec![backdrop.into(), positioned.into()])
        .width(Length::Fixed(menu_w))
        .height(Length::Fixed(total_h))
        .into()
}

/// COSMIC-theme-inheriting keyboard/search context menu overlay (opened via `Ctrl+Enter`,
/// `Menu` key, or right-clicking a `pop-launcher` search result).
fn view_action_menu_overlay<'a>(
    menu: &'a ActionMenu,
    palette: AeroPalette,
    menu_w: f32,
    total_h: f32,
) -> Element<'a, Message> {
    let mut rows: Vec<Element<'a, Message>> = Vec::with_capacity(menu.items.len() + 2);
    if !menu.title.is_empty() {
        rows.push(
            container(
                widget::text::text(&menu.title)
                    .size(11.5)
                    .font(segoe_ui_semibold())
                    .class(cosmic::theme::Text::Color(palette.heading)),
            )
            .padding([4, 10, 4, 10])
            .into(),
        );
        rows.push(
            container(widget::space::horizontal().width(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fixed(1.0))
                .class(ContainerClass::custom(|t| {
                    let c = t.cosmic();
                    container::Style {
                        background: Some(Color::from(c.background(false).divider).into()),
                        ..Default::default()
                    }
                }))
                .into(),
        );
    }

    for (idx, item) in menu.items.iter().enumerate() {
        let selected = idx == menu.selected;
        let btn = widget::button::custom(
            widget::text::text(&item.label)
                .size(12.0)
                .font(segoe_ui())
                .class(cosmic::theme::Text::Color(palette.text_primary)),
        )
        .width(Length::Fill)
        .padding([6, 10])
        .class(result_row_style(palette, selected))
        .on_press(Message::ExecuteActionMenuItem(idx));
        rows.push(btn.into());
    }

    let card = container(column::with_children(rows).spacing(1))
        .width(Length::Fixed(240.0))
        .padding(4)
        .class(ContainerClass::custom(|theme| {
            let c = theme.cosmic();
            let bg = c.background(false);
            container::Style {
                background: Some(Color::from(bg.base).into()),
                text_color: Some(Color::from(bg.on)),
                border: Border {
                    color: Color::from(bg.divider),
                    width: 1.0,
                    radius: c.corner_radii.radius_s.into(),
                },
                shadow: Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.42),
                    offset: Vector::new(0.0, 4.0),
                    blur_radius: 14.0,
                },
                ..Default::default()
            }
        }));

    let backdrop = mouse_area(
        container(widget::space::horizontal().width(Length::Fill))
            .width(Length::Fixed(menu_w))
            .height(Length::Fixed(total_h))
            .class(ContainerClass::custom(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.14))),
                ..Default::default()
            })),
    )
    .on_press(Message::CloseActionMenu)
    .on_right_press(Message::CloseActionMenu);

    let positioned = container(card)
        .width(Length::Fixed(menu_w))
        .height(Length::Fixed(total_h))
        .align_x(Horizontal::Center)
        .align_y(Vertical::Center);

    stack(vec![backdrop.into(), positioned.into()])
        .width(Length::Fixed(menu_w))
        .height(Length::Fixed(total_h))
        .into()
}

/// Renders the active context menu inside a native Wayland `xdg_popup` anchored at the exact
/// click origin (immune to `scrollable` offset and able to extend cleanly beyond the Start menu).
pub fn view_context_menu_popup(app: &AeroStart) -> Element<'_, Message> {
    let glass_accent = app.follow_cosmic_accent.then_some(app.system_accent_rgb);
    let palette = AeroPalette::resolve(app.is_dark, glass_accent);
    let Some(menu) = &app.action_menu else {
        return container(widget::space::horizontal().width(Length::Fixed(1.0)))
            .width(Length::Fixed(1.0))
            .height(Length::Fixed(1.0))
            .into();
    };

    let mut rows: Vec<Element<'_, Message>> = Vec::with_capacity(menu.items.len() + 2);
    if !menu.title.is_empty() {
        rows.push(
            container(
                widget::text::text(menu.title.clone())
                    .size(11.0)
                    .font(segoe_ui_semibold())
                    .class(cosmic::theme::Text::Color(palette.text_secondary)),
            )
            .width(Length::Fill)
            .padding([4, 10])
            .into(),
        );
        rows.push(
            container(widget::space::horizontal().width(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fixed(1.0))
                .class(ContainerClass::custom(move |_| container::Style {
                    background: Some(Background::Color(palette.divider)),
                    ..Default::default()
                }))
                .into(),
        );
    }

    for (idx, item) in menu.items.iter().enumerate() {
        let selected = idx == menu.selected;
        let btn = widget::button::custom(
            widget::text::text(item.label.clone())
                .size(12.0)
                .font(segoe_ui())
                .class(cosmic::theme::Text::Color(palette.text_primary)),
        )
        .width(Length::Fill)
        .height(Length::Fixed(28.0))
        .padding([4, 10])
        .class(result_row_style(palette, selected))
        .on_press(Message::ExecuteActionMenuItem(idx));
        rows.push(btn.into());
    }

    container(column::with_children(rows).spacing(1))
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(4)
        .class(ContainerClass::custom(|theme| {
            let c = theme.cosmic();
            let bg = c.background(false);
            container::Style {
                background: Some(Color::from(bg.base).into()),
                text_color: Some(Color::from(bg.on)),
                border: Border {
                    color: Color::from(bg.divider),
                    width: 1.0,
                    radius: c.corner_radii.radius_s.into(),
                },
                ..Default::default()
            }
        }))
        .into()
}
