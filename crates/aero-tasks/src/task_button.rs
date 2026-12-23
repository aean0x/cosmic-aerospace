// SPDX-License-Identifier: GPL-3.0-only

use std::collections::HashMap;
use std::f32::consts::PI;
use std::sync::{LazyLock, Mutex};

use aero_common::color::{SKY_GLASS_PRESET, aero_palette};
use aero_common::context_menu::segoe_ui;
use aero_common::radial_glow::{render_hot_track_rgba, render_tile_glass_glow_rgba};
use cosmic::Element;
use cosmic::iced::alignment::{Horizontal, Vertical};
use cosmic::iced::border::Radius;
use cosmic::iced::gradient::{ColorStop, Linear};
use cosmic::iced::widget::{image, stack};
use cosmic::iced::{
    Background, Border, Color, Gradient, Length, Padding, Radians, Shadow, Vector,
};
use cosmic::theme::Container as ContainerClass;
use cosmic::widget::{self, column, container, mouse_area, row};

use crate::app::{Message, TaskGroup};

/// Position of a tile inside a same-program taskbar button group.
/// When uncollapsed (`CombineWhenFull` with room, or `NeverCombine`), multiple windows of the
/// same program render side-by-side inside ONE shared outer rounded Aero glass frame with `0px`
/// internal gap and a `1px` subtle vertical divider seam between adjacent tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TilePosition {
    Single,
    First,
    Middle,
    Last,
}

impl TilePosition {
    pub fn outer_radius(self) -> Radius {
        match self {
            Self::Single => Radius::from(2.0),
            Self::First => Radius::from([2.0, 0.0, 0.0, 2.0]),
            Self::Middle => Radius::from(0.0),
            Self::Last => Radius::from([0.0, 2.0, 2.0, 0.0]),
        }
    }

    pub fn inner_bevel_radius(self) -> Radius {
        match self {
            Self::Single => Radius::from(1.0),
            Self::First => Radius::from([1.0, 0.0, 0.0, 1.0]),
            Self::Middle => Radius::from(0.0),
            Self::Last => Radius::from([0.0, 1.0, 1.0, 0.0]),
        }
    }

