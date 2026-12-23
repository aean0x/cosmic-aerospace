// SPDX-License-Identifier: GPL-3.0-only

use aero_common::context_menu::{segoe_ui, segoe_ui_semibold};
use cosmic::Element;
use cosmic::iced::alignment::{Horizontal, Vertical};
use cosmic::iced::core::text::{Ellipsize, EllipsizeHeightLimit, Wrapping};
use cosmic::iced::widget::scrollable::{Direction, Scrollbar, Viewport};
use cosmic::iced::{Background, Length, Padding};
use cosmic::theme::Container as ContainerClass;
use cosmic::widget::icon::IconFallback;
use cosmic::widget::{self, column, container, mouse_area, row, scrollable};
use pop_launcher::GpuPreference;

use crate::app::{AeroStart, Message, ScrollPane};
use crate::catalog::{AppItem, CategoryId};
use crate::nav::FocusColumn;
use crate::recent_files::RecentFile;
use crate::theme::{AeroPalette, aero_tooltip, result_row_style};

pub fn view_results(app: &AeroStart, palette: AeroPalette) -> Element<'_, Message> {
    let row_h = app.result_row_height();
    let compact = app.config.compact_right_list;
    // Compact list mode: title only, small icons, tighter rows.
    let show_desc = app.config.show_descriptions && !compact;
    let icon_px: u16 = if compact { COMPACT_LIST_ICON_PX } else { NORMAL_ICON_PX };
    let mut rows: Vec<Element<'_, Message>> = Vec::new();

    if app.search_active() {
        if !app.launcher_unavailable && !app.search_results.is_empty() {
            for (idx, item) in app.search_results.iter().enumerate() {
                rows.push(view_search_result_row(
                    app, idx, item, palette, row_h, show_desc, icon_px,
                ));
            }
        } else if !app.launcher_unavailable && app.search_pending {
            // While pop-launcher is computing results off-thread, show instant in-memory
            // local catalog matches so typing feels instantaneous with zero flicker.
            let local = app.visible_local_search_apps();
            if local.is_empty() {
                rows.push(empty_placeholder("Searching...", palette));
            } else {
                for (idx, item) in local.iter().enumerate() {
                    let selected =
                        app.nav.column == FocusColumn::Results && app.nav.result_idx == idx;
                    rows.push(view_app_row(
                        idx, item, selected, palette, row_h, show_desc, icon_px, true,
                    ));
                }
            }
        } else if !app.launcher_unavailable {
            rows.push(empty_placeholder("No items match your search.", palette));
        } else {
            let local = app.visible_local_search_apps();
            if local.is_empty() {
                rows.push(empty_placeholder("No items match your search.", palette));
            } else {
                for (idx, item) in local.iter().enumerate() {
                    let selected =
                        app.nav.column == FocusColumn::Results && app.nav.result_idx == idx;
                    rows.push(view_app_row(
                        idx, item, selected, palette, row_h, show_desc, icon_px, true,
                    ));
                }
            }
        }
    } else if app.active_category == CategoryId::RecentFiles {
        if app.recent_files.is_empty() {
            rows.push(empty_placeholder("No recent documents.", palette));
        } else {
            for (idx, file) in app.recent_files.iter().enumerate() {
                let selected =
                    app.nav.column == FocusColumn::Results && app.nav.result_idx == idx;
                rows.push(view_recent_file_row(
                    file, selected, palette, row_h, show_desc, icon_px,
                ));
            }
            let clear_idx = app.recent_files.len();
            let clear_selected =
                app.nav.column == FocusColumn::Results && app.nav.result_idx == clear_idx;
            let clear_btn = widget::button::custom(center_in_row(
                row::with_children(vec![
                    widget::icon::from_name("edit-clear-all-symbolic")
                        .size(16)
                        .icon()
                        .into(),
                    widget::text::text("Clear Recent Files")
                        .size(11.5)
                        .font(segoe_ui())
                        .class(cosmic::theme::Text::Color(palette.text_secondary))
                        .into(),
                ])
                .spacing(8)
                .align_y(Vertical::Center),
            ))
            .width(Length::Fill)
            .height(Length::Fixed(if compact { row_h } else { 32.0 }))
            .padding([4, 10])
            .class(result_row_style(palette, clear_selected))
            .on_press(Message::ClearRecentFiles);
            rows.push(aero_tooltip(
                clear_btn,
                "Clear the recent documents list",
                widget::tooltip::Position::Top,
                palette,
            ));
        }
    } else {
        let apps = app.visible_browse_apps();
        if apps.is_empty() {
            let msg = if app.active_category == CategoryId::RecentApps {
                "No recently launched applications yet."
            } else {
                "No applications in this category."
            };
            rows.push(empty_placeholder(msg, palette));
        } else {
            for (idx, item) in apps.iter().enumerate() {
                let selected =
                    app.nav.column == FocusColumn::Results && app.nav.result_idx == idx;
                rows.push(view_app_row(
                    idx, item, selected, palette, row_h, show_desc, icon_px, false,
                ));
            }
        }
    }

    // Extra right inset keeps the hover/selection pill clear of the overlay scrollbar
    // (6px scroller + 2px margin) with a few px of breathing room.
    let list = scrollable(
        column::with_children(rows)
            .spacing(1)
            .padding(Padding {
                top: 5.0,
                right: RESULTS_RIGHT_INSET_PX,
                bottom: 5.0,
                left: 6.0,
            }),
    )
    .id(app.results_scroll_id.clone())
    .direction(Direction::Vertical(
        Scrollbar::new().width(6).scroller_width(6).margin(2),
    ))
    .on_scroll(|vp: Viewport| {
        Message::ScrollChanged(
            ScrollPane::Results,
            vp.absolute_offset().y,
            vp.bounds().height,
        )
    })
    .width(Length::Fill)
    .height(Length::Fill);

    container(list)
        .width(Length::Fill)
        .height(Length::Fill)
        .class(ContainerClass::custom(move |_| container::Style {
            background: Some(Background::Color(palette.col3_bg)),
            ..Default::default()
        }))
        .into()
}

