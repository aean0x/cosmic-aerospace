// SPDX-License-Identifier: GPL-3.0-only
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use aero_common::color::aero_palette;
use aero_common::prelude::*;
use aero_common::radial_glow::{HOT_TRACK_X_STEPS, render_hot_track_rgba, render_tile_glass_glow_rgba};
use aero_common::ui::{bg_class, box_class, mix8, rgba8, vgrad};
use cosmic::iced::{ContentFit, Vector};
use crate::app::{Message, TaskGroup};

const WHITE: [u8; 3] = [0xFF, 0xFF, 0xFF];
const BLACK: [u8; 3] = [0x00, 0x00, 0x00];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TilePosition { Single, First, Middle, Last }
impl TilePosition {
    pub fn radius(self, r: f32) -> Radius {
        match self { Self::Single => Radius::from(r), Self::First => Radius::from([r, 0.0, 0.0, r]), Self::Middle => Radius::from(0.0), Self::Last => Radius::from([0.0, r, r, 0.0]) }
    }
    pub fn has_right_seam(self) -> bool { matches!(self, Self::First | Self::Middle) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeSeamKind { None, Subtle, FocusBoundary }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileEdgeDecorations { pub left_seam: EdgeSeamKind, pub right_seam: EdgeSeamKind, pub focus_highlight_left: bool, pub focus_highlight_right: bool }

pub fn tile_edge_decorations(pos: TilePosition, active: bool, left_act: bool, right_act: bool) -> TileEdgeDecorations {
    let (hl, hr) = (matches!(pos, TilePosition::Middle | TilePosition::Last), pos.has_right_seam());
    TileEdgeDecorations {
        left_seam: if hl && !active && left_act { EdgeSeamKind::FocusBoundary } else { EdgeSeamKind::None },
        right_seam: if !hr || (active && !right_act) { EdgeSeamKind::None } else if !active && right_act { EdgeSeamKind::FocusBoundary } else { EdgeSeamKind::Subtle },
        focus_highlight_left: hl && active && !left_act,
        focus_highlight_right: hr && active && !right_act,
    }
}

pub fn pin_label_padding(cur_w: f32, compact_w: f32, target_w: f32, icon_size: f32) -> (f32, f32) {
    let span = (target_w - compact_w).max(1.0);
    let t = ((cur_w - compact_w) / span).clamp(0.0, 1.0);
    let centered_left = ((compact_w - icon_size) * 0.5).max(0.0);
    let left_pad = centered_left + (7.0 - centered_left) * t;
    let extra_gap = (compact_w - (centered_left + icon_size + 6.0)).max(0.0);
    let icon_gap = 6.0 + extra_gap * (1.0 - t);
    (left_pad, icon_gap)
}

pub struct ButtonSpec {
    pub group_idx: usize, pub win_idx: Option<usize>, pub tile_pos: TilePosition,
    pub anchor_x: i32, pub btn_width: f32, pub btn_height: f32,
    pub content_width: Option<f32>, pub pin_compact_w: Option<f32>, pub interactive: bool,
    pub icon_size: u16, pub label_font_size: f32,
    pub label: Option<String>, pub running: bool, pub active: bool, pub left_neighbor_active: bool,
    pub right_neighbor_active: bool, pub grouped_sliver: bool,
    pub hovered: bool, pub hover_glow: Option<(f32, f32)>,
    pub launching: bool, pub flash_intensity: f32, pub urgent_intensity: f32, pub is_dragging: bool,
    pub accent_rgb: [f32; 3],
}

impl ButtonSpec {
    #[allow(clippy::too_many_arguments)]
    pub fn ghost(
        group_idx: usize, tile_pos: TilePosition, anchor_x: f32, btn_width: f32, from_w: f32,
        pm: &PanelMetrics, label: Option<String>, active: bool,
        left_neighbor_active: bool, right_neighbor_active: bool, grouped_sliver: bool,
        accent_rgb: [f32; 3],
    ) -> Self {
        Self {
            group_idx, win_idx: None, tile_pos, anchor_x: anchor_x.round() as i32,
            btn_width, btn_height: pm.bar_h, content_width: Some(from_w), pin_compact_w: None,
            interactive: false, icon_size: pm.task_icon_size, label_font_size: pm.task_label_font_size,
            label, running: true, active, left_neighbor_active, right_neighbor_active, grouped_sliver,
            hovered: false, hover_glow: None, launching: false, flash_intensity: 0.0, urgent_intensity: 0.0, is_dragging: false,
            accent_rgb,
        }
    }
}

fn tile_glow(w: u32, h: u32, active: bool) -> image::Handle {
    static CACHE: LazyLock<Mutex<HashMap<(u32, u32, bool), image::Handle>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
    ui::cached_rgba(&CACHE, (w, h, active), 32, w, h, || render_tile_glass_glow_rgba(w, h, active))
}
fn hot_glow(w: u32, h: u32, cx: f32, rgb: [u8; 3]) -> image::Handle {
    static CACHE: LazyLock<Mutex<HashMap<(u32, u32, u8, [u8; 3]), image::Handle>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
    let xs = f32::from(HOT_TRACK_X_STEPS);
    let cq = (cx.clamp(0.0, 1.0) * xs).round() as u8;
    ui::cached_rgba(&CACHE, (w, h, cq, rgb), 256, w, h, || {
        render_hot_track_rgba(w, h, f32::from(cq) / xs, rgb, 1.0)
    })
}
fn accent_u8(accent_rgb: [f32; 3]) -> [u8; 3] { rgb_f32_to_u8(glass_tone_rgb(accent_rgb)) }
fn running_bg(accent: [u8; 3]) -> Background { vgrad(&[(0.0, Color::from_rgba(1.0, 1.0, 1.0, 0.22)), (0.48, mix8(accent, WHITE, 0.68, 0.12)), (1.0, mix8(accent, BLACK, 0.74, 0.18))]) }
fn urgent_outer() -> Color { mix8(aero_palette::ATTENTION_PUMPKIN_RGB, BLACK, 0.52, 0.76) }
fn urgent_bevel(a: f32) -> Color { mix8(aero_palette::ATTENTION_PUMPKIN_RGB, WHITE, 0.62, a) }
fn drag_outer(accent: [u8; 3]) -> Color { mix8(accent, WHITE, 0.58, 0.92) }
fn drag_shadow(accent: [u8; 3]) -> Shadow { Shadow { color: mix8(accent, WHITE, 0.45, 0.54), offset: Vector::new(0.0, 0.0), blur_radius: 6.0 } }

fn pill_bg(s: &ButtonSpec, accent: [u8; 3]) -> Option<Background> {
    let pump = aero_palette::ATTENTION_PUMPKIN_RGB;
    if s.is_dragging { Some(vgrad(&[(0.0, Color::from_rgba(1.0, 1.0, 1.0, 0.84)), (0.45, mix8(accent, WHITE, 0.78, 0.58)), (1.0, mix8(accent, WHITE, 0.56, 0.62))])) }
    else if s.urgent_intensity > 0.01 && !s.active { let u = s.urgent_intensity.clamp(0.0, 1.0); Some(vgrad(&[(0.0, mix8(pump, WHITE, 0.36, 0.42 + 0.46 * u)), (0.45, rgba8(pump, 0.40 + 0.44 * u)), (1.0, mix8(pump, WHITE, 0.14, 0.42 + 0.42 * u))])) }
    else if s.active { Some(vgrad(&[(0.0, Color::from_rgba(1.0, 1.0, 1.0, 0.48)), (0.48, mix8(accent, WHITE, 0.74, 0.26)), (1.0, mix8(accent, WHITE, 0.56, 0.34))])) }
    else if s.launching || (!s.running && (s.hovered || s.flash_intensity > 0.01)) { Some(vgrad(&[(0.0, Color::from_rgba(1.0, 1.0, 1.0, 0.42)), (0.45, mix8(accent, WHITE, 0.76, 0.22)), (1.0, mix8(accent, WHITE, 0.58, 0.26))])) }
    else if s.running { Some(running_bg(accent)) } else { None }
}
fn place<'a>(el: impl Into<Element<'a, Message>>, w: f32, h: f32, ax: Horizontal, ay: Vertical) -> Element<'a, Message> {
    container(el).width(Length::Fixed(w)).height(Length::Fixed(h)).align_x(ax).align_y(ay).into()
}
fn bar<'a>(w: f32, h: f32, bg: Background) -> Element<'a, Message> {
    container(widget::space::horizontal()).width(Length::Fixed(w)).height(Length::Fixed(h)).class(box_class(Some(bg), Color::TRANSPARENT, 0.0, 0.0)).into()
}