    pub fn has_right_seam(self) -> bool {
        matches!(self, Self::First | Self::Middle)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeSeamKind {
    None,
    Subtle,
    FocusBoundary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileEdgeDecorations {
    pub left_seam: EdgeSeamKind,
    pub right_seam: EdgeSeamKind,
    pub focus_highlight_left: bool,
    pub focus_highlight_right: bool,
}

/// Computes symmetric left/right edge seams and inner focus highlights for a tile inside an
/// uncollapsed multi-window taskbar group.
///
/// At any boundary between an active tile and an inactive neighbor:
/// - The ACTIVE tile renders the 1px bright inner highlight right on its boundary edge.
/// - The INACTIVE tile renders the 1px dark focus-boundary seam right on its facing edge
///   (over the inactive tile darker background) so both sides of a focused tile are
///   pixel-symmetric and equally crisp.
/// Between two inactive (or two active) neighbors, only the left tile draws a single subtle
/// 1px right seam so we never get double-thick seams.
pub fn tile_edge_decorations(
    tile_pos: TilePosition,
    active: bool,
    left_neighbor_active: bool,
    right_neighbor_active: bool,
) -> TileEdgeDecorations {
    let has_left_neighbor = matches!(tile_pos, TilePosition::Middle | TilePosition::Last);
    let has_right_neighbor = tile_pos.has_right_seam();

    let left_seam = if has_left_neighbor && !active && left_neighbor_active {
        EdgeSeamKind::FocusBoundary
    } else {
        EdgeSeamKind::None
    };

    let right_seam = if has_right_neighbor {
        if !active && right_neighbor_active {
            EdgeSeamKind::FocusBoundary
        } else if active && !right_neighbor_active {
            EdgeSeamKind::None
        } else {
            EdgeSeamKind::Subtle
        }
    } else {
        EdgeSeamKind::None
    };

    let focus_highlight_left = has_left_neighbor && active && !left_neighbor_active;
    let focus_highlight_right = has_right_neighbor && active && !right_neighbor_active;

    TileEdgeDecorations {
        left_seam,
        right_seam,
        focus_highlight_left,
        focus_highlight_right,
    }
}

pub struct ButtonSpec {
    pub slot_idx: usize,
    pub group_idx: usize,
    pub win_idx: Option<usize>,
    pub tile_pos: TilePosition,
    pub anchor_x: i32,
    pub btn_width: f32,
    pub btn_height: f32,
    pub icon_size: u16,
    pub label_font_size: f32,
    pub label: Option<String>,
    pub running: bool,
    pub active: bool,
    pub left_neighbor_active: bool,
    pub right_neighbor_active: bool,
    pub grouped_sliver: bool,
    pub hovered_cursor_x: Option<f32>,
    pub launching: bool,
    pub flash_intensity: f32,
    pub urgent_intensity: f32,
    pub is_dragging: bool,
}

fn tile_glass_glow_handle(width: u32, height: u32, active: bool) -> image::Handle {
    static CACHE: LazyLock<Mutex<HashMap<(u32, u32, bool), image::Handle>>> =
        LazyLock::new(|| Mutex::new(HashMap::new()));
    let key = (width, height, active);
    if let Ok(mut map) = CACHE.lock() {
        if let Some(handle) = map.get(&key) {
            return handle.clone();
        }
        if map.len() >= 32 {
            map.clear();
        }
        let rgba = render_tile_glass_glow_rgba(width, height, active);
        let handle = image::Handle::from_rgba(width, height, rgba);
        map.insert(key, handle.clone());
        return handle;
    }
    let rgba = render_tile_glass_glow_rgba(width, height, active);
    image::Handle::from_rgba(width, height, rgba)
}

fn hot_track_glow_handle(
    width: u32,
    height: u32,
    cursor_x_norm: f32,
    rgb: [u8; 3],
    intensity: f32,
) -> image::Handle {
    static CACHE: LazyLock<Mutex<HashMap<(u32, u32, u8, [u8; 3], u8), image::Handle>>> =
        LazyLock::new(|| Mutex::new(HashMap::new()));
    let cx_q = (cursor_x_norm.clamp(0.0, 1.0) * 16.0).round() as u8;
    let int_q = (intensity.clamp(0.0, 1.0) * 32.0).round() as u8;
    let key = (width, height, cx_q, rgb, int_q);
    if let Ok(mut map) = CACHE.lock() {
        if let Some(handle) = map.get(&key) {
            return handle.clone();
        }
        if map.len() >= 128 {
            map.clear();
        }
        let rgba = render_hot_track_rgba(
            width,
            height,
            cx_q as f32 / 16.0,
            rgb,
            int_q as f32 / 32.0,
        );
        let handle = image::Handle::from_rgba(width, height, rgba);
        map.insert(key, handle.clone());
        return handle;
    }
    let rgba = render_hot_track_rgba(width, height, cursor_x_norm, rgb, intensity);
    image::Handle::from_rgba(width, height, rgba)
}

fn rgb8_rgba(rgb: [u8; 3], alpha: f32) -> Color {
    Color::from_rgba(
        rgb[0] as f32 / 255.0,
        rgb[1] as f32 / 255.0,
        rgb[2] as f32 / 255.0,
        alpha,
    )
}

fn mix_rgb8(a: [u8; 3], b: [u8; 3], t: f32, alpha: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    Color::from_rgba(
        (a[0] as f32 * inv + b[0] as f32 * t) / 255.0,
        (a[1] as f32 * inv + b[1] as f32 * t) / 255.0,
        (a[2] as f32 * inv + b[2] as f32 * t) / 255.0,
        alpha,
    )
}

fn vertical_gradient(stops: [(f32, Color); 3]) -> Background {
    Background::Gradient(Gradient::Linear(Linear::new(Radians(PI)).add_stops([
        ColorStop {
            offset: stops[0].0,
            color: stops[0].1,
        },
        ColorStop {
            offset: stops[1].0,
            color: stops[1].1,
        },
        ColorStop {
            offset: stops[2].0,
            color: stops[2].1,
        },
    ])))
}

fn running_glass_background() -> Background {
    vertical_gradient([
        (0.00, Color::from_rgba(1.00, 1.00, 1.00, 0.22)),
        (
            0.48,
            mix_rgb8(SKY_GLASS_PRESET.rgb, [0xFF, 0xFF, 0xFF], 0.68, 0.12),
        ),
        (
            1.00,
            mix_rgb8(SKY_GLASS_PRESET.rgb, [0x00, 0x00, 0x00], 0.74, 0.18),
        ),
    ])
}

fn urgent_outer_border_color() -> Color {
    mix_rgb8(
        aero_palette::ATTENTION_PUMPKIN_RGB,
        [0x00, 0x00, 0x00],
        0.52,
        0.76,
    )
}

fn urgent_inner_bevel_color(alpha: f32) -> Color {
    mix_rgb8(
        aero_palette::ATTENTION_PUMPKIN_RGB,
        [0xFF, 0xFF, 0xFF],
        0.62,
        alpha,
    )
}
fn drag_outer_border_color() -> Color {
    mix_rgb8(SKY_GLASS_PRESET.rgb, [0xFF, 0xFF, 0xFF], 0.58, 0.92)
}

fn drag_border_glow_shadow() -> Shadow {
    Shadow {
        color: mix_rgb8(SKY_GLASS_PRESET.rgb, [0xFF, 0xFF, 0xFF], 0.45, 0.54),
        offset: Vector::new(0.0, 0.0),
        blur_radius: 6.0,
    }
}

fn drag_top_gloss_background() -> Background {
    vertical_gradient([
        (0.00, Color::from_rgba(1.00, 1.00, 1.00, 0.44)),
        (0.55, Color::from_rgba(1.00, 1.00, 1.00, 0.16)),
        (1.00, Color::from_rgba(1.00, 1.00, 1.00, 0.00)),
    ])
}

fn pill_background(
    active: bool,
    running: bool,
    hovered: bool,
    flashing: bool,
    launching: bool,
    urgent_intensity: f32,
    is_dragging: bool,
) -> Option<Background> {
    if is_dragging {
        // Elevated frosted luminescent Evolved Aero glass while dragging in the foreground:
        // brighter top gloss, higher-opacity white/Sky frost wash, stronger lower luminance.
        Some(vertical_gradient([
            (0.00, Color::from_rgba(1.00, 1.00, 1.00, 0.84)),
            (
                0.45,
                mix_rgb8(SKY_GLASS_PRESET.rgb, [0xFF, 0xFF, 0xFF], 0.78, 0.58),
            ),
            (
                1.00,
                mix_rgb8(SKY_GLASS_PRESET.rgb, [0xFF, 0xFF, 0xFF], 0.56, 0.62),
            ),
        ]))
    } else if urgent_intensity > 0.01 && !active {
        let u = urgent_intensity.clamp(0.0, 1.0);
        Some(vertical_gradient([
            (
                0.00,
                mix_rgb8(
                    aero_palette::ATTENTION_PUMPKIN_RGB,
                    [0xFF, 0xFF, 0xFF],
                    0.36,
                    0.42 + 0.46 * u,
                ),
            ),
            (
                0.45,
                rgb8_rgba(aero_palette::ATTENTION_PUMPKIN_RGB, 0.40 + 0.44 * u),
            ),
            (
                1.00,
                mix_rgb8(
                    aero_palette::ATTENTION_PUMPKIN_RGB,
                    [0xFF, 0xFF, 0xFF],
                    0.14,
                    0.42 + 0.42 * u,
                ),
            ),
        ]))
    } else if active {
        Some(vertical_gradient([
            (0.00, Color::from_rgba(1.00, 1.00, 1.00, 0.48)),
            (
                0.48,
                mix_rgb8(SKY_GLASS_PRESET.rgb, [0xFF, 0xFF, 0xFF], 0.74, 0.26),
            ),
            (
                1.00,
                mix_rgb8(SKY_GLASS_PRESET.rgb, [0xFF, 0xFF, 0xFF], 0.56, 0.34),
            ),
        ]))
    } else if launching {
        Some(vertical_gradient([
            (0.00, Color::from_rgba(1.00, 1.00, 1.00, 0.42)),
            (
                0.45,
                mix_rgb8(SKY_GLASS_PRESET.rgb, [0xFF, 0xFF, 0xFF], 0.76, 0.22),
            ),
            (
                1.00,
                mix_rgb8(SKY_GLASS_PRESET.rgb, [0xFF, 0xFF, 0xFF], 0.58, 0.26),
            ),
        ]))
    } else if running {
        Some(running_glass_background())
    } else if hovered || flashing {
        Some(vertical_gradient([
            (0.00, Color::from_rgba(1.00, 1.00, 1.00, 0.42)),
            (
                0.45,
                mix_rgb8(SKY_GLASS_PRESET.rgb, [0xFF, 0xFF, 0xFF], 0.76, 0.22),
            ),
            (
                1.00,
                mix_rgb8(SKY_GLASS_PRESET.rgb, [0xFF, 0xFF, 0xFF], 0.58, 0.26),
            ),
        ]))
    } else {
        None
    }
}

pub fn view_task_button<'a>(group: &'a TaskGroup, spec: ButtonSpec) -> Element<'a, Message> {
    let running = spec.running;
    let active = spec.active;
    let is_hovered = spec.hovered_cursor_x.is_some();
    let flashing = spec.flash_intensity > 0.01;
    let launching = spec.launching;
    let urgent = spec.urgent_intensity > 0.01 && !active;
    let is_dragging = spec.is_dragging;
    let show_glass = running || is_hovered || flashing || launching || urgent || is_dragging;
    let grouped = spec.grouped_sliver;
    let tile_pos = spec.tile_pos;
    let sliver_width = 5.0_f32;
    let btn_width = spec.btn_width;
    let btn_height = spec.btn_height;
    let main_width = if grouped {
        (btn_width - sliver_width).max(20.0)
    } else {
        btn_width
    };
    let urgent_intensity = spec.urgent_intensity;

    let icon_widget: Element<'a, Message> = widget::icon::from_name(group.icon_name.as_str())
        .size(spec.icon_size)
        .fallback(Some(widget::icon::IconFallback::Names(vec![
            "utilities-terminal".into(),
            "application-x-executable".into(),
        ])))
        .icon()
        .into();

    let content_layer: Element<'a, Message> = if let Some(title) = spec.label {
        let font_sz = spec.label_font_size;
        let halo_lbl = container(
            widget::text::text(title.clone())
                .size(font_sz)
                .font(segoe_ui())
                .wrapping(cosmic::iced::core::text::Wrapping::None)
                .ellipsize(cosmic::iced::core::text::Ellipsize::End(
                    cosmic::iced::core::text::EllipsizeHeightLimit::Lines(1),
                ))
                .class(cosmic::theme::Text::Color(Color::from_rgba(
                    0.0, 0.0, 0.0, 0.14,
                )))
                .width(Length::Fill),
        )
        .padding(Padding::new(0.0).top(0.5).left(0.5))
        .width(Length::Fill);
        let shadow_lbl = container(
            widget::text::text(title.clone())
                .size(font_sz)
                .font(segoe_ui())
                .wrapping(cosmic::iced::core::text::Wrapping::None)
                .ellipsize(cosmic::iced::core::text::Ellipsize::End(
                    cosmic::iced::core::text::EllipsizeHeightLimit::Lines(1),
                ))
                .class(cosmic::theme::Text::Color(Color::from_rgba(
                    0.0, 0.0, 0.0, 0.36,
                )))
                .width(Length::Fill),
        )
        .padding(Padding::new(0.0).top(1.0))
        .width(Length::Fill);
        let fg_alpha = if active { 0.96 } else { 0.92 };
        let fg_lbl = widget::text::text(title)
            .size(font_sz)
            .font(segoe_ui())
            .wrapping(cosmic::iced::core::text::Wrapping::None)
            .ellipsize(cosmic::iced::core::text::Ellipsize::End(
                cosmic::iced::core::text::EllipsizeHeightLimit::Lines(1),
            ))
            .class(cosmic::theme::Text::Color(Color::from_rgba(
                1.0, 1.0, 1.0, fg_alpha,
            )))
            .width(Length::Fill);
        let title_stack =
            stack(vec![halo_lbl.into(), shadow_lbl.into(), fg_lbl.into()]).width(Length::Fill);
        container(
            row::with_children(vec![icon_widget, title_stack.into()])
                .spacing(6)
                .align_y(Vertical::Center),
        )
        .width(Length::Fixed(main_width))
        .height(Length::Fixed(btn_height))
        .padding([0, 8, 0, 7])
        .align_y(Vertical::Center)
        .into()
    } else {
        container(icon_widget)
            .width(Length::Fixed(main_width))
            .height(Length::Fixed(btn_height))
            .align_x(Horizontal::Center)
            .align_y(Vertical::Center)
            .into()
    };

