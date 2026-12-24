//! The whole line that was chosen last, with every field of a JSON line.

use gpui::prelude::*;
use gpui::{Context, FontWeight, SharedString, div, px, relative};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::{ActiveTheme, Icon, IconName, Sizable};

use super::log_row::{render_badge, time_of};
use super::main_view::{MainView, WindowWidth};
use super::theme::{Palette, SECTION_SIZE, SMALL_SIZE};
use crate::entry::{Body, Field, LogEntry};

const WIDTH: f32 = 340.0;
/// Below the log in a narrow window.
const MAX_HEIGHT_SHARE: f32 = 0.5;

impl MainView {
    pub fn render_details(
        &self,
        width: WindowWidth,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let entry = self.state.detailed_entry()?.clone();
        let palette = Palette::of(cx);
        let mut fields = Vec::new();
        for (index, field) in entry.fields.iter().enumerate() {
            fields.push(render_field(index, field, cx).into_any_element());
        }
        let has_fields = !fields.is_empty();
        let content = div()
            .id("details")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px_4()
            .pb_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(self.render_origin(&entry, cx))
            .child(render_whole_message(&entry, cx))
            .when(has_fields, |content| content.child(div().flex().flex_col().children(fields)));
        let panel = div()
            .flex_none()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(palette.surface)
            .border_color(palette.border)
            .child(self.render_details_header(cx))
            .child(content);
        Some(match width {
            WindowWidth::Wide => panel.w(px(WIDTH)).h_full().border_l_1(),
            WindowWidth::Narrow => panel.w_full().h(relative(MAX_HEIGHT_SHARE)).border_t_1(),
        })
    }

    fn render_details_header(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let close = Button::new("close-details")
            .icon(IconName::Close)
            .small()
            .ghost()
            .accessibility_label("Close the details")
            .tooltip("Close the details (Enter)")
            .on_click(cx.listener(|this, _, _, cx| {
                this.state.shows_details = false;
                cx.notify();
            }));
        let copy = Button::new("copy-line")
            .icon(IconName::Copy)
            .small()
            .ghost()
            .accessibility_label("Copy the selected lines")
            .tooltip_with_action("Copy the selected lines", &super::log_list::Copy, Some("LogList"))
            .on_click(cx.listener(|this, _, _, cx| this.copy_selection(cx)));
        div()
            .flex_none()
            .h(px(44.0))
            .pl_4()
            .pr_2()
            .flex()
            .items_center()
            .child(div().flex_1().text_size(SECTION_SIZE).font_weight(FontWeight::SEMIBOLD).child("Details"))
            .child(copy)
            .child(close)
    }

    /// Where and when the line came from.
    fn render_origin(&self, entry: &LogEntry, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let has_badge = entry.level.is_some() || entry.is_notice();
        div()
            .flex_none()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .text_size(SMALL_SIZE)
            .when(has_badge, |row| row.child(render_badge(entry, &palette)))
            .child(
                div().text_color(palette.source(entry.source)).child(self.state.names[entry.source].clone()),
            )
            .children(time_of(entry).map(|time| div().text_color(palette.muted).child(time.to_string())))
    }
}

fn render_whole_message(entry: &LogEntry, cx: &Context<MainView>) -> impl IntoElement + use<> {
    let palette = Palette::of(cx);
    let message = match &entry.body {
        Body::Json { message, .. } => message,
        Body::Text(text) | Body::Notice(text) => text,
    };
    div()
        .flex_none()
        .p_3()
        .rounded(cx.theme().radius_lg)
        .border_1()
        .border_color(palette.border)
        .bg(palette.ground)
        .font_family(cx.theme().mono_font_family.clone())
        .text_size(SMALL_SIZE)
        .child(message.clone())
}

/// One field. A click copies its value.
fn render_field(index: usize, field: &Field, cx: &Context<MainView>) -> impl IntoElement + use<> {
    let palette = Palette::of(cx);
    let group = SharedString::from(format!("field-{index}"));
    let (name, value) = (field.name.clone(), field.value.clone());
    let copy_hint = div()
        .flex_none()
        .invisible()
        .group_hover(group.clone(), |icon| icon.visible())
        .child(Icon::new(IconName::Copy).xsmall().text_color(palette.muted));
    div()
        .id(("field", index))
        .group(group)
        .flex_none()
        .py_2()
        .flex()
        .gap_2()
        .border_b_1()
        .border_color(palette.border)
        .text_size(SMALL_SIZE)
        .cursor_pointer()
        .hover(|row| row.bg(palette.muted.opacity(0.08)))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.copy(value.clone(), format!("Copied the value of {name}"), cx);
        }))
        .child(div().flex_none().w(px(100.0)).truncate().text_color(palette.muted).child(field.name.clone()))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_family(cx.theme().mono_font_family.clone())
                .child(field.value.clone()),
        )
        .child(copy_hint)
}