pub fn view_task_button<'a>(group: &'a TaskGroup, spec: ButtonSpec) -> Element<'a, Message> {
    view_task_button_inner(group.task_icon_handle(spec.icon_size), group.dominant_rgb, spec)
}

pub fn view_task_button_parts<'a>(icon_name: &'a str, dominant_rgb: [u8; 3], spec: ButtonSpec) -> Element<'a, Message> {
    let icon_handle = aero_common::icons::icon_handle(icon_name, spec.icon_size, &["utilities-terminal", "application-x-executable"]);
    view_task_button_inner(icon_handle, dominant_rgb, spec)
}

fn view_task_button_inner<'a>(icon_handle: widget::icon::Handle, dominant_rgb: [u8; 3], spec: ButtonSpec) -> Element<'a, Message> {
    let (running, active, hov, flash, launch, drag) = (spec.running, spec.active, spec.hovered, spec.flash_intensity > 0.01, spec.launching, spec.is_dragging);
    let urgent = spec.urgent_intensity > 0.01 && !active;
    let show_glass = running || hov || flash || launch || urgent || drag;
    let (tp, bw, bh, sw) = (spec.tile_pos, spec.btn_width.max(0.0), spec.btn_height, 5.0_f32);
    if bw < 0.5 {
        return widget::space::horizontal().width(Length::Fixed(bw)).height(Length::Fixed(bh)).into();
    }
    let accent = accent_u8(spec.accent_rgb);
    let use_sliver = spec.grouped_sliver && bw >= sw + 16.0;
    let (mw, bg) = (if use_sliver { (bw - sw).max(16.0) } else { bw }, pill_bg(&spec, accent));
    let content_w = spec.content_width.map_or(mw, |cw| if use_sliver { (cw - sw).max(16.0) } else { cw }).max(mw);
    let is_clipped = spec.content_width.is_some() && mw + 0.25 < content_w;

    let icon: Element<'a, Message> = widget::icon::icon(icon_handle).size(spec.icon_size).into();
    let inner_content: Element<'a, Message> = if let Some(title) = spec.label {
        let sz = spec.label_font_size;
        let halo = container(ui::txt1(title.clone(), sz, Color::from_rgba(0.0, 0.0, 0.0, 0.14), false, true)).padding(Padding::new(0.0).top(0.5).left(0.5)).width(Length::Fill);
        let shad = container(ui::txt1(title.clone(), sz, Color::from_rgba(0.0, 0.0, 0.0, 0.36), false, true)).padding(Padding::new(0.0).top(1.0)).width(Length::Fill);
        let fg = ui::txt1(title, sz, Color::from_rgba(1.0, 1.0, 1.0, if active { 0.96 } else { 0.92 }), false, true);
        let (left_pad, icon_gap) = if let Some(cw) = spec.pin_compact_w {
            pin_label_padding(mw, cw, content_w, spec.icon_size as f32)
        } else {
            (7.0, 6.0)
        };
        container(row::with_children(vec![icon, stack(vec![halo.into(), shad.into(), fg]).width(Length::Fill).into()]).spacing(icon_gap).align_y(Vertical::Center))
            .width(Length::Fixed(content_w)).height(Length::Fixed(bh))
            .padding(Padding { top: 0.0, right: 8.0, bottom: 0.0, left: left_pad })
            .align_y(Vertical::Center).into()
    } else {
        place(icon, content_w, bh, Horizontal::Center, Vertical::Center)
    };
    let content: Element<'a, Message> = if is_clipped {
        // A clipping container still passes its own (narrower) max width down to the child,
        // so the fixed-size icon gets squeezed horizontally. A horizontal scrollable lays the
        // content out at its natural width and clips the overflow, keeping the icon static.
        let natural = container(inner_content).width(Length::Fixed(content_w)).height(Length::Fixed(bh)).align_x(Horizontal::Left).align_y(Vertical::Center);
        cosmic::iced::widget::scrollable(natural)
            .direction(cosmic::iced::widget::scrollable::Direction::Horizontal(cosmic::iced::widget::scrollable::Scrollbar::hidden()))
            .width(Length::Fixed(mw)).height(Length::Fixed(bh)).into()
    } else {
        inner_content
    };

    let outer_c = if drag { drag_outer(accent) } else if urgent { urgent_outer() } else { Color::from_rgba(0.0, 0.0, 0.0, AERO_PANEL_OUTER_BORDER_ALPHA) };
    let base = container(widget::space::horizontal()).width(Length::Fixed(mw)).height(Length::Fixed(bh))
        .class(ContainerClass::custom(move |t| container::Style {
            background: bg, border: Border { color: outer_c, width: if show_glass && tp == TilePosition::Single { 1.0 } else { 0.0 }, radius: tp.radius(t.cosmic().corner_radii.radius_xs[0]) },
            shadow: if drag && tp == TilePosition::Single { drag_shadow(accent) } else { Shadow::default() }, ..Default::default()
        }));
    let mut layers: Vec<Element<'a, Message>> = vec![base.into()];
    let (wu, hu) = ((content_w.round() as u32).max(1), (bh.round() as u32).max(1));

    if drag {
        let r = match tp { TilePosition::Single => Radius::from([1.0, 1.0, 0.0, 0.0]), TilePosition::First => Radius::from([1.0, 0.0, 0.0, 0.0]), TilePosition::Middle => Radius::from(0.0), TilePosition::Last => Radius::from([0.0, 1.0, 0.0, 0.0]) };
        let g = container(widget::space::horizontal()).width(Length::Fixed((mw - 2.0).max(1.0))).height(Length::Fixed((bh * 0.48).max(1.0)))
            .class(box_class(Some(vgrad(&[(0.0, Color::from_rgba(1.0, 1.0, 1.0, 0.44)), (0.55, Color::from_rgba(1.0, 1.0, 1.0, 0.16)), (1.0, Color::from_rgba(1.0, 1.0, 1.0, 0.0))])), Color::TRANSPARENT, 0.0, r));
        layers.push(container(g).width(Length::Fixed(mw)).height(Length::Fixed(bh)).padding(Padding::new(0.0).top(1.0)).align_x(Horizontal::Center).align_y(Vertical::Top).into());
    } else {
        let base_glow: Option<(image::Handle, f32)> = if urgent {
            Some((hot_glow(wu, hu, 0.5, aero_palette::ATTENTION_PUMPKIN_RGB), (0.40 + 0.55 * spec.urgent_intensity).clamp(0.0, 1.0)))
        } else if launch {
            Some((hot_glow(wu, hu, 0.5, dominant_rgb), 0.85))
        } else if running {
            Some((tile_glow(wu, hu, active), 1.0))
        } else {
            None
        };
        if let Some((h, op)) = base_glow {
            layers.push(image(h).width(Length::Fixed(mw)).height(Length::Fixed(bh)).content_fit(ContentFit::Fill).opacity(op).into());
        }
        if let Some((cx, opacity)) = spec.hover_glow {
            layers.push(image(hot_glow(wu, hu, cx, dominant_rgb)).width(Length::Fixed(mw)).height(Length::Fixed(bh)).content_fit(ContentFit::Fill).opacity((0.92 * opacity).clamp(0.0, 1.0)).into());
        }
    }
    if flash {
        layers.push(image(hot_glow(wu, hu, 0.5, accent)).width(Length::Fixed(mw)).height(Length::Fixed(bh)).content_fit(ContentFit::Fill).opacity((spec.flash_intensity * 0.96).clamp(0.0, 1.0)).into());
    }

    if show_glass && tp == TilePosition::Single {
        if mw >= 4.0 {
            let bc = if drag { Color::from_rgba(1.0, 1.0, 1.0, 0.94) } else if urgent { urgent_bevel(0.65 + 0.25 * spec.urgent_intensity) }
                else { Color::from_rgba(1.0, 1.0, 1.0, if flash { (0.55 + 0.40 * spec.flash_intensity).min(0.95) } else if active { 0.80 } else if launch { 0.72 } else { 0.46 }) };
            layers.push(place(container(widget::space::horizontal()).width(Length::Fixed((mw - 2.0).max(1.0))).height(Length::Fixed((bh - 2.0).max(1.0))).class(box_class(None, bc, 1.0, tp.radius(1.0))), mw, bh, Horizontal::Center, Vertical::Center));
        }
    } else if show_glass {
        let e = tile_edge_decorations(tp, active, spec.left_neighbor_active, spec.right_neighbor_active);
        for (k, ax) in [(e.left_seam, Horizontal::Left), (e.right_seam, Horizontal::Right)] {
            let (sbg, sh) = match k {
                EdgeSeamKind::None => continue,
                EdgeSeamKind::FocusBoundary => (vgrad(&[(0.0, Color::from_rgba(0.0, 0.0, 0.0, 0.24)), (0.5, Color::from_rgba(0.0, 0.0, 0.0, 0.34)), (1.0, Color::from_rgba(0.0, 0.0, 0.0, 0.26))]), (bh - 2.0).max(1.0)),
                EdgeSeamKind::Subtle => (vgrad(&[(0.0, Color::from_rgba(0.0, 0.0, 0.0, 0.07)), (0.5, Color::from_rgba(0.0, 0.0, 0.0, 0.16)), (1.0, Color::from_rgba(0.0, 0.0, 0.0, 0.09))]), (bh - 6.0).max(1.0)),
            };
            layers.push(place(bar(1.0, sh, sbg), mw, bh, ax, Vertical::Center));
        }
        let hl = vgrad(&[(0.0, Color::from_rgba(1.0, 1.0, 1.0, 0.72)), (0.5, Color::from_rgba(1.0, 1.0, 1.0, 0.56)), (1.0, Color::from_rgba(1.0, 1.0, 1.0, 0.38))]);
        for (f, ax) in [(e.focus_highlight_left, Horizontal::Left), (e.focus_highlight_right, Horizontal::Right)] { if f { layers.push(place(bar(1.0, (bh - 2.0).max(1.0), hl), mw, bh, ax, Vertical::Center)); } }
        if active { layers.push(container(bar(mw, 1.0, Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.42)))).width(Length::Fixed(mw)).height(Length::Fixed(bh)).padding(Padding::new(0.0).top(1.0)).align_x(Horizontal::Center).align_y(Vertical::Top).into()); }
    }
    layers.push(content);
    let pill = stack(layers).width(Length::Fixed(mw)).height(Length::Fixed(bh));

    let button: Element<'a, Message> = if use_sliver {
        let (ih, sb) = ((bh - 2.0).max(1.0), if drag { drag_outer(accent) } else { Color::from_rgba(0.0, 0.0, 0.0, AERO_PANEL_OUTER_BORDER_ALPHA) });
        let sbc = if drag { Color::from_rgba(1.0, 1.0, 1.0, 0.94) } else if urgent { urgent_bevel(0.65 + 0.25 * spec.urgent_intensity) } else { Color::from_rgba(1.0, 1.0, 1.0, if active { 0.80 } else { 0.46 }) };
        let bev = container(widget::space::horizontal()).width(Length::Fixed((sw - 3.0).max(1.0))).height(Length::Fixed((bh - 4.0).max(1.0))).class(box_class(None, sbc, 1.0, [0.0, 1.0, 1.0, 0.0]));
        let mid = row::with_children(vec![
            stack(vec![bar(sw - 1.0, ih, bg.unwrap_or_else(|| running_bg(accent))), place(bev, sw - 1.0, ih, Horizontal::Center, Vertical::Center)]).width(Length::Fixed(sw - 1.0)).height(Length::Fixed(ih)).into(),
            container(widget::space::horizontal()).width(Length::Fixed(1.0)).height(Length::Fixed(ih)).class(bg_class(sb)).into(),
        ]).spacing(0).width(Length::Fixed(sw)).height(Length::Fixed(ih));
        let hb = || container(widget::space::horizontal()).width(Length::Fixed(sw)).height(Length::Fixed(1.0)).class(bg_class(sb)).into();
        row::with_children(vec![pill.into(), column::with_children(vec![hb(), mid.into(), hb()]).spacing(0).width(Length::Fixed(sw)).height(Length::Fixed(bh)).into()]).spacing(0).align_y(Vertical::Center).into()
    } else { pill.into() };

    if drag || !spec.interactive { return button; }
    let (gi, wi, ax, bw_i) = (spec.group_idx, spec.win_idx, spec.anchor_x, bw.round() as i32);
    // Hover tracking is owned by the taskbar-level MouseArea so gaps between groups
    // stay part of the hover track; each button keeps only its press/scroll actions.
    mouse_area(button)
        .on_press(Message::ButtonPress { group_idx: gi, win_idx: wi, anchor_x: ax, btn_w: bw_i })
        .on_middle_press(Message::LaunchNewInstance(gi))
        .on_right_press(Message::OpenTaskMenu { group_idx: gi, win_idx: wi, anchor_x: ax, btn_w: bw_i })
        .on_scroll(move |delta| Message::ScrollGroup { group_idx: gi, delta }).into()
}