    // 1. Outer glass pill with TilePosition-aware rounded corners (0px internal gap for shared frames)
    let outer_radius = tile_pos.outer_radius();
    let outer_border_color = if is_dragging {
        drag_outer_border_color()
    } else if urgent {
        urgent_outer_border_color()
    } else {
        Color::from_rgba(0.0, 0.0, 0.0, 0.58)
    };
    let base = container(widget::space::horizontal())
        .width(Length::Fixed(main_width))
        .height(Length::Fixed(btn_height))
        .class(ContainerClass::custom(move |_| {
            let bg = pill_background(
                active,
                running,
                is_hovered,
                flashing,
                launching,
                urgent_intensity,
                is_dragging,
            );
            container::Style {
                background: bg,
                border: Border {
                    color: outer_border_color,
                    width: if show_glass && tile_pos == TilePosition::Single {
                        1.0
                    } else {
                        0.0
                    },
                    radius: outer_radius,
                },
                shadow: if is_dragging && tile_pos == TilePosition::Single {
                    drag_border_glow_shadow()
                } else {
                    Shadow::default()
                },
                ..Default::default()
            }
        }));

    // 2. Hot-track / active / launch-flash / urgent radial glow layers
    let mut layers: Vec<Element<'a, Message>> = vec![base.into()];
    let w_u32 = (main_width.round() as u32).max(1);
    let h_u32 = (btn_height.round() as u32).max(1);

