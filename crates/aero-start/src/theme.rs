// SPDX-License-Identifier: GPL-3.0-only

use std::f32::consts::PI;
use std::time::Duration;

use aero_common::color::{SKY_GLASS_PRESET, aero_palette};
use aero_common::context_menu::{segoe_ui, segoe_ui_semibold};
use aero_common::dwm::glass_overlay_stops;
use cosmic::Element;
use cosmic::iced::border::Radius;
use cosmic::iced::gradient::{ColorStop, Linear};
use cosmic::iced::mouse;
use cosmic::iced::widget::{canvas, image, stack};
use cosmic::iced::{
    Background, Border, Color, Gradient, Length, Point, Radians, Rectangle, Shadow, Vector,
};
use cosmic::theme::{
    Button as ButtonClass, Container as ContainerClass, TextInput as TextInputClass,
};
use cosmic::widget::button::Style as ButtonStyle;
use cosmic::widget::{self, container};

use crate::app::Message;

/// Matches `patches/cosmic-comp/0001-aero-glass-blur-and-reflection.patch` (`aero_corner_glow.frag:79`).
pub const AERO_CORNER_GLOW_INTENSITY: f32 = 0.62;
/// Focused-window corner glow opacity in `cosmic-comp` (`0001:870`).
pub const AERO_CORNER_GLOW_ACTIVE_ALPHA: f32 = 0.80;

/// Crisp 16x16 inline silver-white cogwheel SVG so Settings button never falls back to a blurry bitmap.
pub const COGWHEEL_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none">
  <path d="M6.8 1.4h2.4l.4 1.8a5.1 5.1 0 0 1 1.2.5l1.6-1 1.7 1.7-1 1.6c.2.4.4.8.5 1.2l1.8.4v2.4l-1.8.4c-.1.4-.3.8-.5 1.2l1 1.6-1.7 1.7-1.6-1c-.4.2-.8.4-1.2.5l-.4 1.8H6.8l-.4-1.8a5.1 5.1 0 0 1-1.2-.5l-1.6 1-1.7-1.7 1-1.6a5.1 5.1 0 0 1-.5-1.2L.6 9.2V6.8l1.8-.4c.1-.4.3-.8.5-1.2l-1-1.6 1.7-1.7 1.6 1c.4-.2.8-.4 1.2-.5l.4-1.8ZM8 5.4a2.6 2.6 0 1 0 0 5.2 2.6 2.6 0 0 0 0-5.2Z" fill="#eef5fc" fill-rule="evenodd" stroke="#18222c" stroke-opacity="0.45" stroke-width="0.65" stroke-linejoin="round"/>
</svg>"##;

pub fn rgb8(rgb: [u8; 3]) -> Color {
    Color::from_rgb8(rgb[0], rgb[1], rgb[2])
}

pub fn rgb8_rgba(rgb: [u8; 3], alpha: f32) -> Color {
    Color::from_rgba(
        rgb[0] as f32 / 255.0,
        rgb[1] as f32 / 255.0,
        rgb[2] as f32 / 255.0,
        alpha,
    )
}

/// Pre-decoded mirrored top-left and top-right focused-window Aero corner glow textures.
/// Loaded from bundled `framecornereffect.png` (identical to `cosmic-comp` focused windows)
/// with a procedural Win7 radial corner-bloom fallback when assets are absent.
pub struct CornerGlowSprites {
    pub top_left: image::Handle,
    pub top_right: image::Handle,
    pub tex_w: f32,
    pub tex_h: f32,
}

/// Effective focused corner glow opacity dialed to the `cosmic-comp` 62% target.
pub fn corner_glow_opacity(is_dark: bool) -> f32 {
    AERO_CORNER_GLOW_INTENSITY * if is_dark { 0.70 } else { AERO_CORNER_GLOW_ACTIVE_ALPHA }
}

/// Rounded top-left corner alpha mask matching `aero_corner_glow.frag::rounding_alpha`.
fn top_left_corner_mask(x: f32, y: f32, radius: f32) -> f32 {
    if x < radius && y < radius {
        let dx = x - radius;
        let dy = y - radius;
        let dist = dx.hypot(dy);
        let t = ((dist - (radius - 0.5)) / 1.0).clamp(0.0, 1.0);
        let smooth = t * t * (3.0 - 2.0 * t);
        1.0 - smooth
    } else {
        1.0
    }
}

/// Applies the `corner_r` rounded mask to an RGBA buffer for the top-left corner and produces
/// its horizontally mirrored top-right twin.
pub fn mask_and_mirror_corner_rgba(
    src_rgba: &[u8],
    w: u32,
    h: u32,
    corner_r: f32,
) -> (Vec<u8>, Vec<u8>) {
    let mut left = vec![0u8; (w * h * 4) as usize];
    let mut right = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        let yf = y as f32 + 0.5;
        for x in 0..w {
            let xf = x as f32 + 0.5;
            let mask = top_left_corner_mask(xf, yf, corner_r);
            let idx = ((y * w + x) * 4) as usize;
            let r_idx = ((y * w + (w - 1 - x)) * 4) as usize;
            let a = ((src_rgba[idx + 3] as f32) * mask).round() as u8;
            left[idx] = src_rgba[idx];
            left[idx + 1] = src_rgba[idx + 1];
            left[idx + 2] = src_rgba[idx + 2];
            left[idx + 3] = a;

            right[r_idx] = src_rgba[idx];
            right[r_idx + 1] = src_rgba[idx + 1];
            right[r_idx + 2] = src_rgba[idx + 2];
            right[r_idx + 3] = a;
        }
    }
    (left, right)
}

