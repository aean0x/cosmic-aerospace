// SPDX-License-Identifier: GPL-3.0-only

use aero_common::context_menu::{segoe_ui, segoe_ui_semibold};
use aero_common::panel::PanelMetrics;
use aero_common::tasks_config::CombineMode;
use cosmic::Element;
use cosmic::iced::alignment::{Horizontal, Vertical};
use cosmic::iced::Length;
use cosmic::widget::{self, column, container, row, scrollable};

use crate::app::{AeroStart, Message};
use crate::config::{MenuSizePreset, PlaceToggle, SearchPosition};
use crate::theme::{
    AeroPalette, settings_card_style, settings_glass_pane_style, settings_header_bar_style,
    settings_bare_btn_style, settings_pill_btn_style, settings_segment_style, settings_segment_track_style,
    settings_switch_knob_style, settings_switch_track_style,
};

/// Small Aero heading plus a hairline rule that fades into the card.
fn section_card<'a>(
    title: &'static str,
    hint: Option<&'static str>,
    rows: Vec<Element<'a, Message>>,
    palette: AeroPalette,
) -> Element<'a, Message> {
    let mut heading: Vec<Element<'a, Message>> = vec![
        widget::text::text(title)
            .size(13.0)
            .font(segoe_ui_semibold())
            .class(cosmic::theme::Text::Color(palette.heading))
            .into(),
    ];
    if let Some(hint) = hint {
        heading.push(
            widget::text::text(hint)
                .size(11.0)
                .font(segoe_ui())
                .class(cosmic::theme::Text::Color(palette.text_secondary))
                .into(),
        );
    }
    let mut children: Vec<Element<'a, Message>> =
        vec![row::with_children(heading).spacing(10).align_y(Vertical::Center).into()];
    children.extend(rows);
    container(column::with_children(children).spacing(9))
        .width(Length::Fill)
        .padding([10, 14])
        .class(settings_card_style(palette))
        .into()
}

fn label_block<'a>(
    label: &'static str,
    description: Option<&'static str>,
    palette: AeroPalette,
) -> Element<'a, Message> {
    let mut lines: Vec<Element<'a, Message>> = vec![
        widget::text::text(label)
            .size(12.0)
            .font(segoe_ui())
            .class(cosmic::theme::Text::Color(palette.text_primary))
            .into(),
    ];
    if let Some(description) = description {
        lines.push(
            widget::text::text(description)
                .size(10.5)
                .font(segoe_ui())
                .class(cosmic::theme::Text::Color(palette.text_secondary))
                .into(),
        );
    }
    column::with_children(lines)
        .spacing(1)
        .width(Length::Fill)
        .into()
}

/// Joined Aero segmented selector: one glass track holding mutually exclusive options.
fn segmented<'a>(
    options: Vec<(&'static str, bool, Message)>,
    palette: AeroPalette,
) -> Element<'a, Message> {
    let segments = options
        .into_iter()
        .map(|(label, selected, message)| -> Element<'a, Message> {
            widget::button::custom(
                widget::text::text(label)
                    .size(11.5)
                    .font(if selected { segoe_ui_semibold() } else { segoe_ui() }),
            )
            .padding([4, 14])
            .class(settings_segment_style(palette, selected))
            .on_press(message)
            .into()
        })
        .collect::<Vec<_>>();
    container(row::with_children(segments).spacing(2))
        .padding(2)
        .class(settings_segment_track_style(palette))
        .into()
}

fn choice_row<'a>(
    label: &'static str,
    description: Option<&'static str>,
    options: Vec<(&'static str, bool, Message)>,
    palette: AeroPalette,
) -> Element<'a, Message> {
    row::with_children(vec![
        label_block(label, description, palette),
        segmented(options, palette),
    ])
    .spacing(12)
    .align_y(Vertical::Center)
    .into()
}