    if is_dragging {
        // Pure vector upper-half Aero top-gloss wash for foreground drag elevation (zero bitmaps).
        let gloss_h = (btn_height * 0.48).max(1.0);
        let gloss_radius = match tile_pos {
            TilePosition::Single => Radius::from([1.0, 1.0, 0.0, 0.0]),
            TilePosition::First => Radius::from([1.0, 0.0, 0.0, 0.0]),
            TilePosition::Middle => Radius::from(0.0),
            TilePosition::Last => Radius::from([0.0, 1.0, 0.0, 0.0]),
        };
        let gloss = container(widget::space::horizontal())
            .width(Length::Fixed((main_width - 2.0).max(1.0)))
            .height(Length::Fixed(gloss_h))
            .class(ContainerClass::custom(move |_| container::Style {
                background: Some(drag_top_gloss_background()),
                border: Border {
                    radius: gloss_radius,
                    ..Default::default()
                },
                ..Default::default()
            }));
        layers.push(
            container(gloss)
                .width(Length::Fixed(main_width))
                .height(Length::Fixed(btn_height))
                .padding(Padding::new(0.0).top(1.0))
                .align_x(Horizontal::Center)
                .align_y(Vertical::Top)
                .into(),
        );
    } else if urgent {
        let handle = hot_track_glow_handle(
            w_u32,
            h_u32,
            0.5,
            aero_palette::ATTENTION_PUMPKIN_RGB,
            (0.40 + 0.55 * urgent_intensity).clamp(0.0, 1.0),
        );
        layers.push(
            image(handle)
                .width(Length::Fixed(main_width))
                .height(Length::Fixed(btn_height))
                .into(),
        );
    } else if let Some(cx_norm) = spec.hovered_cursor_x {
        let handle = hot_track_glow_handle(w_u32, h_u32, cx_norm, group.dominant_rgb, 0.92);
        layers.push(
            image(handle)
                .width(Length::Fixed(main_width))
                .height(Length::Fixed(btn_height))
                .into(),
        );
    } else if launching {
        let handle = hot_track_glow_handle(w_u32, h_u32, 0.5, group.dominant_rgb, 0.85);
        layers.push(
            image(handle)
                .width(Length::Fixed(main_width))
                .height(Length::Fixed(btn_height))
                .into(),
        );
    } else if running {
        let glow_handle = tile_glass_glow_handle(w_u32, h_u32, active);
        layers.push(
            image(glow_handle)
                .width(Length::Fixed(main_width))
                .height(Length::Fixed(btn_height))
                .into(),
        );
    }

