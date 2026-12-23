// SPDX-License-Identifier: GPL-3.0-only

use aero_common::context_menu::{segoe_ui, segoe_ui_semibold};
use aero_common::panel::PanelMetrics;
use aero_common::tasks_config::CombineMode;
use cosmic::Element;
use cosmic::iced::alignment::Vertical;
use cosmic::iced::border::Radius;
use cosmic::iced::{Background, Border, Length};
use cosmic::theme::Container as ContainerClass;
use cosmic::widget::{self, column, container, row, scrollable};

use crate::app::{AeroStart, Message};
use crate::config::{MenuSizePreset, PlaceToggle, SearchPosition};
use crate::theme::{AeroPalette, settings_pill_btn_style};

fn section_header<'a>(title: &'static str, palette: AeroPalette) -> Element<'a, Message> {
    column::with_children(vec![
        widget::text::text(title)
            .size(12.0)
            .font(segoe_ui_semibold())
            .class(cosmic::theme::Text::Color(palette.heading))
            .into(),
        container(widget::space::horizontal().width(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fixed(1.0))
            .class(ContainerClass::custom(move |_| container::Style {
                background: Some(Background::Color(palette.divider)),
                ..Default::default()
            }))
            .into(),
    ])
    .spacing(3)
    .into()
}

fn toggle_row<'a>(
    label: &'static str,
    enabled: bool,
    on_press: Message,
    palette: AeroPalette,
) -> Element<'a, Message> {
    row::with_children(vec![
        widget::text::text(label)
            .size(11.5)
            .font(segoe_ui())
            .class(cosmic::theme::Text::Color(palette.text_primary))
            .width(Length::Fill)
            .into(),
        widget::button::custom(
            widget::text::text(if enabled { "On" } else { "Off" })
                .size(11.0)
                .font(segoe_ui()),
        )
        .width(Length::Fixed(54.0))
        .padding([3, 10])
        .class(settings_pill_btn_style(palette, enabled))
        .on_press(on_press)
        .into(),
    ])
    .spacing(6)
    .align_y(Vertical::Center)
    .into()
}