/// Aero toggle switch: glossy pill track with a round glass knob that slides on/off.
fn switch<'a>(enabled: bool, on_press: Message, palette: AeroPalette) -> Element<'a, Message> {
    let knob: Element<'a, Message> = container(widget::space::horizontal())
        .width(Length::Fixed(14.0))
        .height(Length::Fixed(14.0))
        .class(settings_switch_knob_style(palette))
        .into();
    let spacer: Element<'a, Message> = widget::space::horizontal().width(Length::Fill).into();
    let track_children = if enabled { vec![spacer, knob] } else { vec![knob, spacer] };
    let track = container(row::with_children(track_children).align_y(Vertical::Center))
        .width(Length::Fixed(38.0))
        .height(Length::Fixed(20.0))
        .padding(2)
        .class(settings_switch_track_style(palette, enabled));
    widget::button::custom(track)
        .padding(0)
        .class(settings_bare_btn_style())
        .on_press(on_press)
        .into()
}

fn toggle_row<'a>(
    label: &'static str,
    description: Option<&'static str>,
    enabled: bool,
    on_press: Message,
    palette: AeroPalette,
) -> Element<'a, Message> {
    row::with_children(vec![
        label_block(label, description, palette),
        switch(enabled, on_press, palette),
    ])
    .spacing(12)
    .align_y(Vertical::Center)
    .into()
}

