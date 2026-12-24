//! The whole line that was chosen last, with every field of a JSON line.

use gpui::prelude::*;
use gpui::{Context, div, px, relative};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::{ActiveTheme, Sizable};

use super::main_view::MainView;
use crate::entry::Field;

const MAX_HEIGHT_SHARE: f32 = 0.45;
const NAME_WIDTH: f32 = 130.0;

impl MainView {
    pub fn render_details(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let entry = self.state.detailed_entry()?.clone();
        let fields: Vec<_> =
            entry.fields.iter().enumerate().map(|(index, field)| render_field(index, field, cx)).collect();
        let theme = cx.theme();
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .child(div().text_color(theme.muted_foreground).child(self.state.names[entry.source].clone()))
            .child(Button::new("close-details").label("Close").xsmall().ghost().on_click(cx.listener(
                |this, _, _, cx| {
                    this.state.shows_details = false;
                    cx.notify();
                },
            )));
        let panel = div()
            .id("details")
            .min_h_0()
            .max_h(relative(MAX_HEIGHT_SHARE))
            .overflow_y_scroll()
            .p_2()
            .border_t_1()
            .border_color(theme.border)
            .bg(theme.secondary)
            .child(header)
            .child(
                div()
                    .font_family(theme.mono_font_family.clone())
                    .text_size(theme.mono_font_size)
                    .child(div().pb_1().child(entry.to_string()))
                    .children(fields),
            );
        Some(panel)
    }
}

/// One field. A click copies its value.
fn render_field(index: usize, field: &Field, cx: &Context<MainView>) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let hover_color = theme.list_hover;
    let (name, value) = (field.name.clone(), field.value.clone());
    div()
        .id(("field", index))
        .flex()
        .gap_2()
        .cursor_pointer()
        .hover(|row| row.bg(hover_color))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.copy(value.clone(), format!("Copied the value of {name}"), cx);
        }))
        .child(
            div()
                .flex_none()
                .w(px(NAME_WIDTH))
                .overflow_hidden()
                .text_ellipsis()
                .text_color(theme.blue)
                .child(field.name.clone()),
        )
        .child(div().flex_1().min_w_0().child(field.value.clone()))
}