pub fn wrap_shared_group_frame<'a>(tiles: Vec<Element<'a, Message>>, total_w: f32, h: f32, any_active: bool, any_urgent: bool, drag: bool, accent_rgb: [f32; 3]) -> Element<'a, Message> {
    let accent = accent_u8(accent_rgb);
    let oc = if drag { drag_outer(accent) } else if any_urgent { urgent_outer() } else { Color::from_rgba(0.0, 0.0, 0.0, AERO_PANEL_OUTER_BORDER_ALPHA) };
    let bc = if drag { Color::from_rgba(1.0, 1.0, 1.0, 0.94) } else if any_urgent { urgent_bevel(0.80) } else { Color::from_rgba(1.0, 1.0, 1.0, if any_active { 0.56 } else { 0.46 }) };
    let bev = container(widget::space::horizontal()).width(Length::Fixed((total_w - 2.0).max(1.0))).height(Length::Fixed((h - 2.0).max(1.0))).class(box_class(None, bc, 1.0, 1.0));
    let outer = container(widget::space::horizontal()).width(Length::Fixed(total_w)).height(Length::Fixed(h))
        .class(ContainerClass::custom(move |t| container::Style { border: Border { color: oc, width: 1.0, radius: Radius::from(t.cosmic().corner_radii.radius_xs[0]) }, shadow: if drag { drag_shadow(accent) } else { Shadow::default() }, ..Default::default() }));
    stack(vec![row::with_children(tiles).spacing(0).align_y(Vertical::Center).into(), place(bev, total_w, h, Horizontal::Center, Vertical::Center), outer.into()]).width(Length::Fixed(total_w)).height(Length::Fixed(h)).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn middle_focused_group_borders_are_pixel_symmetric() {
        let (f, m, l) = (tile_edge_decorations(TilePosition::First, false, false, true), tile_edge_decorations(TilePosition::Middle, true, false, false), tile_edge_decorations(TilePosition::Last, false, true, false));
        assert_eq!((f.left_seam, f.right_seam, l.left_seam, l.right_seam), (EdgeSeamKind::None, EdgeSeamKind::FocusBoundary, EdgeSeamKind::FocusBoundary, EdgeSeamKind::None));
        assert!(m.focus_highlight_left && m.focus_highlight_right && m.left_seam == EdgeSeamKind::None && m.right_seam == EdgeSeamKind::None);
    }
    #[test] fn first_or_last_focused_and_unfocused_groups_never_double_seam() {
        let (f, m, l) = (tile_edge_decorations(TilePosition::First, true, false, false), tile_edge_decorations(TilePosition::Middle, false, true, false), tile_edge_decorations(TilePosition::Last, false, false, false));
        assert!(f.focus_highlight_right && f.right_seam == EdgeSeamKind::None && m.left_seam == EdgeSeamKind::FocusBoundary && m.right_seam == EdgeSeamKind::Subtle && l.left_seam == EdgeSeamKind::None);
        let (f, m, l) = (tile_edge_decorations(TilePosition::First, false, false, false), tile_edge_decorations(TilePosition::Middle, false, false, true), tile_edge_decorations(TilePosition::Last, true, false, false));
        assert!(f.right_seam == EdgeSeamKind::Subtle && m.left_seam == EdgeSeamKind::None && m.right_seam == EdgeSeamKind::FocusBoundary && l.focus_highlight_left && l.left_seam == EdgeSeamKind::None);
        let (f, m, l) = (tile_edge_decorations(TilePosition::First, false, false, false), tile_edge_decorations(TilePosition::Middle, false, false, false), tile_edge_decorations(TilePosition::Last, false, false, false));
        assert_eq!((f.right_seam, m.left_seam, m.right_seam, l.left_seam), (EdgeSeamKind::Subtle, EdgeSeamKind::None, EdgeSeamKind::Subtle, EdgeSeamKind::None));
    }
    #[test] fn pin_label_padding_matches_compact_center_and_steady_labeled_endpoints() {
        // Standard 40px bar: compact_w = 60, target_w = 160, icon = 32.
        let (l0, g0) = pin_label_padding(60.0, 60.0, 160.0, 32.0);
        assert!((l0 - 14.0).abs() < 1e-4 && (l0 + 32.0 + g0 - 60.0).abs() < 1e-4);
        let (l1, g1) = pin_label_padding(160.0, 60.0, 160.0, 32.0);
        assert!((l1 - 7.0).abs() < 1e-4 && (g1 - 6.0).abs() < 1e-4);
        // Small 30px bar: compact_w = 38, target_w = 144, icon = 20.
        let (sl0, sg0) = pin_label_padding(38.0, 38.0, 144.0, 20.0);
        assert!((sl0 - 9.0).abs() < 1e-4 && (sl0 + 20.0 + sg0 - 38.0).abs() < 1e-4);
    }
}