    // Win7 radial light-blue/white launch flash pulse (~650ms ease-out)
    if flashing {
        let handle = hot_track_glow_handle(
            w_u32,
            h_u32,
            0.5,
            SKY_GLASS_PRESET.rgb,
            (spec.flash_intensity * 0.96).clamp(0.0, 1.0),
        );
        layers.push(
            image(handle)
                .width(Length::Fixed(main_width))
                .height(Length::Fixed(btn_height))
                .into(),
        );
    }

    // 3. Inner 1px bright white bevel, inset 1px from the outer edge (only on Single tiles;
    //    multi-tile shared frames render one continuous outer dark border + white bevel around
    //    the entire group and a subtle 1px vertical seam between adjacent tiles!)
    if show_glass && tile_pos == TilePosition::Single {
        let bevel_color = if is_dragging {
            Color::from_rgba(1.0, 1.0, 1.0, 0.94)
        } else if urgent {
            urgent_inner_bevel_color(0.65 + 0.25 * urgent_intensity)
        } else {
            let bevel_alpha = if flashing {
                (0.55 + 0.40 * spec.flash_intensity).min(0.95)
            } else if active {
                0.80
            } else if launching {
                0.72
            } else {
                0.46
            };
            Color::from_rgba(1.0, 1.0, 1.0, bevel_alpha)
        };
        let bevel_radius = tile_pos.inner_bevel_radius();
        let bevel = container(widget::space::horizontal())
            .width(Length::Fixed((main_width - 2.0).max(1.0)))
            .height(Length::Fixed((btn_height - 2.0).max(1.0)))
            .class(ContainerClass::custom(move |_| container::Style {
                border: Border {
                    color: bevel_color,
                    width: 1.0,
                    radius: bevel_radius,
                },
                ..Default::default()
            }));
        layers.push(
            container(bevel)
                .width(Length::Fixed(main_width))
                .height(Length::Fixed(btn_height))
                .align_x(Horizontal::Center)
                .align_y(Vertical::Center)
                .into(),
        );
    } else if show_glass {
        let edges = tile_edge_decorations(
            tile_pos,
            active,
            spec.left_neighbor_active,
            spec.right_neighbor_active,
        );

        let push_seam =
            |layers: &mut Vec<Element<'a, Message>>, kind: EdgeSeamKind, align: Horizontal| {
                let (seam_bg, seam_h) = match kind {
                    EdgeSeamKind::None => return,
                    EdgeSeamKind::FocusBoundary => (
                        vertical_gradient([
                            (0.00, Color::from_rgba(0.0, 0.0, 0.0, 0.24)),
                            (0.50, Color::from_rgba(0.0, 0.0, 0.0, 0.34)),
                            (1.00, Color::from_rgba(0.0, 0.0, 0.0, 0.26)),
                        ]),
                        (btn_height - 2.0).max(1.0),
                    ),
                    EdgeSeamKind::Subtle => (
                        vertical_gradient([
                            (0.00, Color::from_rgba(0.0, 0.0, 0.0, 0.07)),
                            (0.50, Color::from_rgba(0.0, 0.0, 0.0, 0.16)),
                            (1.00, Color::from_rgba(0.0, 0.0, 0.0, 0.09)),
                        ]),
                        (btn_height - 6.0).max(1.0),
                    ),
                };
                let seam = container(widget::space::horizontal())
                    .width(Length::Fixed(1.0))
                    .height(Length::Fixed(seam_h))
                    .class(ContainerClass::custom(move |_| container::Style {
                        background: Some(seam_bg),
                        ..Default::default()
                    }));
                layers.push(
                    container(seam)
                        .width(Length::Fixed(main_width))
                        .height(Length::Fixed(btn_height))
                        .align_x(align)
                        .align_y(Vertical::Center)
                        .into(),
                );
            };

