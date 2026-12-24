//! The bottom row, and the message about a filter that cannot be used.

use gpui::prelude::*;
use gpui::{Context, div, px};
use gpui_component::{Icon, IconName, Sizable};

use super::main_view::MainView;
use super::text;
use super::theme::{Palette, SMALL_SIZE, tint};

impl MainView {
    pub fn render_status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let (state_color, state) =
            if self.state.is_paused() { (palette.warning, "Paused") } else { (palette.success, "Live") };
        let selected = match self.state.selected_count() {
            0 | 1 => None,
            selected => Some(format!("{} selected", text::count(selected))),
        };
        let feedback = self.feedback.clone().map(|feedback| {
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(Icon::new(IconName::Check).xsmall().text_color(palette.success))
                .child(feedback)
        });
        div()
            .flex_none()
            .h(px(28.0))
            .px_3()
            .flex()
            .items_center()
            .gap_4()
            .bg(palette.surface)
            .border_t_1()
            .border_color(palette.border)
            .text_size(SMALL_SIZE)
            .text_color(palette.muted)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().size(px(8.0)).rounded_full().bg(state_color))
                    .child(state),
            )
            .children(selected)
            .children(feedback)
            .child(div().flex_1())
            .child(self.describe_size())
    }

    fn describe_size(&self) -> String {
        let shown = text::count(self.state.store.shown_len());
        let kept = text::count(self.state.counts.total());
        let limit = if self.state.store.has_dropped_lines() { ", older ones dropped" } else { "" };
        format!("{shown} of {kept} lines{limit}")
    }

    pub fn render_filter_error(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let palette = Palette::of(cx);
        let error = self.filter_error.clone()?;
        let strip = div()
            .flex_none()
            .px_3()
            .py_2()
            .flex()
            .items_center()
            .gap_2()
            .bg(tint(palette.error))
            .border_b_1()
            .border_color(palette.border)
            .child(Icon::new(IconName::CircleAlert).small().text_color(palette.error))
            .child(div().min_w_0().child(format!("{error}. The last valid search is still in use.")));
        Some(strip)
    }
}