/// Procedural focused-window Aero corner bloom texture used when `framecornereffect.png`
/// is not installed on disk (e.g. unwrapped dev builds).
pub fn build_procedural_corner_glow_rgba(w: u32, h: u32, corner_r: f32) -> (Vec<u8>, Vec<u8>) {
    let mut base = vec![0u8; (w * h * 4) as usize];
    let wf = (w.max(1)) as f32;
    let hf = (h.max(1)) as f32;
    for y in 0..h {
        let ny = (y as f32 + 0.5) / hf;
        for x in 0..w {
            let nx = (x as f32 + 0.5) / wf;
            // Elliptical bloom hugging the top corner + soft top-edge specular ribbon.
            let d_corner = (nx * 1.15).hypot(ny * 1.35);
            let corner_bloom = (1.0 - d_corner).clamp(0.0, 1.0).powf(2.2);
            let top_ribbon = ((1.0 - ny * 2.8).clamp(0.0, 1.0).powf(2.0))
                * ((1.0 - nx * 1.1).clamp(0.0, 1.0).powf(1.5))
                * 0.42;
            let intensity = (corner_bloom * 0.85 + top_ribbon).clamp(0.0, 1.0);
            // Smooth edge taper to zero at right/bottom borders so no hard texture seam appears.
            let edge_fade = ((1.0 - nx) * 5.0).clamp(0.0, 1.0) * ((1.0 - ny) * 5.0).clamp(0.0, 1.0);
            let alpha = (intensity * edge_fade * 255.0).round() as u8;
            // Cool white near the corner blending into Win7 Sky (#74B8FC) in the tail.
            let mix = (1.0 - d_corner).clamp(0.0, 1.0);
            let r = (116.0 + (246.0 - 116.0) * mix).round() as u8;
            let g = (184.0 + (251.0 - 184.0) * mix).round() as u8;
            let b = 255u8;
            let idx = ((y * w + x) * 4) as usize;
            base[idx] = r;
            base[idx + 1] = g;
            base[idx + 2] = b;
            base[idx + 3] = alpha;
        }
    }
    mask_and_mirror_corner_rgba(&base, w, h, corner_r)
}

pub fn load_corner_glow_sprites() -> CornerGlowSprites {
    if let Some(path) = aero_common::find_asset("framecornereffect.png")
        && let Ok(img) = ::image::open(&path)
    {
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        if w > 0 && h > 0 {
            let (left, right) = mask_and_mirror_corner_rgba(rgba.as_raw(), w, h, 7.0);
            return CornerGlowSprites {
                top_left: image::Handle::from_rgba(w, h, left),
                top_right: image::Handle::from_rgba(w, h, right),
                tex_w: w as f32,
                tex_h: h as f32,
            };
        }
    }
    let (w, h) = (220u32, 96u32);
    let (left, right) = build_procedural_corner_glow_rgba(w, h, 7.0);
    CornerGlowSprites {
        top_left: image::Handle::from_rgba(w, h, left),
        top_right: image::Handle::from_rgba(w, h, right),
        tex_w: w as f32,
        tex_h: h as f32,
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AeroPalette {
    pub is_dark: bool,
    pub glass_stops: [(f32, [f32; 4]); 3],
    pub accent_rgb: [f32; 3],
    pub col2_bg: Color,
    pub col3_bg: Color,
    pub search_well_bg: Color,
    pub input_bg: Color,
    pub input_border_rest: Color,
    pub input_border_focus: Color,
    pub divider: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_disabled: Color,
    pub heading: Color,
    pub card_dark_border: Color,
    pub card_white_halo: Color,
}

impl AeroPalette {
    pub fn resolve(is_dark: bool, glass_accent: Option<[f32; 3]>) -> Self {
        let glass_stops = glass_overlay_stops(glass_accent);
        let accent_rgb = glass_accent.unwrap_or_else(|| SKY_GLASS_PRESET.rgb_f32());

        if is_dark {
            Self {
                is_dark: true,
                glass_stops,
                accent_rgb,
                col2_bg: Color::from_rgb8(0x1D, 0x23, 0x2C),
                col3_bg: Color::from_rgb8(0x16, 0x1B, 0x22),
                search_well_bg: Color::from_rgb8(0x1B, 0x20, 0x28),
                input_bg: Color::from_rgb8(0x10, 0x14, 0x1A),
                input_border_rest: Color::from_rgba(1.0, 1.0, 1.0, 0.22),
                input_border_focus: Color::from_rgb(accent_rgb[0], accent_rgb[1], accent_rgb[2]),
                divider: Color::from_rgba(1.0, 1.0, 1.0, 0.11),
                text_primary: Color::from_rgb8(0xF2, 0xF6, 0xFA),
                text_secondary: Color::from_rgb8(0x9B, 0xA8, 0xB8),
                text_disabled: Color::from_rgb8(0x66, 0x72, 0x82),
                heading: Color::from_rgb8(0x74, 0xB8, 0xFC),
                card_dark_border: Color::from_rgba(0.0, 0.0, 0.0, 0.56),
                card_white_halo: Color::from_rgba(1.0, 1.0, 1.0, 0.16),
            }
        } else {
            Self {
                is_dark: false,
                glass_stops,
                accent_rgb,
                col2_bg: rgb8(aero_palette::SURFACE_CHROME_TINT_RGB),
                col3_bg: Color::WHITE,
                search_well_bg: rgb8(aero_palette::SURFACE_CHROME_TINT_RGB),
                input_bg: Color::WHITE,
                input_border_rest: rgb8(aero_palette::CONTROL_REST_BORDER_RGB),
                input_border_focus: rgb8(aero_palette::CONTROL_HOVER_BORDER_RGB),
                divider: rgb8(aero_palette::DIVIDER_GROUPBOX_RGB),
                text_primary: Color::BLACK,
                text_secondary: Color::from_rgb8(0x5A, 0x64, 0x70),
                text_disabled: rgb8(aero_palette::TEXT_DISABLED_RGB),
                heading: rgb8(aero_palette::AERO_NAVY_HEADING_RGB),
                card_dark_border: Color::from_rgba(0.0, 0.0, 0.0, 0.27),
                card_white_halo: Color::from_rgba(1.0, 1.0, 1.0, 0.36),
            }
        }
    }
}

/// Aero-styled hover tooltip (Win7 balloon surface gradient in Light mode, cohesive Midnight Aero
/// in Dark mode). Returns `content` unwrapped when `tip` is empty.
pub fn aero_tooltip<'a>(
    content: impl Into<Element<'a, Message>>,
    tip: impl Into<String>,
    position: widget::tooltip::Position,
    palette: AeroPalette,
) -> Element<'a, Message> {
    let tip_str = tip.into();
    if tip_str.trim().is_empty() {
        return content.into();
    }
    let tip_label = container(
        widget::text::text(tip_str)
            .size(11.0)
            .font(segoe_ui())
            .class(cosmic::theme::Text::Color(if palette.is_dark {
                Color::from_rgb8(0xF2, 0xF6, 0xFA)
            } else {
                Color::from_rgb8(0x1E, 0x24, 0x2B)
            })),
    )
    .max_width(300.0)
    .padding([2, 4]);

    widget::tooltip(content, tip_label, position)
        .delay(Duration::from_millis(320))
        .gap(6)
        .padding(5)
        .snap_within_viewport(true)
        .class(ContainerClass::custom(move |_| {
            if palette.is_dark {
                container::Style {
                    background: Some(Background::Gradient(Gradient::Linear(
                        Linear::new(Radians(PI)).add_stops([
                            ColorStop {
                                offset: 0.00,
                                color: Color::from_rgb8(0x27, 0x2F, 0x3A),
                            },
                            ColorStop {
                                offset: 1.00,
                                color: Color::from_rgb8(0x1B, 0x20, 0x28),
                            },
                        ]),
                    ))),
                    border: Border {
                        color: Color::from_rgba(1.0, 1.0, 1.0, 0.22),
                        width: 1.0,
                        radius: Radius::from(3.0),
                    },
                    shadow: Shadow {
                        color: Color::from_rgba(0.0, 0.0, 0.0, 0.48),
                        offset: Vector::new(0.0, 3.0),
                        blur_radius: 8.0,
                    },
                    ..Default::default()
                }
            } else {
                // Verified Win7 Aero balloon tooltip (`02-color-and-surface-system.md` §2).
                container::Style {
                    background: Some(Background::Gradient(Gradient::Linear(
                        Linear::new(Radians(PI)).add_stops([
                            ColorStop {
                                offset: 0.00,
                                color: Color::WHITE,
                            },
                            ColorStop {
                                offset: 1.00,
                                color: Color::from_rgb8(0xEB, 0xEB, 0xEB),
                            },
                        ]),
                    ))),
                    border: Border {
                        color: Color::from_rgba(0.0, 0.0, 0.0, 0.40),
                        width: 1.0,
                        radius: Radius::from(3.0),
                    },
                    shadow: Shadow {
                        color: Color::from_rgba(0.0, 0.0, 0.0, 0.30),
                        offset: Vector::new(2.0, 3.0),
                        blur_radius: 6.0,
                    },
                    ..Default::default()
                }
            }
        }))
        .into()
}