        push_seam(&mut layers, edges.left_seam, Horizontal::Left);
        push_seam(&mut layers, edges.right_seam, Horizontal::Right);

        let push_focus_hl = |layers: &mut Vec<Element<'a, Message>>, align: Horizontal| {
            let hl_bg = vertical_gradient([
                (0.00, Color::from_rgba(1.0, 1.0, 1.0, 0.72)),
                (0.50, Color::from_rgba(1.0, 1.0, 1.0, 0.56)),
                (1.00, Color::from_rgba(1.0, 1.0, 1.0, 0.38)),
            ]);
            let hl = container(widget::space::horizontal())
                .width(Length::Fixed(1.0))
                .height(Length::Fixed((btn_height - 2.0).max(1.0)))
                .class(ContainerClass::custom(move |_| container::Style {
                    background: Some(hl_bg),
                    ..Default::default()
                }));
            layers.push(
                container(hl)
                    .width(Length::Fixed(main_width))
                    .height(Length::Fixed(btn_height))
                    .align_x(align)
                    .align_y(Vertical::Center)
                    .into(),
            );
        };

        if edges.focus_highlight_left {
            push_focus_hl(&mut layers, Horizontal::Left);
        }
        if edges.focus_highlight_right {
            push_focus_hl(&mut layers, Horizontal::Right);
        }
        if active {
            let top_hl = container(widget::space::horizontal())
                .width(Length::Fixed(main_width))
                .height(Length::Fixed(1.0))
                .class(ContainerClass::custom(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.42))),
                    ..Default::default()
                }));
            layers.push(
                container(top_hl)
                    .width(Length::Fixed(main_width))
                    .height(Length::Fixed(btn_height))
                    .padding(Padding::new(0.0).top(1.0))
                    .align_x(Horizontal::Center)
                    .align_y(Vertical::Top)
                    .into(),
            );
        }
    }

    // 4. Crisp icon (and title when expanded or labeled-collapsed)
    layers.push(content_layer);

    let pill = stack(layers)
        .width(Length::Fixed(main_width))
        .height(Length::Fixed(btn_height));

    let button: Element<'a, Message> = if grouped {
        let sliver_glass = container(widget::space::horizontal())
            .width(Length::Fixed(sliver_width - 1.0))
            .height(Length::Fixed((btn_height - 2.0).max(1.0)))
            .class(ContainerClass::custom(move |_| {
                let bg = pill_background(
                    active,
                    running,
                    is_hovered,
                    flashing,
                    launching,
                    urgent_intensity,
                    is_dragging,
                )
                .unwrap_or_else(running_glass_background);
                container::Style {
                    background: Some(bg),
                    ..Default::default()
                }
            }));
        let sliver_bevel = container(widget::space::horizontal())
            .width(Length::Fixed((sliver_width - 3.0).max(1.0)))
            .height(Length::Fixed((btn_height - 4.0).max(1.0)))
            .class(ContainerClass::custom(move |_| container::Style {
                border: Border {
                    color: if is_dragging {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.94)
                    } else if urgent {
                        urgent_inner_bevel_color(0.65 + 0.25 * urgent_intensity)
                    } else {
                        Color::from_rgba(1.0, 1.0, 1.0, if active { 0.80 } else { 0.46 })
                    },
                    width: 1.0,
                    radius: Radius::from([0.0, 1.0, 1.0, 0.0]),
                },
                ..Default::default()
            }));
        let sliver_middle = row::with_children(vec![
            stack(vec![
                sliver_glass.into(),
                container(sliver_bevel)
                    .width(Length::Fixed(sliver_width - 1.0))
                    .height(Length::Fixed((btn_height - 2.0).max(1.0)))
                    .align_x(Horizontal::Center)
                    .align_y(Vertical::Center)
                    .into(),
            ])
            .width(Length::Fixed(sliver_width - 1.0))
            .height(Length::Fixed((btn_height - 2.0).max(1.0)))
            .into(),
            container(widget::space::horizontal())
                .width(Length::Fixed(1.0))
                .height(Length::Fixed((btn_height - 2.0).max(1.0)))
                .class(ContainerClass::custom(move |_| container::Style {
                    background: Some(
                        if is_dragging {
                            drag_outer_border_color()
                        } else {
                            Color::from_rgba(0.0, 0.0, 0.0, 0.58)
                        }
                        .into(),
                    ),
                    ..Default::default()
                }))
                .into(),
        ])
        .spacing(0)
        .width(Length::Fixed(sliver_width))
        .height(Length::Fixed((btn_height - 2.0).max(1.0)));

        let sliver = column::with_children(vec![
            container(widget::space::horizontal())
                .width(Length::Fixed(sliver_width))
                .height(Length::Fixed(1.0))
                .class(ContainerClass::custom(move |_| container::Style {
                    background: Some(
                        if is_dragging {
                            drag_outer_border_color()
                        } else {
                            Color::from_rgba(0.0, 0.0, 0.0, 0.58)
                        }
                        .into(),
                    ),
                    ..Default::default()
                }))
                .into(),
            sliver_middle.into(),
            container(widget::space::horizontal())
                .width(Length::Fixed(sliver_width))
                .height(Length::Fixed(1.0))
                .class(ContainerClass::custom(move |_| container::Style {
                    background: Some(
                        if is_dragging {
                            drag_outer_border_color()
                        } else {
                            Color::from_rgba(0.0, 0.0, 0.0, 0.58)
                        }
                        .into(),
                    ),
                    ..Default::default()
                }))
                .into(),
        ])
        .spacing(0)
        .width(Length::Fixed(sliver_width))
        .height(Length::Fixed(btn_height));

        row::with_children(vec![pill.into(), sliver.into()])
            .spacing(0)
            .align_y(Vertical::Center)
            .into()
    } else {
        pill.into()
    };

    if is_dragging {
        return button;
    }

    let slot_idx = spec.slot_idx;
    let group_idx = spec.group_idx;
    let win_idx = spec.win_idx;
    let anchor_x = spec.anchor_x;
    let btn_w_i32 = btn_width.round() as i32;

    mouse_area(button)
        .on_enter(Message::HoverEnter {
            slot_idx,
            group_idx,
            win_idx,
            anchor_x,
            btn_w: btn_w_i32,
        })
        .on_exit(Message::HoverExit(slot_idx))
        .on_move(move |pt| {
            let norm = (pt.x / btn_width.max(1.0)).clamp(0.0, 1.0);
            Message::HoverMove {
                slot_idx,
                group_idx,
                win_idx,
                anchor_x,
                btn_w: btn_w_i32,
                x_norm: norm,
                local_x: pt.x,
            }
        })
        .on_press(Message::ButtonPress {
            group_idx,
            win_idx,
            anchor_x,
            btn_w: btn_w_i32,
        })
        .on_middle_press(Message::LaunchNewInstance(group_idx))
        .on_right_press(Message::OpenJumpList {
            group_idx,
            win_idx,
            anchor_x,
            btn_w: btn_w_i32,
        })
        .on_scroll(move |delta| Message::ScrollGroup { group_idx, delta })
        .into()
}