/// Inline Settings view shown inside the Start menu popup (never a separate window).
pub fn view_settings(
    app: &AeroStart,
    palette: AeroPalette,
    main_glass_h: f32,
) -> Element<'_, Message> {
    let small_icons = PanelMetrics::for_height(app.panel_height).small_icons;
    let combine_mode = app.tasks_config.combine_mode;
    let geom = app.config.geometry();

    let header = container(
        row::with_children(vec![
            widget::button::custom(
                row::with_children(vec![
                    widget::text::text("\u{2039}").size(15.0).font(segoe_ui_semibold()).into(),
                    widget::text::text("Back").size(11.5).font(segoe_ui()).into(),
                ])
                .spacing(5)
                .align_y(Vertical::Center),
            )
            .padding([4, 12])
            .class(settings_pill_btn_style(palette, false))
            .on_press(Message::ToggleCustomizer)
            .into(),
            widget::text::text("Taskbar & Start Menu Settings")
                .size(15.0)
                .font(segoe_ui_semibold())
                .class(cosmic::theme::Text::Color(palette.text_primary))
                .width(Length::Fill)
                .into(),
        ])
        .spacing(12)
        .align_y(Vertical::Center),
    )
    .width(Length::Fill)
    .padding([6, 8])
    .class(settings_header_bar_style(palette));

    // --- Taskbar ---
    let taskbar_card = section_card(
        "Taskbar",
        None,
        vec![
            choice_row(
                "Taskbar size",
                None,
                vec![
                    ("Standard", !small_icons, Message::SetSmallIcons(false)),
                    ("Small", small_icons, Message::SetSmallIcons(true)),
                ],
                palette,
            ),
            choice_row(
                "Combine taskbar buttons",
                Some("Group windows from the same app under one button."),
                vec![
                    (
                        CombineMode::AlwaysCombine.label(),
                        combine_mode == CombineMode::AlwaysCombine,
                        Message::SetCombineMode(CombineMode::AlwaysCombine),
                    ),
                    (
                        CombineMode::CombineWhenFull.label(),
                        combine_mode == CombineMode::CombineWhenFull,
                        Message::SetCombineMode(CombineMode::CombineWhenFull),
                    ),
                    (
                        CombineMode::NeverCombine.label(),
                        combine_mode == CombineMode::NeverCombine,
                        Message::SetCombineMode(CombineMode::NeverCombine),
                    ),
                ],
                palette,
            ),
        ],
        palette,
    );

    // --- Start Menu ---
    let size_options = MenuSizePreset::ALL
        .into_iter()
        .map(|preset| {
            (
                preset.label(),
                preset.matches(geom.width, geom.main_glass_h),
                Message::SetSizePreset(preset),
            )
        })
        .collect::<Vec<_>>();
    let start_card = section_card(
        "Start Menu",
        None,
        vec![
            choice_row("Menu size", None, size_options, palette),
            choice_row(
                "Search bar position",
                None,
                vec![
                    (
                        SearchPosition::Bottom.label(),
                        app.config.search_position == SearchPosition::Bottom,
                        Message::SetSearchPosition(SearchPosition::Bottom),
                    ),
                    (
                        SearchPosition::Top.label(),
                        app.config.search_position == SearchPosition::Top,
                        Message::SetSearchPosition(SearchPosition::Top),
                    ),
                ],
                palette,
            ),
            toggle_row(
                "Switch categories on hover",
                Some("Point at a category to open it, without clicking."),
                app.config.category_hover,
                Message::ToggleCategoryHover,
                palette,
            ),
            toggle_row(
                "Show app descriptions",
                Some("Show a short description under each app name."),
                app.config.show_descriptions,
                Message::ToggleShowDescriptions,
                palette,
            ),
            toggle_row(
                "Compact app list",
                Some("Use smaller icons and hide descriptions in the app list."),
                app.config.compact_right_list,
                Message::ToggleCompactRightList,
                palette,
            ),
            toggle_row(
                "Show Recent Files",
                Some("Add a Recent Files category to the menu."),
                app.config.show_recent_files,
                Message::ToggleShowRecentFiles,
                palette,
            ),
            toggle_row(
                "Profile picture above the menu",
                Some("Let your profile picture overlap the top edge of the Start menu."),
                app.config.avatar_overhang,
                Message::ToggleAvatarOverhang,
                palette,
            ),
        ],
        palette,
    );

    // --- Sidebar Places ---
    let mut places_row1: Vec<Element<'_, Message>> = Vec::new();
    let mut places_row2: Vec<Element<'_, Message>> = Vec::new();
    for (idx, toggle) in PlaceToggle::ALL.into_iter().enumerate() {
        let on = app.config.places.is_enabled(toggle);
        let pill: Element<'_, Message> = widget::button::custom(
            row::with_children(vec![
                widget::text::text(if on { "\u{2713}" } else { "+" })
                    .size(11.0)
                    .font(segoe_ui_semibold())
                    .into(),
                widget::text::text(toggle.label())
                    .size(11.5)
                    .font(if on { segoe_ui_semibold() } else { segoe_ui() })
                    .into(),
            ])
            .spacing(5)
            .align_y(Vertical::Center),
        )
        .padding([4, 12])
        .class(settings_segment_style(palette, on))
        .on_press(Message::TogglePlace(toggle))
        .into();
        if idx < 4 {
            places_row1.push(pill);
        } else {
            places_row2.push(pill);
        }
    }
    let places_card = section_card(
        "Sidebar Places",
        Some("Choose which shortcuts appear in the left sidebar."),
        vec![
            row::with_children(places_row1).spacing(6).into(),
            row::with_children(places_row2).spacing(6).into(),
        ],
        palette,
    );

    let scroll_body = scrollable(
        column::with_children(vec![taskbar_card, start_card, places_card])
            .spacing(10)
            .padding([2, 8, 4, 2]),
    )
    .width(Length::Fill)
    .height(Length::Fill);

    let footer = container(
        row::with_children(vec![
            widget::text::text("Tip: drag the top-right corner or the sidebar divider to resize the Start menu.")
                .size(10.5)
                .font(segoe_ui())
                .class(cosmic::theme::Text::Color(palette.text_secondary))
                .width(Length::Fill)
                .into(),
            widget::button::custom(
                widget::text::text("Reset to defaults")
                    .size(11.0)
                    .font(segoe_ui()),
            )
            .padding([4, 12])
            .class(settings_pill_btn_style(palette, false))
            .on_press(Message::ResetStartDefaults)
            .into(),
        ])
        .spacing(10)
        .align_y(Vertical::Center),
    )
    .width(Length::Fill)
    .padding([4, 8])
    .align_x(Horizontal::Right);

    container(
        column::with_children(vec![header.into(), scroll_body.into(), footer.into()])
            .spacing(8)
            .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fixed((main_glass_h - 18.0).max(200.0)))
    .padding(8)
    .class(settings_glass_pane_style(palette))
    .into()
}