pub struct SearchGlassIcon {
    pub is_dark: bool,
}

impl canvas::Program<Message, cosmic::Theme, cosmic::Renderer> for SearchGlassIcon {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &cosmic::Renderer,
        _theme: &cosmic::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry<cosmic::Renderer>> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let ring = canvas::Path::circle(Point::new(10.0, 6.5), 4.0);
        let fill_c = rgb8_rgba(SKY_GLASS_PRESET.rgb, if self.is_dark { 0.22 } else { 0.28 });
        let stroke_c = if self.is_dark {
            Color::from_rgb8(0x88, 0xC4, 0xF8)
        } else {
            rgb8(aero_palette::CONTROL_HOVER_BORDER_RGB)
        };
        let handle_c = if self.is_dark {
            Color::from_rgb8(0xA4, 0xD2, 0xFB)
        } else {
            rgb8(aero_palette::CONTROL_FOCUS_BORDER_RGB)
        };
        frame.fill(&ring, fill_c);
        frame.stroke(
            &ring,
            canvas::Stroke::default()
                .with_color(stroke_c)
                .with_width(1.6),
        );
        let handle = canvas::Path::line(Point::new(7.0, 9.5), Point::new(2.5, 14.0));
        frame.stroke(
            &handle,
            canvas::Stroke::default()
                .with_color(handle_c)
                .with_width(2.0)
                .with_line_cap(canvas::LineCap::Round),
        );
        vec![frame.into_geometry()]
    }
}

/// Renders crisp white shadowed glass text for Column 1 sidebar items (legible over bright
/// or dark wallpapers without an opaque box).
pub fn glass_shadow_label(
    label: impl Into<String>,
    size: f32,
    semibold: bool,
) -> Element<'static, Message> {
    let text = label.into();
    let font = if semibold {
        segoe_ui_semibold()
    } else {
        segoe_ui()
    };
    stack(vec![
        container(
            widget::text::text(text.clone())
                .size(size)
                .font(font)
                .wrapping(cosmic::iced::core::text::Wrapping::None)
                .ellipsize(cosmic::iced::core::text::Ellipsize::End(
                    cosmic::iced::core::text::EllipsizeHeightLimit::Lines(1),
                ))
                .class(cosmic::theme::Text::Color(Color::from_rgba(
                    0.0, 0.0, 0.0, 0.72,
                ))),
        )
        .padding([1, 0, 0, 1])
        .into(),
        widget::text::text(text)
            .size(size)
            .font(font)
            .wrapping(cosmic::iced::core::text::Wrapping::None)
            .ellipsize(cosmic::iced::core::text::Ellipsize::End(
                cosmic::iced::core::text::EllipsizeHeightLimit::Lines(1),
            ))
            .class(cosmic::theme::Text::Color(Color::WHITE))
            .into(),
    ])
    .into()
}

/// Etched Aero glass double-hairline separator (`1px dark` over `1px specular white`).
pub fn glass_etched_separator() -> Element<'static, Message> {
    widget::column::with_children(vec![
        container(widget::space::horizontal().width(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fixed(1.0))
            .class(ContainerClass::custom(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.30))),
                ..Default::default()
            }))
            .into(),
        container(widget::space::horizontal().width(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fixed(1.0))
            .class(ContainerClass::custom(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.14))),
                ..Default::default()
            }))
            .into(),
    ])
    .spacing(0)
    .into()
}

pub fn search_input_style(palette: AeroPalette) -> TextInputClass {
    let make = move || cosmic::widget::text_input::Appearance {
        background: palette.input_bg.into(),
        border_radius: Radius::from(0.0),
        border_offset: None,
        border_width: 0.0,
        border_color: Color::TRANSPARENT,
        label_color: palette.text_primary,
        placeholder_color: palette.text_secondary,
        selected_text_color: if palette.is_dark {
            Color::WHITE
        } else {
            Color::BLACK
        },
        icon_color: None,
        text_color: Some(palette.text_primary),
        selected_fill: if palette.is_dark {
            Color::from_rgba(
                palette.accent_rgb[0],
                palette.accent_rgb[1],
                palette.accent_rgb[2],
                0.45,
            )
        } else {
            rgb8(aero_palette::CONTROL_FOCUS_RING_RGB)
        },
    };
    TextInputClass::Custom {
        active: Box::new(move |_| make()),
        error: Box::new(move |_| make()),
        hovered: Box::new(move |_| make()),
        focused: Box::new(move |_| make()),
        disabled: Box::new(move |_| make()),
    }
}