/// Wraps two or more uncollapsed tiles of the same program into ONE shared Windows 7 rounded
/// Aero glass frame (1px dark outer hairline + 1px bright white inner bevel + 0px internal gap).
pub fn wrap_shared_group_frame<'a>(
    tiles: Vec<Element<'a, Message>>,
    total_width: f32,
    height: f32,
    any_active: bool,
    any_urgent: bool,
    is_dragging: bool,
) -> Element<'a, Message> {
    let tiles_row = row::with_children(tiles)
        .spacing(0)
        .align_y(Vertical::Center);
    let inner_w = (total_width - 2.0).max(1.0);
    let inner_h = (height - 2.0).max(1.0);

    let outer_color = if is_dragging {
        drag_outer_border_color()
    } else if any_urgent {
        urgent_outer_border_color()
    } else {
        Color::from_rgba(0.0, 0.0, 0.0, 0.58)
    };
    let bevel_color = if is_dragging {
        Color::from_rgba(1.0, 1.0, 1.0, 0.94)
    } else if any_urgent {
        urgent_inner_bevel_color(0.80)
    } else if any_active {
        Color::from_rgba(1.0, 1.0, 1.0, 0.56)
    } else {
        Color::from_rgba(1.0, 1.0, 1.0, 0.46)
    };

    let bevel = container(widget::space::horizontal())
        .width(Length::Fixed(inner_w))
        .height(Length::Fixed(inner_h))
        .class(ContainerClass::custom(move |_| container::Style {
            border: Border {
                color: bevel_color,
                width: 1.0,
                radius: Radius::from(1.0),
            },
            ..Default::default()
        }));

    let outer = container(widget::space::horizontal())
        .width(Length::Fixed(total_width))
        .height(Length::Fixed(height))
        .class(ContainerClass::custom(move |_| container::Style {
            border: Border {
                color: outer_color,
                width: 1.0,
                radius: Radius::from(2.0),
            },
            shadow: if is_dragging {
                drag_border_glow_shadow()
            } else {
                Shadow::default()
            },
            ..Default::default()
        }));

    stack(vec![
        tiles_row.into(),
        container(bevel)
            .width(Length::Fixed(total_width))
            .height(Length::Fixed(height))
            .align_x(Horizontal::Center)
            .align_y(Vertical::Center)
            .into(),
        outer.into(),
    ])
    .width(Length::Fixed(total_width))
    .height(Length::Fixed(height))
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn middle_focused_group_borders_are_pixel_symmetric() {
        let first = tile_edge_decorations(TilePosition::First, false, false, true);
        let middle = tile_edge_decorations(TilePosition::Middle, true, false, false);
        let last = tile_edge_decorations(TilePosition::Last, false, true, false);

        assert_eq!(first.left_seam, EdgeSeamKind::None);
        assert_eq!(first.right_seam, EdgeSeamKind::FocusBoundary);
        assert!(middle.focus_highlight_left);
        assert_eq!(middle.left_seam, EdgeSeamKind::None);

        assert!(middle.focus_highlight_right);
        assert_eq!(middle.right_seam, EdgeSeamKind::None);
        assert_eq!(last.left_seam, EdgeSeamKind::FocusBoundary);
        assert_eq!(last.right_seam, EdgeSeamKind::None);
    }

    #[test]
    fn first_or_last_focused_and_unfocused_groups_never_double_seam() {
        let first = tile_edge_decorations(TilePosition::First, true, false, false);
        let middle = tile_edge_decorations(TilePosition::Middle, false, true, false);
        let last = tile_edge_decorations(TilePosition::Last, false, false, false);
        assert!(first.focus_highlight_right);
        assert_eq!(first.right_seam, EdgeSeamKind::None);
        assert_eq!(middle.left_seam, EdgeSeamKind::FocusBoundary);
        assert_eq!(middle.right_seam, EdgeSeamKind::Subtle);
        assert_eq!(last.left_seam, EdgeSeamKind::None);

        let first = tile_edge_decorations(TilePosition::First, false, false, false);
        let middle = tile_edge_decorations(TilePosition::Middle, false, false, true);
        let last = tile_edge_decorations(TilePosition::Last, true, false, false);
        assert_eq!(first.right_seam, EdgeSeamKind::Subtle);
        assert_eq!(middle.left_seam, EdgeSeamKind::None);
        assert_eq!(middle.right_seam, EdgeSeamKind::FocusBoundary);
        assert!(last.focus_highlight_left);
        assert_eq!(last.left_seam, EdgeSeamKind::None);

        let first = tile_edge_decorations(TilePosition::First, false, false, false);
        let middle = tile_edge_decorations(TilePosition::Middle, false, false, false);
        let last = tile_edge_decorations(TilePosition::Last, false, false, false);
        assert_eq!(first.right_seam, EdgeSeamKind::Subtle);
        assert_eq!(middle.left_seam, EdgeSeamKind::None);
        assert_eq!(middle.right_seam, EdgeSeamKind::Subtle);
        assert_eq!(last.left_seam, EdgeSeamKind::None);
    }
}