/// Compact inline v2 Settings view preserving Taskbar controls (`30px`/`40px` + `CombineMode`)
/// alongside Cinnamon-inspired Aero Start v2 sizing, search placement, behavior, and Places toggles.
pub fn view_settings(
    app: &AeroStart,
    palette: AeroPalette,
    main_glass_h: f32,
) -> Element<'_, Message> {
    let small_icons = PanelMetrics::for_height(app.panel_height).small_icons;
    let combine_mode = app.tasks_config.combine_mode;
    let geom = app.config.geometry();

    let header = row::with_children(vec![
        widget::button::custom(
            row::with_children(vec![
                widget::text::text("◂").size(11.0).font(segoe_ui()).into(),
                widget::text::text("Back")
                    .size(11.5)
                    .font(segoe_ui())
                    .into(),
            ])
            .spacing(4)
            .align_y(Vertical::Center),
        )
        .padding([3, 10])
        .class(settings_pill_btn_style(palette, false))
        .on_press(Message::ToggleCustomizer)
        .into(),
        widget::text::text("Taskbar & Start Menu Settings")
            .size(13.5)
            .font(segoe_ui_semibold())
            .class(cosmic::theme::Text::Color(palette.text_primary))
            .width(Length::Fill)
            .into(),
    ])
    .spacing(10)
    .align_y(Vertical::Center);

    // --- Section 1: Taskbar ---
    let height_row = row::with_children(vec![
        widget::text::text("Taskbar height:")
            .size(11.5)
            .font(segoe_ui())
            .class(cosmic::theme::Text::Color(palette.text_primary))
            .width(Length::Fill)
            .into(),
        widget::button::custom(
            widget::text::text("Standard (40px)")
                .size(11.0)
                .font(segoe_ui()),
        )
        .padding([3, 9])
        .class(settings_pill_btn_style(palette, !small_icons))
        .on_press(Message::SetSmallIcons(false))
        .into(),
        widget::button::custom(
            widget::text::text("Small (30px)")
                .size(11.0)
                .font(segoe_ui()),
        )
        .padding([3, 9])
        .class(settings_pill_btn_style(palette, small_icons))
        .on_press(Message::SetSmallIcons(true))
        .into(),
    ])
    .spacing(5)
    .align_y(Vertical::Center);

    let mode_btn = |mode: CombineMode| -> Element<'_, Message> {
        widget::button::custom(widget::text::text(mode.label()).size(11.0).font(segoe_ui()))
            .padding([3, 9])
            .class(settings_pill_btn_style(palette, combine_mode == mode))
            .on_press(Message::SetCombineMode(mode))
            .into()
    };
    let combine_row = row::with_children(vec![
        widget::text::text("Combine buttons:")
            .size(11.5)
            .font(segoe_ui())
            .class(cosmic::theme::Text::Color(palette.text_primary))
            .width(Length::Fill)
            .into(),
        mode_btn(CombineMode::AlwaysCombine),
        mode_btn(CombineMode::CombineWhenFull),
        mode_btn(CombineMode::NeverCombine),
    ])
    .spacing(5)
    .align_y(Vertical::Center);

    // --- Section 2: Start Menu ---
    let mut size_btns: Vec<Element<'_, Message>> = vec![
        widget::text::text(format!(
            "Menu size ({}×{} px, sidebar {} px):",
            geom.width,
            geom.main_glass_h,
            geom.sidebar_w as u32
        ))
        .size(11.5)
        .font(segoe_ui())
        .class(cosmic::theme::Text::Color(palette.text_primary))
        .width(Length::Fill)
        .into(),
    ];
    for preset in MenuSizePreset::ALL {
        size_btns.push(
            widget::button::custom(
                widget::text::text(preset.label())
                    .size(11.0)
                    .font(segoe_ui()),
            )
            .padding([3, 9])
            .class(settings_pill_btn_style(
                palette,
                preset.matches(geom.width, geom.main_glass_h),
            ))
            .on_press(Message::SetSizePreset(preset))
            .into(),
        );
    }
    let size_row = row::with_children(size_btns)
        .spacing(5)
        .align_y(Vertical::Center);

    let search_pos_row = row::with_children(vec![
        widget::text::text("Search bar position:")
            .size(11.5)
            .font(segoe_ui())
            .class(cosmic::theme::Text::Color(palette.text_primary))
            .width(Length::Fill)
            .into(),
        widget::button::custom(
            widget::text::text(SearchPosition::Bottom.label())
                .size(11.0)
                .font(segoe_ui()),
        )
        .padding([3, 9])
        .class(settings_pill_btn_style(
            palette,
            app.config.search_position == SearchPosition::Bottom,
        ))
        .on_press(Message::SetSearchPosition(SearchPosition::Bottom))
        .into(),
        widget::button::custom(
            widget::text::text(SearchPosition::Top.label())
                .size(11.0)
                .font(segoe_ui()),
        )
        .padding([3, 9])
        .class(settings_pill_btn_style(
            palette,
            app.config.search_position == SearchPosition::Top,
        ))
        .on_press(Message::SetSearchPosition(SearchPosition::Top))
        .into(),
    ])
    .spacing(5)
    .align_y(Vertical::Center);

    let mut places_row1: Vec<Element<'_, Message>> = Vec::new();
    let mut places_row2: Vec<Element<'_, Message>> = Vec::new();
    for (idx, toggle) in PlaceToggle::ALL.into_iter().enumerate() {
        let on = app.config.places.is_enabled(toggle);
        let pill: Element<'_, Message> = widget::button::custom(
            widget::text::text(format!(
                "{} {}",
                if on { "✓" } else { "+" },
                toggle.label()
            ))
            .size(11.0)
            .font(segoe_ui()),
        )
        .padding([3, 9])
        .class(settings_pill_btn_style(palette, on))
        .on_press(Message::TogglePlace(toggle))
        .into();
        if idx < 4 {
            places_row1.push(pill);
        } else {
            places_row2.push(pill);
        }
    }

    let places_block = column::with_children(vec![
        widget::text::text("Sidebar Places:")
            .size(11.5)
            .font(segoe_ui())
            .class(cosmic::theme::Text::Color(palette.text_primary))
            .into(),
        row::with_children(places_row1).spacing(6).into(),
        row::with_children(places_row2).spacing(6).into(),
    ])
    .spacing(5);

    let scroll_body = scrollable(
        column::with_children(vec![
            section_header("Taskbar", palette),
            height_row.into(),
            combine_row.into(),
            section_header("Start Menu", palette),
            size_row.into(),
            search_pos_row.into(),
            toggle_row(
                "Switch categories on hover (with diagonal aim guard)",
                app.config.category_hover,
                Message::ToggleCategoryHover,
                palette,
            ),
            toggle_row(
                "Show inline application descriptions",
                app.config.show_descriptions,
                Message::ToggleShowDescriptions,
                palette,
            ),
            toggle_row(
                "Compact list (small icons, no descriptions)",
                app.config.compact_right_list,
                Message::ToggleCompactRightList,
                palette,
            ),
            toggle_row(
                "Show Recent Files category",
                app.config.show_recent_files,
                Message::ToggleShowRecentFiles,
                palette,
            ),
            toggle_row(
                "Top-straddling Proposal D v2 avatar bezel",
                app.config.avatar_overhang,
                Message::ToggleAvatarOverhang,
                palette,
            ),
            places_block.into(),
        ])
        .spacing(8)
        .padding([2, 6, 4, 2]),
    )
    .width(Length::Fill)
    .height(Length::Fill);

    let footer = row::with_children(vec![
        widget::text::text("Drag top-right corner or sidebar divider to resize")
            .size(10.5)
            .font(segoe_ui())
            .class(cosmic::theme::Text::Color(palette.text_secondary))
            .width(Length::Fill)
            .into(),
        widget::button::custom(
            widget::text::text("Reset Start defaults")
                .size(10.5)
                .font(segoe_ui()),
        )
        .padding([3, 10])
        .class(settings_pill_btn_style(palette, false))
        .on_press(Message::ResetStartDefaults)
        .into(),
    ])
    .align_y(Vertical::Center);

    container(
        column::with_children(vec![header.into(), scroll_body.into(), footer.into()])
            .spacing(8)
            .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fixed((main_glass_h - 18.0).max(200.0)))
    .padding(12)
    .class(ContainerClass::custom(move |_| container::Style {
        background: Some(Background::Color(palette.col3_bg)),
        border: Border {
            color: palette.card_dark_border,
            width: 1.0,
            radius: Radius::from(4.0),
        },
        ..Default::default()
    }))
    .into()
}
