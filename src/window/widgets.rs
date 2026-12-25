//! Buttons and other parts that look the same everywhere in the window.

use gpui::prelude::*;
use gpui::{AnyElement, App, Div, FontWeight, Hsla, MouseButton, SharedString, div, px};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::{Icon, IconNamed, Selectable, Sizable};

use super::theme::{BODY_SIZE, CONTROL_HEIGHT, Palette, SMALL_SIZE, TITLE_SIZE};

const EMPTY_TEXT_WIDTH: f32 = 420.0;
const EMPTY_ICON_SIZE: f32 = 32.0;

/// A quiet button with an icon only. The name is for screen readers.
pub fn icon_button(id: impl Into<gpui::ElementId>, icon: impl IconNamed, name: &'static str) -> Button {
    Button::new(id).icon(Icon::new(icon)).ghost().size(CONTROL_HEIGHT).accessibility_label(name)
}

/// The same for places with less room, such as rows.
pub fn small_icon_button(id: impl Into<gpui::ElementId>, icon: impl IconNamed, name: &'static str) -> Button {
    icon_button(id, icon, name).small().size(px(20.0)).tooltip(name)
}

pub fn text_button(id: impl Into<gpui::ElementId>, label: impl Into<SharedString>) -> Button {
    Button::new(id).label(label).ghost().h(CONTROL_HEIGHT).px(px(8.0))
}

/// One of several choices beside each other.
pub fn choice(id: &'static str, is_chosen: bool, palette: &Palette) -> Button {
    let label = div()
        .text_color(if is_chosen { palette.text } else { palette.muted })
        .when(is_chosen, |label| label.font_weight(FontWeight::SEMIBOLD))
        .child(id);
    Button::new(id)
        .child(label)
        .ghost()
        .h(px(24.0))
        .px(px(8.0))
        .accessibility_label(id)
        .selected(is_chosen)
        .aria_selected(is_chosen)
        .when(is_chosen, |button| button.bg(palette.hover))
}

/// Shows which color stands for something.
pub fn swatch(color: Hsla) -> Div {
    div().size(px(8.0)).flex_none().bg(color)
}

pub fn title(text: impl Into<SharedString>) -> Div {
    div().text_size(TITLE_SIZE).font_weight(FontWeight::SEMIBOLD).truncate().child(text.into())
}

/// The name of a part of the window, with a sentence that explains it.
pub fn section_heading(name: &'static str, explanation: &'static str, palette: &Palette) -> Div {
    div()
        .px(px(12.0))
        .pt(px(12.0))
        .pb(px(4.0))
        .child(div().font_weight(FontWeight::SEMIBOLD).child(name))
        .child(div().text_size(SMALL_SIZE).text_color(palette.muted).child(explanation))
}

/// Free space that moves the window, as a title bar does.
pub fn window_handle() -> Div {
    div().h_full().flex_1().min_w(px(16.0)).when(cfg!(target_os = "macos"), |handle| {
        handle.on_mouse_down(MouseButton::Left, |event, window, _| {
            if event.click_count > 1 {
                window.titlebar_double_click();
            } else {
                window.start_window_move();
            }
        })
    })
}

pub fn empty_icon(icon: impl IconNamed, palette: &Palette) -> AnyElement {
    Icon::new(icon).size(px(EMPTY_ICON_SIZE)).text_color(palette.muted).into_any_element()
}

/// Fills an area that has nothing else to show: what happened, why, and what can be done.
pub fn empty_state(
    icon: AnyElement,
    heading: &'static str,
    text: &'static str,
    action: Option<Button>,
    cx: &App,
) -> Div {
    use gpui_component::ActiveTheme;
    let palette = Palette::of(cx);
    div()
        .absolute()
        .inset_0()
        .p(px(16.0))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .font_family(cx.theme().font_family.clone())
        .text_size(BODY_SIZE)
        .child(icon)
        .child(title(heading))
        .child(div().max_w(px(EMPTY_TEXT_WIDTH)).text_center().text_color(palette.muted).child(text))
        .children(action.map(|action| div().pt(px(8.0)).child(action)))
}
