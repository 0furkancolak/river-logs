//! The sources: what they are, how they are doing, and whether their lines are shown.

use gpui::prelude::*;
use gpui::{Context, FontWeight, div, px};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::switch::Switch;
use gpui_component::tooltip::Tooltip;
use gpui_component::{Icon, IconName, Sizable};

use super::main_view::MainView;
use super::text;
use super::theme::{Palette, SECTION_SIZE, SMALL_SIZE};
use crate::entry::SourceId;
use crate::sources::SourceState;

const WIDTH: f32 = 232.0;
const DOT_SIZE: f32 = 8.0;

impl MainView {
    pub fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let mut sources = Vec::new();
        for source in 0..self.state.names.len() {
            sources.push(self.render_source(source, cx).into_any_element());
        }
        div()
            .id("sources")
            .flex_none()
            .w(px(WIDTH))
            .h_full()
            .overflow_y_scroll()
            .p_2()
            .flex()
            .flex_col()
            .gap_1()
            .bg(palette.ground)
            .border_r_1()
            .border_color(palette.border)
            .child(self.render_sidebar_header(cx))
            .children(sources)
    }

    fn render_sidebar_header(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let has_hidden = !self.state.wanted_filter.hidden_sources.is_empty();
        div()
            .flex_none()
            .h(px(32.0))
            .px_2()
            .flex()
            .items_center()
            .justify_between()
            .text_size(SECTION_SIZE)
            .font_weight(FontWeight::SEMIBOLD)
            .child("Sources")
            .when(has_hidden, |header| {
                header.child(Button::new("show-all").label("Show all").xsmall().ghost().on_click(
                    cx.listener(|this, _, _, cx| {
                        this.change_filter(|state| state.wanted_filter.hidden_sources.clear(), cx);
                    }),
                ))
            })
    }

    fn render_source(&self, source: SourceId, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let is_shown = !self.state.wanted_filter.hidden_sources.contains(&source);
        let name = self.state.names[source].clone();
        let switch = Switch::new(("source-switch", source))
            .small()
            .checked(is_shown)
            .accessibility_label(format!("Show the lines of {name}"))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.change_filter(|state| state.toggle_source(source), cx);
            }));
        let full_name = name.clone();
        div()
            .id(("source", source))
            .flex_none()
            .px_2()
            .py(px(6.0))
            .flex()
            .items_center()
            .gap_2()
            .rounded(px(6.0))
            .hover(|row| row.bg(palette.muted.opacity(0.08)))
            .tooltip(move |window, cx| Tooltip::new(full_name.clone()).build(window, cx))
            .child(div().flex_none().size(px(DOT_SIZE)).rounded_full().bg(palette.source(source)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .when(!is_shown, |texts| texts.opacity(0.55))
                    .child(div().truncate().child(name))
                    .child(self.render_source_state(source, cx)),
            )
            .child(switch)
    }

    fn render_source_state(&self, source: SourceId, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let state = self.state.source_states[source];
        let (icon, name) = describe(state);
        div()
            .flex()
            .items_center()
            .gap_1()
            .text_size(SMALL_SIZE)
            .text_color(palette.muted)
            .child(Icon::new(icon).xsmall().text_color(palette.state(state)))
            .child(div().flex_1().min_w_0().truncate().child(name))
            .child(div().flex_none().child(text::count(self.state.counts.of_source(source))))
    }
}

fn describe(state: SourceState) -> (IconName, &'static str) {
    match state {
        SourceState::Starting => (IconName::LoaderCircle, "Starting"),
        SourceState::Running => (IconName::CircleCheck, "Following"),
        SourceState::Interrupted => (IconName::TriangleAlert, "Retrying"),
        SourceState::Ended => (IconName::CircleX, "Ended"),
    }
}