/// Luminous Aero glass hover/focus pill for Column 1 sidebar rows (Places & Favorites).
pub fn sidebar_item_style(palette: AeroPalette, selected: bool) -> ButtonClass {
    let top = palette.glass_stops[0].1;
    let make = move |hovered: bool, pressed: bool| -> ButtonStyle {
        let active = hovered || selected;
        let (background, border_width, border_color) = if pressed {
            (
                Some(Background::Gradient(Gradient::Linear(
                    Linear::new(Radians(PI)).add_stops([
                        ColorStop {
                            offset: 0.00,
                            color: Color::from_rgba(top[0], top[1], top[2], 0.34),
                        },
                        ColorStop {
                            offset: 1.00,
                            color: Color::from_rgba(top[0], top[1], top[2], 0.20),
                        },
                    ]),
                ))),
                1.0,
                Color::from_rgba(1.0, 1.0, 1.0, 0.56),
            )
        } else if active {
            (
                Some(Background::Gradient(Gradient::Linear(
                    Linear::new(Radians(PI)).add_stops([
                        ColorStop {
                            offset: 0.00,
                            color: Color::from_rgba(1.0, 1.0, 1.0, 0.28),
                        },
                        ColorStop {
                            offset: 0.45,
                            color: Color::from_rgba(top[0], top[1], top[2], 0.18),
                        },
                        ColorStop {
                            offset: 1.00,
                            color: Color::from_rgba(1.0, 1.0, 1.0, 0.20),
                        },
                    ]),
                ))),
                1.0,
                Color::from_rgba(1.0, 1.0, 1.0, 0.48),
            )
        } else {
            (
                Some(Background::Color(Color::TRANSPARENT)),
                0.0,
                Color::TRANSPARENT,
            )
        };
        ButtonStyle {
            shadow_offset: Vector::new(0.0, 0.0),
            background,
            overlay: None,
            border_radius: Radius::from(3.0),
            border_width,
            border_color,
            outline_width: 0.0,
            outline_color: Color::TRANSPARENT,
            icon_color: Some(Color::WHITE),
            text_color: Some(Color::WHITE),
        }
    };
    ButtonClass::Custom {
        active: Box::new(move |_, _| make(false, false)),
        disabled: Box::new(move |_| make(false, false)),
        hovered: Box::new(move |_, _| make(true, false)),
        pressed: Box::new(move |_, _| make(false, true)),
    }
}

/// Column 2 category button style: Aero 45% split-gloss sky pill when active, soft glass hover,
/// and insensitive greyed appearance while search is active.
pub fn category_item_style(
    palette: AeroPalette,
    active_cat: bool,
    kb_focused: bool,
    greyed: bool,
) -> ButtonClass {
    let make = move |hovered: bool, pressed: bool| -> ButtonStyle {
        if greyed {
            return ButtonStyle {
                shadow_offset: Vector::new(0.0, 0.0),
                background: Some(Background::Color(Color::TRANSPARENT)),
                overlay: None,
                border_radius: Radius::from(3.0),
                border_width: 0.0,
                border_color: Color::TRANSPARENT,
                outline_width: 0.0,
                outline_color: Color::TRANSPARENT,
                icon_color: Some(palette.text_disabled),
                text_color: Some(palette.text_disabled),
            };
        }

        let emphasized = active_cat || kb_focused || pressed;
        let (background, border_width, border_color) = if palette.is_dark {
            let a = palette.accent_rgb;
            if emphasized {
                (
                    Some(Background::Gradient(Gradient::Linear(
                        Linear::new(Radians(PI)).add_stops([
                            ColorStop {
                                offset: 0.00,
                                color: Color::from_rgba(a[0], a[1], a[2], 0.36),
                            },
                            ColorStop {
                                offset: 0.45,
                                color: Color::from_rgba(a[0], a[1], a[2], 0.28),
                            },
                            ColorStop {
                                offset: 1.00,
                                color: Color::from_rgba(a[0], a[1], a[2], 0.20),
                            },
                        ]),
                    ))),
                    1.0,
                    Color::from_rgba(a[0], a[1], a[2], 0.78),
                )
            } else if hovered {
                (
                    Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.09))),
                    1.0,
                    Color::from_rgba(1.0, 1.0, 1.0, 0.20),
                )
            } else {
                (
                    Some(Background::Color(Color::TRANSPARENT)),
                    0.0,
                    Color::TRANSPARENT,
                )
            }
        } else if emphasized {
            let (s0, s1, s2) = aero_palette::CONTROL_HOVER_STOPS_RGB;
            (
                Some(Background::Gradient(Gradient::Linear(
                    Linear::new(Radians(PI)).add_stops([
                        ColorStop {
                            offset: 0.00,
                            color: rgb8(s0),
                        },
                        ColorStop {
                            offset: 0.45,
                            color: rgb8(s1),
                        },
                        ColorStop {
                            offset: 1.00,
                            color: rgb8(s2),
                        },
                    ]),
                ))),
                1.0,
                rgb8(aero_palette::CONTROL_HOVER_BORDER_RGB),
            )
        } else if hovered {
            (
                Some(Background::Gradient(Gradient::Linear(
                    Linear::new(Radians(PI)).add_stops([
                        ColorStop {
                            offset: 0.00,
                            color: Color::from_rgba(1.0, 1.0, 1.0, 0.75),
                        },
                        ColorStop {
                            offset: 0.90,
                            color: rgb8_rgba(aero_palette::LIST_HOVER_FILL_RGB, 0.85),
                        },
                        ColorStop {
                            offset: 1.00,
                            color: Color::from_rgba(1.0, 1.0, 1.0, 0.85),
                        },
                    ]),
                ))),
                1.0,
                rgb8(aero_palette::LIST_HOVER_BORDER_RGB),
            )
        } else {
            (
                Some(Background::Color(Color::TRANSPARENT)),
                0.0,
                Color::TRANSPARENT,
            )
        };

        ButtonStyle {
            shadow_offset: Vector::new(0.0, 0.0),
            background,
            overlay: None,
            border_radius: Radius::from(3.0),
            border_width,
            border_color,
            outline_width: 0.0,
            outline_color: Color::TRANSPARENT,
            icon_color: Some(palette.text_primary),
            text_color: Some(palette.text_primary),
        }
    };
    ButtonClass::Custom {
        active: Box::new(move |_, _| make(false, false)),
        disabled: Box::new(move |_| make(false, false)),
        hovered: Box::new(move |_, _| make(true, false)),
        pressed: Box::new(move |_, _| make(false, true)),
    }
}

