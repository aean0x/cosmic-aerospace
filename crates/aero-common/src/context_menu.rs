// SPDX-License-Identifier: GPL-3.0-only
use cosmic::iced::{Font, font, window};
use cosmic::widget::{self, menu};
use cosmic::{Element, surface};

pub fn segoe_ui() -> Font { Font { family: font::Family::Name("Segoe UI"), ..Font::DEFAULT } }
pub fn segoe_ui_semibold() -> Font { Font { family: font::Family::Name("Segoe UI"), weight: font::Weight::Semibold, ..Font::DEFAULT } }
pub fn win7_light_menu_theme() -> cosmic::Theme { cosmic::theme::system_light() }

pub fn context_menu_item<M: Clone + 'static>(label: impl Into<String>, on_press: M) -> menu::Tree<M> {
    menu::Tree::new(Element::from(menu::menu_button(vec![widget::text::body(label.into()).into()]).on_press(on_press)))
}

pub fn win7_context_menu<'a, M: Clone + 'static, F: Fn(surface::Action<M>) -> M + Send + Sync + 'static>(
    target: impl Into<Element<'a, M>>, items: Vec<menu::Tree<M>>, window_id: Option<window::Id>, item_width: u16, on_surface_action: F,
) -> Element<'a, M> {
    let mut cm = widget::context_menu(target, Some(items)).item_width(menu::ItemWidth::Uniform(item_width)).on_surface_action(on_surface_action);
    if let Some(id) = window_id { cm = cm.window_id(id); }
    cm.into()
}