const NORMAL_ICON_PX: u16 = 32;
const COMPACT_LIST_ICON_PX: u16 = 18;
/// Right padding of the right-column scrollable content (normal and compact modes).
const RESULTS_RIGHT_INSET_PX: f32 = 18.0;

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

fn empty_placeholder<'a>(msg: &'static str, palette: AeroPalette) -> Element<'a, Message> {
    container(
        widget::text::text(msg)
            .size(12.0)
            .font(segoe_ui())
            .class(cosmic::theme::Text::Color(palette.text_secondary)),
    )
    .width(Length::Fill)
    .padding([16, 12])
    .align_x(Horizontal::Center)
    .into()
}

#[allow(clippy::too_many_arguments)]
fn view_app_row<'a>(
    idx: usize,
    item: &'a AppItem,
    selected: bool,
    palette: AeroPalette,
    row_h: f32,
    show_desc: bool,
    icon_px: u16,
    show_shortcut_hint: bool,
) -> Element<'a, Message> {
    let icon = widget::icon::icon(item.icon_handle.clone()).size(icon_px);
    let title = widget::text::text(&item.name)
        .size(12.0)
        .font(if item.is_new {
            segoe_ui_semibold()
        } else {
            segoe_ui()
        })
        .wrapping(Wrapping::None)
        .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)))
        .class(cosmic::theme::Text::Color(palette.text_primary));

    let desc_str = item.description();
    let text_col: Element<'a, Message> = if show_desc && !desc_str.is_empty() {
        column::with_children(vec![
            title.into(),
            widget::text::text(desc_str)
                .size(10.5)
                .font(segoe_ui())
                .wrapping(Wrapping::None)
                .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)))
                .class(cosmic::theme::Text::Color(palette.text_secondary))
                .into(),
        ])
        .spacing(1)
        .width(Length::Fill)
        .into()
    } else {
        container(title).width(Length::Fill).into()
    };

    let mut row_children: Vec<Element<'a, Message>> = vec![icon.into(), text_col];
    if show_shortcut_hint && idx < 9 {
        row_children.push(
            widget::text::text(format!("Ctrl+{}", idx + 1))
                .size(9.5)
                .font(segoe_ui())
                .class(cosmic::theme::Text::Color(palette.text_disabled))
                .into(),
        );
    }

    let compact = icon_px != NORMAL_ICON_PX;
    let btn = widget::button::custom(center_in_row(
        row::with_children(row_children)
            .spacing(if compact { 8 } else { 10 })
            .align_y(Vertical::Center),
    ))
    .width(Length::Fill)
    .height(Length::Fixed(row_h))
    .padding(if compact { [2, 6] } else { [4, 8] })
    .class(result_row_style(palette, selected))
    .on_press(Message::LaunchCatalogApp {
        id: item.id.clone(),
        gpu: GpuPreference::Default,
        action: None,
    });

    let interactive = mouse_area(btn).on_right_press(Message::OpenAppContext(item.id.clone()));
    aero_tooltip(
        interactive,
        desc_str.to_string(),
        widget::tooltip::Position::Bottom,
        palette,
    )
}