/// Column 3 application / recent / search result row style: Win7 ListView pill (`03` §2).
pub fn result_row_style(palette: AeroPalette, selected: bool) -> ButtonClass {
    let make = move |hovered: bool, pressed: bool| -> ButtonStyle {
        let active = hovered || selected || pressed;
        let (background, border_width, border_color) = if !active {
            (
                Some(Background::Color(Color::TRANSPARENT)),
                0.0,
                Color::TRANSPARENT,
            )
        } else if palette.is_dark {
            let a = palette.accent_rgb;
            (
                Some(Background::Gradient(Gradient::Linear(
                    Linear::new(Radians(PI)).add_stops([
                        ColorStop {
                            offset: 0.00,
                            color: Color::from_rgba(
                                a[0],
                                a[1],
                                a[2],
                                if pressed { 0.36 } else { 0.24 },
                            ),
                        },
                        ColorStop {
                            offset: 1.00,
                            color: Color::from_rgba(
                                a[0],
                                a[1],
                                a[2],
                                if pressed { 0.26 } else { 0.16 },
                            ),
                        },
                    ]),
                ))),
                1.0,
                Color::from_rgba(a[0], a[1], a[2], 0.65),
            )
        } else {
            let (h0, _, _) = aero_palette::CONTROL_HOVER_STOPS_RGB;
            (
                Some(Background::Gradient(Gradient::Linear(
                    Linear::new(Radians(PI)).add_stops([
                        ColorStop {
                            offset: 0.00,
                            color: rgb8(h0),
                        },
                        ColorStop {
                            offset: 0.55,
                            color: rgb8(aero_palette::LIST_HOVER_FILL_RGB),
                        },
                        ColorStop {
                            offset: 1.00,
                            color: rgb8(h0),
                        },
                    ]),
                ))),
                1.0,
                rgb8(aero_palette::LIST_HOVER_BORDER_RGB),
            )
        };
        ButtonStyle {
            shadow_offset: Vector::new(0.0, 0.0),
            background,
            overlay: None,
            border_radius: Radius::from(3.0),
            border_width,
            border_color,
            outline_width: 0.0,
            outline_color: Color::TRANSPARENT,
            icon_color: Some(palette.text_primary),
            text_color: Some(palette.text_primary),
        }
    };
    ButtonClass::Custom {
        active: Box::new(move |_, _| make(false, false)),
        disabled: Box::new(move |_| make(false, false)),
        hovered: Box::new(move |_, _| make(true, false)),
        pressed: Box::new(move |_, _| make(false, true)),
    }
}

/// Compact circular/squircle glass button for the Col 1 Power/Session rail.
pub fn power_rail_button_style(
    palette: AeroPalette,
    destructive: bool,
    focused: bool,
) -> ButtonClass {
    // Non-power rail buttons (Lock, Sleep, Reboot, Log Out, Settings) stay borderless at
    // rest and only reveal their glass tile on hover/press/keyboard focus; the red Power
    // button keeps its tile visible at rest.
    power_rail_button_style_radius(
        palette,
        destructive,
        focused,
        Radius::from(5.0),
        destructive,
    )
}

/// Joined left half (crimson Shut Down) of the collapsed Win7-style power split button.
pub fn power_split_primary_style(palette: AeroPalette, focused: bool) -> ButtonClass {
    power_rail_button_style_radius(
        palette,
        true,
        focused,
        Radius::from([5.0, 0.0, 0.0, 5.0]),
        true,
    )
}

/// Joined right half (`▴` overflow chevron) of the collapsed Win7-style power split button.
pub fn power_split_chevron_style(
    palette: AeroPalette,
    focused: bool,
    open: bool,
) -> ButtonClass {
    // The chevron is joined to the red Power button, so it keeps its tile at rest too.
    power_rail_button_style_radius(
        palette,
        false,
        focused || open,
        Radius::from([0.0, 5.0, 5.0, 0.0]),
        true,
    )
}

fn power_rail_button_style_radius(
    palette: AeroPalette,
    destructive: bool,
    focused: bool,
    border_radius: Radius,
    idle_tile: bool,
) -> ButtonClass {
    let top = palette.glass_stops[0].1;
    let mid = palette.glass_stops[1].1;
    let make = move |hovered: bool, pressed: bool| -> ButtonStyle {
        let hot = hovered || focused;
        let (background, border_width, border_color) = if destructive {
            if pressed {
                (
                    Some(Background::Gradient(Gradient::Linear(
                        Linear::new(Radians(PI)).add_stops([
                            ColorStop {
                                offset: 0.00,
                                color: Color::from_rgba(0.84, 0.42, 0.36, 0.96),
                            },
                            ColorStop {
                                offset: 0.45,
                                color: Color::from_rgba(0.50, 0.06, 0.02, 0.98),
                            },
                            ColorStop {
                                offset: 1.00,
                                color: Color::from_rgba(0.80, 0.28, 0.20, 0.96),
                            },
                        ]),
                    ))),
                    1.0,
                    Color::from_rgba(1.0, 0.84, 0.78, 0.90),
                )
            } else if hot {
                (
                    Some(Background::Gradient(Gradient::Linear(
                        Linear::new(Radians(PI)).add_stops([
                            ColorStop {
                                offset: 0.00,
                                color: Color::from_rgba(1.00, 0.74, 0.68, 0.96),
                            },
                            ColorStop {
                                offset: 0.44,
                                color: Color::from_rgba(0.98, 0.44, 0.34, 0.96),
                            },
                            ColorStop {
                                offset: 0.45,
                                color: Color::from_rgba(0.84, 0.14, 0.06, 0.98),
                            },
                            ColorStop {
                                offset: 1.00,
                                color: Color::from_rgba(1.00, 0.56, 0.42, 0.96),
                            },
                        ]),
                    ))),
                    1.0,
                    Color::from_rgba(1.00, 0.84, 0.78, 0.88),
                )
            } else {
                (
                    Some(Background::Gradient(Gradient::Linear(
                        Linear::new(Radians(PI)).add_stops([
                            ColorStop {
                                offset: 0.00,
                                color: Color::from_rgba(0.88, 0.63, 0.59, 0.88),
                            },
                            ColorStop {
                                offset: 0.48,
                                color: Color::from_rgba(0.81, 0.47, 0.42, 0.90),
                            },
                            ColorStop {
                                offset: 0.50,
                                color: Color::from_rgba(0.84, 0.31, 0.21, 0.92),
                            },
                            ColorStop {
                                offset: 1.00,
                                color: Color::from_rgba(0.76, 0.25, 0.16, 0.92),
                            },
                        ]),
                    ))),
                    1.0,
                    Color::from_rgba(1.0, 1.0, 1.0, 0.52),
                )
            }
        } else if pressed {
            (
                Some(Background::Gradient(Gradient::Linear(
                    Linear::new(Radians(PI)).add_stops([
                        ColorStop {
                            offset: 0.0,
                            color: Color::from_rgba(top[0], top[1], top[2], 0.36),
                        },
                        ColorStop {
                            offset: 1.0,
                            color: Color::from_rgba(mid[0], mid[1], mid[2], 0.46),
                        },
                    ]),
                ))),
                1.0,
                Color::from_rgba(1.0, 1.0, 1.0, 0.68),
            )
        } else if hot {
            (
                Some(Background::Gradient(Gradient::Linear(
                    Linear::new(Radians(PI)).add_stops([
                        ColorStop {
                            offset: 0.00,
                            color: Color::from_rgba(1.0, 1.0, 1.0, 0.30),
                        },
                        ColorStop {
                            offset: 0.45,
                            color: Color::from_rgba(top[0], top[1], top[2], 0.22),
                        },
                        ColorStop {
                            offset: 1.00,
                            color: Color::from_rgba(top[0], top[1], top[2], 0.28),
                        },
                    ]),
                ))),
                1.0,
                Color::from_rgba(1.0, 1.0, 1.0, 0.58),
            )
        } else if idle_tile {
            (
                Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.08))),
                1.0,
                Color::from_rgba(1.0, 1.0, 1.0, 0.26),
            )
        } else {
            (
                Some(Background::Color(Color::TRANSPARENT)),
                0.0,
                Color::TRANSPARENT,
            )
        };

        ButtonStyle {
            shadow_offset: Vector::new(0.0, 0.0),
            background,
            overlay: None,
            border_radius,
            border_width,
            border_color,
            outline_width: 0.0,
            outline_color: Color::TRANSPARENT,
            icon_color: Some(Color::WHITE),
            text_color: Some(Color::WHITE),
        }
    };
    ButtonClass::Custom {
        active: Box::new(move |_, _| make(false, false)),
        disabled: Box::new(move |_| make(false, false)),
        hovered: Box::new(move |_, _| make(true, false)),
        pressed: Box::new(move |_, _| make(false, true)),
    }
}

/// Aero 45% split-gloss push button for inline Settings controls (`03` §2).
pub fn settings_pill_btn_style(palette: AeroPalette, active_sel: bool) -> ButtonClass {
    let make = move |hovered: bool, pressed: bool| -> ButtonStyle {
        if palette.is_dark {
            let a = palette.accent_rgb;
            let (bg, border) = if pressed || active_sel {
                (
                    Color::from_rgba(a[0], a[1], a[2], 0.34),
                    Color::from_rgba(a[0], a[1], a[2], 0.80),
                )
            } else if hovered {
                (
                    Color::from_rgba(1.0, 1.0, 1.0, 0.14),
                    Color::from_rgba(1.0, 1.0, 1.0, 0.32),
                )
            } else {
                (
                    Color::from_rgba(1.0, 1.0, 1.0, 0.06),
                    Color::from_rgba(1.0, 1.0, 1.0, 0.20),
                )
            };
            return ButtonStyle {
                shadow_offset: Vector::new(0.0, 0.0),
                background: Some(Background::Color(bg)),
                overlay: None,
                border_radius: Radius::from(3.0),
                border_width: 1.0,
                border_color: border,
                outline_width: 0.0,
                outline_color: Color::TRANSPARENT,
                icon_color: Some(palette.text_primary),
                text_color: Some(palette.text_primary),
            };
        }

        let (stops, border_color) = if pressed {
            let (p0, p1, p2, p3) = aero_palette::CONTROL_PRESSED_STOPS_RGB;
            (
                vec![
                    ColorStop {
                        offset: 0.00,
                        color: rgb8(p0),
                    },
                    ColorStop {
                        offset: 0.45,
                        color: rgb8(p1),
                    },
                    ColorStop {
                        offset: 0.50,
                        color: rgb8(p2),
                    },
                    ColorStop {
                        offset: 1.00,
                        color: rgb8(p3),
                    },
                ],
                rgb8(aero_palette::CONTROL_PRESSED_BORDER_RGB),
            )
        } else if active_sel || hovered {
            let (h0, h1, h2) = aero_palette::CONTROL_HOVER_STOPS_RGB;
            (
                vec![
                    ColorStop {
                        offset: 0.00,
                        color: rgb8(h0),
                    },
                    ColorStop {
                        offset: 0.45,
                        color: rgb8(h1),
                    },
                    ColorStop {
                        offset: 1.00,
                        color: rgb8(h2),
                    },
                ],
                rgb8(aero_palette::CONTROL_HOVER_BORDER_RGB),
            )
        } else {
            let (r0, r1, r2) = aero_palette::CONTROL_REST_STOPS_RGB;
            (
                vec![
                    ColorStop {
                        offset: 0.00,
                        color: rgb8(r0),
                    },
                    ColorStop {
                        offset: 0.45,
                        color: rgb8(r1),
                    },
                    ColorStop {
                        offset: 1.00,
                        color: rgb8(r2),
                    },
                ],
                rgb8(aero_palette::CONTROL_REST_BORDER_RGB),
            )
        };

        ButtonStyle {
            shadow_offset: Vector::new(0.0, 0.0),
            background: Some(Background::Gradient(Gradient::Linear(
                Linear::new(Radians(PI)).add_stops(stops),
            ))),
            overlay: None,
            border_radius: Radius::from(3.0),
            border_width: 1.0,
            border_color,
            outline_width: 0.0,
            outline_color: Color::TRANSPARENT,
            icon_color: Some(rgb8(aero_palette::TEXT_CONTROL_RGB)),
            text_color: Some(rgb8(aero_palette::TEXT_CONTROL_RGB)),
        }
    };
    ButtonClass::Custom {
        active: Box::new(move |_, _| make(false, false)),
        disabled: Box::new(move |_| make(false, false)),
        hovered: Box::new(move |_, _| make(true, false)),
        pressed: Box::new(move |_, _| make(false, true)),
    }
}