fn view_recent_file_row<'a>(
    file: &'a RecentFile,
    selected: bool,
    palette: AeroPalette,
    row_h: f32,
    show_desc: bool,
    icon_px: u16,
) -> Element<'a, Message> {
    let icon = widget::icon::from_name(file.mime_type.replace('/', "-"))
        .prefer_svg(true)
        .size(icon_px)
        .fallback(Some(IconFallback::Names(vec![
            "text-x-generic".into(),
            "application-x-executable".into(),
        ])))
        .icon();

    let title = widget::text::text(&file.name)
        .size(12.0)
        .font(segoe_ui())
        .wrapping(Wrapping::None)
        .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)))
        .class(cosmic::theme::Text::Color(palette.text_primary));

    let text_col: Element<'a, Message> = if show_desc && !file.short_parent.is_empty() {
        column::with_children(vec![
            title.into(),
            widget::text::text(&file.short_parent)
                .size(10.5)
                .font(segoe_ui())
                .wrapping(Wrapping::None)
                .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)))
                .class(cosmic::theme::Text::Color(palette.text_secondary))
                .into(),
        ])
        .spacing(1)
        .width(Length::Fill)
        .into()
    } else {
        container(title).width(Length::Fill).into()
    };

    let compact = icon_px != NORMAL_ICON_PX;
    let btn = widget::button::custom(center_in_row(
        row::with_children(vec![icon.into(), text_col])
            .spacing(if compact { 8 } else { 10 })
            .align_y(Vertical::Center),
    ))
    .width(Length::Fill)
    .height(Length::Fixed(row_h))
    .padding(if compact { [2, 6] } else { [4, 8] })
    .class(result_row_style(palette, selected))
    .on_press(Message::OpenRecentFile(file.uri.clone()));

    let full_path = file.path.to_string_lossy().into_owned();
    let interactive =
        mouse_area(btn).on_right_press(Message::OpenRecentFileContext(file.uri.clone()));
    aero_tooltip(
        interactive,
        full_path,
        widget::tooltip::Position::Bottom,
        palette,
    )
}

fn view_search_result_row<'a>(
    app: &'a AeroStart,
    idx: usize,
    item: &'a pop_launcher::SearchResult,
    palette: AeroPalette,
    row_h: f32,
    show_desc: bool,
    icon_px: u16,
) -> Element<'a, Message> {
    let selected = app.nav.column == FocusColumn::Results && app.nav.result_idx == idx;

    // Open Wayland windows from `cosmic_toplevel` place window title in `description`
    // and app name in `name` (mirrors `cosmic-launcher/src/app.rs:1035-1039`).
    let (primary, secondary) = if item.window.is_some() {
        (&item.description, &item.name)
    } else {
        (&item.name, &item.description)
    };

    let icon_elem: Element<'a, Message> = match app.search_icons.get(idx).and_then(Option::as_ref) {
        Some(handle) => widget::icon::icon(handle.clone()).size(icon_px).into(),
        None => widget::icon::from_name("application-x-executable")
            .size(icon_px)
            .icon()
            .into(),
    };

    let primary_line = primary.lines().next().unwrap_or(primary);
    let secondary_line = secondary.lines().next().unwrap_or(secondary);

    let title = widget::text::text(primary_line)
        .size(12.0)
        .font(segoe_ui())
        .wrapping(Wrapping::None)
        .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)))
        .class(cosmic::theme::Text::Color(palette.text_primary));

    let text_col: Element<'a, Message> = if show_desc && !secondary_line.is_empty() {
        column::with_children(vec![
            title.into(),
            widget::text::text(secondary_line)
                .size(10.5)
                .font(segoe_ui())
                .wrapping(Wrapping::None)
                .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)))
                .class(cosmic::theme::Text::Color(palette.text_secondary))
                .into(),
        ])
        .spacing(1)
        .width(Length::Fill)
        .into()
    } else {
        container(title).width(Length::Fill).into()
    };

    let mut row_children: Vec<Element<'a, Message>> = vec![icon_elem, text_col];

    if let Some(Some(cat_handle)) = app.search_category_icons.get(idx) {
        row_children.push(
            container(widget::icon::icon(cat_handle.clone()).size(14))
                .align_y(Vertical::Center)
                .into(),
        );
    }

    if idx < 9 {
        row_children.push(
            widget::text::text(format!("Ctrl+{}", idx + 1))
                .size(9.5)
                .font(segoe_ui())
                .class(cosmic::theme::Text::Color(palette.text_disabled))
                .into(),
        );
    }

    let compact = icon_px != NORMAL_ICON_PX;
    let btn = widget::button::custom(center_in_row(
        row::with_children(row_children)
            .spacing(8)
            .align_y(Vertical::Center),
    ))
    .width(Length::Fill)
    .height(Length::Fixed(row_h))
    .padding(if compact { [2, 6] } else { [4, 8] })
    .class(result_row_style(palette, selected))
    .on_press(Message::ActivateSearchResult(idx));

    let tip = if !secondary.trim().is_empty() {
        format!("{primary}\n{secondary}")
    } else {
        primary.to_string()
    };

    let interactive = mouse_area(btn).on_right_press(Message::RequestSearchContext(idx));
    aero_tooltip(interactive, tip, widget::tooltip::Position::Bottom, palette)
}