fn vgrad(stops: Vec<(f32, Color)>) -> Background {
    Background::Gradient(Gradient::Linear(
        Linear::new(Radians(PI)).add_stops(
            stops
                .into_iter()
                .map(|(offset, color)| ColorStop { offset, color }),
        ),
    ))
}

fn accent(palette: AeroPalette, alpha: f32) -> Color {
    let a = palette.accent_rgb;
    Color::from_rgba(a[0], a[1], a[2], alpha)
}

/// Translucent Aero glass pane behind the inline Start menu Settings view.
pub fn settings_glass_pane_style(palette: AeroPalette) -> ContainerClass<'static> {
    ContainerClass::custom(move |_| {
        let background = if palette.is_dark {
            vgrad(vec![
                (0.0, Color::from_rgba(0.13, 0.16, 0.20, 0.62)),
                (1.0, Color::from_rgba(0.09, 0.11, 0.14, 0.70)),
            ])
        } else {
            vgrad(vec![
                (0.0, Color::from_rgba(1.0, 1.0, 1.0, 0.50)),
                (0.5, Color::from_rgba(0.95, 0.97, 1.0, 0.56)),
                (1.0, Color::from_rgba(0.90, 0.94, 0.98, 0.62)),
            ])
        };
        container::Style {
            background: Some(background),
            border: Border {
                color: palette.card_dark_border,
                width: 1.0,
                radius: Radius::from(4.0),
            },
            ..Default::default()
        }
    })
}

/// Crisp Aero glass header bar for the Settings view (specular top, soft lower shade).
pub fn settings_header_bar_style(palette: AeroPalette) -> ContainerClass<'static> {
    ContainerClass::custom(move |_| {
        let background = if palette.is_dark {
            vgrad(vec![
                (0.0, Color::from_rgba(1.0, 1.0, 1.0, 0.14)),
                (0.48, Color::from_rgba(1.0, 1.0, 1.0, 0.07)),
                (0.50, accent(palette, 0.20)),
                (1.0, accent(palette, 0.10)),
            ])
        } else {
            vgrad(vec![
                (0.0, Color::from_rgba(1.0, 1.0, 1.0, 0.92)),
                (0.48, Color::from_rgba(0.93, 0.97, 1.0, 0.80)),
                (0.50, Color::from_rgba(0.80, 0.89, 0.98, 0.74)),
                (1.0, Color::from_rgba(0.72, 0.84, 0.96, 0.70)),
            ])
        };
        container::Style {
            background: Some(background),
            border: Border {
                color: if palette.is_dark {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.22)
                } else {
                    Color::from_rgba(0.40, 0.55, 0.72, 0.55)
                },
                width: 1.0,
                radius: Radius::from(4.0),
            },
            shadow: Shadow {
                color: Color::from_rgba(1.0, 1.0, 1.0, if palette.is_dark { 0.10 } else { 0.55 }),
                offset: Vector::new(0.0, 1.0),
                blur_radius: 0.0,
            },
            ..Default::default()
        }
    })
}

/// Grouped translucent glass section card with a subtle inner bevel.
pub fn settings_card_style(palette: AeroPalette) -> ContainerClass<'static> {
    ContainerClass::custom(move |_| {
        let background = if palette.is_dark {
            vgrad(vec![
                (0.0, Color::from_rgba(1.0, 1.0, 1.0, 0.07)),
                (1.0, Color::from_rgba(1.0, 1.0, 1.0, 0.035)),
            ])
        } else {
            vgrad(vec![
                (0.0, Color::from_rgba(1.0, 1.0, 1.0, 0.78)),
                (1.0, Color::from_rgba(0.95, 0.97, 1.0, 0.66)),
            ])
        };
        container::Style {
            background: Some(background),
            border: Border {
                color: if palette.is_dark {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.16)
                } else {
                    Color::from_rgba(0.45, 0.58, 0.72, 0.45)
                },
                width: 1.0,
                radius: Radius::from(5.0),
            },
            shadow: Shadow {
                color: Color::from_rgba(1.0, 1.0, 1.0, if palette.is_dark { 0.08 } else { 0.70 }),
                offset: Vector::new(0.0, 1.0),
                blur_radius: 0.0,
            },
            ..Default::default()
        }
    })
}

/// Recessed glass track that joins segmented selector options.
pub fn settings_segment_track_style(palette: AeroPalette) -> ContainerClass<'static> {
    ContainerClass::custom(move |_| container::Style {
        background: Some(Background::Color(if palette.is_dark {
            Color::from_rgba(0.0, 0.0, 0.0, 0.30)
        } else {
            Color::from_rgba(0.30, 0.42, 0.56, 0.14)
        })),
        border: Border {
            color: if palette.is_dark {
                Color::from_rgba(1.0, 1.0, 1.0, 0.18)
            } else {
                Color::from_rgba(0.40, 0.52, 0.66, 0.50)
            },
            width: 1.0,
            radius: Radius::from(5.0),
        },
        ..Default::default()
    })
}

/// One segment: luminous Aero blue glass when selected, clear glass otherwise.
pub fn settings_segment_style(palette: AeroPalette, selected: bool) -> ButtonClass {
    let make = move |hovered: bool, pressed: bool| -> ButtonStyle {
        let background = if selected {
            if palette.is_dark {
                Some(Background::Color(accent(palette, if pressed { 0.62 } else { 0.50 })))
            } else {
                Some(vgrad(vec![
                    (0.0, Color::from_rgb8(0xF4, 0xFB, 0xFF)),
                    (0.46, Color::from_rgb8(0xCF, 0xEA, 0xFC)),
                    (0.50, Color::from_rgb8(0xA9, 0xD8, 0xF6)),
                    (1.0, Color::from_rgb8(0xC6, 0xE7, 0xFB)),
                ]))
            }
        } else if pressed {
            Some(Background::Color(if palette.is_dark {
                Color::from_rgba(1.0, 1.0, 1.0, 0.18)
            } else {
                Color::from_rgba(0.66, 0.82, 0.95, 0.70)
            }))
        } else if hovered {
            Some(vgrad(vec![
                (0.0, Color::from_rgba(1.0, 1.0, 1.0, if palette.is_dark { 0.20 } else { 0.98 })),
                (1.0, Color::from_rgba(0.86, 0.94, 1.0, if palette.is_dark { 0.10 } else { 0.86 })),
            ]))
        } else {
            None
        };
        let border_color = if selected {
            if palette.is_dark {
                accent(palette, 0.95)
            } else {
                Color::from_rgb8(0x2F, 0x7C, 0xB8)
            }
        } else if hovered {
            if palette.is_dark {
                Color::from_rgba(1.0, 1.0, 1.0, 0.36)
            } else {
                Color::from_rgba(0.30, 0.55, 0.78, 0.60)
            }
        } else {
            Color::TRANSPARENT
        };
        ButtonStyle {
            shadow_offset: Vector::new(0.0, 0.0),
            background,
            overlay: None,
            border_radius: Radius::from(3.0),
            border_width: 1.0,
            border_color,
            outline_width: 0.0,
            outline_color: Color::TRANSPARENT,
            icon_color: Some(palette.text_primary),
            text_color: Some(if selected && !palette.is_dark {
                Color::from_rgb8(0x06, 0x2A, 0x4A)
            } else {
                palette.text_primary
            }),
        }
    };
    ButtonClass::Custom {
        active: Box::new(move |_, _| make(false, false)),
        disabled: Box::new(move |_| make(false, false)),
        hovered: Box::new(move |_, _| make(true, false)),
        pressed: Box::new(move |_, _| make(false, true)),
    }
}

/// Invisible button chrome so an Aero switch draws only its own track and knob.
pub fn settings_bare_btn_style() -> ButtonClass {
    let make = || ButtonStyle {
        shadow_offset: Vector::new(0.0, 0.0),
        background: None,
        overlay: None,
        border_radius: Radius::from(10.0),
        border_width: 0.0,
        border_color: Color::TRANSPARENT,
        outline_width: 0.0,
        outline_color: Color::TRANSPARENT,
        icon_color: None,
        text_color: None,
    };
    ButtonClass::Custom {
        active: Box::new(move |_, _| make()),
        disabled: Box::new(move |_| make()),
        hovered: Box::new(move |_, _| make()),
        pressed: Box::new(move |_, _| make()),
    }
}

/// Aero switch track: accent glass when on, neutral glass when off; brightens on hover.
pub fn settings_switch_track_style(
    palette: AeroPalette,
    enabled: bool,
) -> ContainerClass<'static> {
    ContainerClass::custom(move |theme| {
        // Container styles cannot see hover directly; keep a crisp static bevel instead.
        let _ = theme;
        let background = if enabled {
            vgrad(vec![
                (0.0, Color::from_rgb8(0x2E, 0x7F, 0xBE)),
                (0.5, Color::from_rgb8(0x4C, 0xA6, 0xDE)),
                (1.0, Color::from_rgb8(0x7C, 0xC6, 0xF0)),
            ])
        } else if palette.is_dark {
            vgrad(vec![
                (0.0, Color::from_rgba(0.0, 0.0, 0.0, 0.40)),
                (1.0, Color::from_rgba(1.0, 1.0, 1.0, 0.12)),
            ])
        } else {
            vgrad(vec![
                (0.0, Color::from_rgb8(0xC9, 0xD1, 0xD9)),
                (1.0, Color::from_rgb8(0xEE, 0xF2, 0xF6)),
            ])
        };
        container::Style {
            background: Some(background),
            border: Border {
                color: if enabled {
                    Color::from_rgb8(0x1F, 0x5F, 0x93)
                } else if palette.is_dark {
                    Color::from_rgba(1.0, 1.0, 1.0, 0.34)
                } else {
                    Color::from_rgb8(0x7E, 0x8A, 0x96)
                },
                width: 1.0,
                radius: Radius::from(10.0),
            },
            ..Default::default()
        }
    })
}

/// Round glossy glass knob for Aero switches.
pub fn settings_switch_knob_style(_palette: AeroPalette) -> ContainerClass<'static> {
    ContainerClass::custom(move |_| container::Style {
        background: Some(vgrad(vec![
            (0.0, Color::WHITE),
            (0.5, Color::from_rgb8(0xF2, 0xF6, 0xFA)),
            (1.0, Color::from_rgb8(0xD5, 0xDE, 0xE7)),
        ])),
        border: Border {
            color: Color::from_rgba(0.20, 0.28, 0.36, 0.70),
            width: 1.0,
            radius: Radius::from(7.0),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.30),
            offset: Vector::new(0.0, 1.0),
            blur_radius: 2.0,
        },
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn procedural_corner_glow_is_horizontally_symmetric_and_respects_corner_mask() {
        let (w, h) = (64u32, 32u32);
        let (left, right) = build_procedural_corner_glow_rgba(w, h, 7.0);
        assert_eq!(left.len(), (w * h * 4) as usize);
        assert_eq!(right.len(), left.len());

        // Pixel (0, 0) lies outside the 7px rounded corner -> alpha must be clipped to 0.
        assert_eq!(left[3], 0);
        assert_eq!(right[((w - 1) * 4 + 3) as usize], 0);

        // Inside the corner bloom at (10, 6) -> bright positive alpha and exact mirror on right.
        let l_idx = ((6 * w + 10) * 4) as usize;
        let r_idx = ((6 * w + (w - 1 - 10)) * 4) as usize;
        assert!(left[l_idx + 3] > 80);
        assert_eq!(left[l_idx..l_idx + 4], right[r_idx..r_idx + 4]);

        // Far edges taper cleanly to 0 alpha to avoid any seam.
        let far_right = ((6 * w + (w - 1)) * 4 + 3) as usize;
        let far_bottom = (((h - 1) * w + 10) * 4 + 3) as usize;
        assert_eq!(left[far_right], 0);
        assert_eq!(left[far_bottom], 0);
    }

    #[test]
    fn corner_glow_opacity_matches_62_percent_intensity_target() {
        let light = corner_glow_opacity(false);
        let dark = corner_glow_opacity(true);
        assert!((light - 0.62 * 0.80).abs() < 1e-5);
        assert!(dark > 0.35 && dark < light);
    }
}
