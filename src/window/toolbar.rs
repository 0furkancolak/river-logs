//! The patterns, the levels and the sources.

use gpui::prelude::*;
use gpui::{Context, div, px};
use gpui_component::button::Button;
use gpui_component::input::Input;
use gpui_component::{ActiveTheme, Selectable, Sizable};

use super::colors::{level_color, source_color};
use super::main_view::MainView;
use crate::entry::{Level, SourceId};
use crate::filter::{Scope, Syntax};

const INPUT_MIN_WIDTH: f32 = 140.0;
/// Room for three rows. More sources scroll.
const SOURCES_MAX_HEIGHT: f32 = 84.0;

impl MainView {
    pub fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap_2()
            .p_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(self.render_patterns(cx))
            .child(self.render_levels(cx))
            .child(self.render_sources(cx))
    }

    fn render_patterns(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let spec = &self.state.wanted_filter;
        let field = |input| div().flex_1().min_w(px(INPUT_MIN_WIDTH)).child(Input::new(input).small());
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(field(&self.include_input))
            .child(field(&self.exclude_input))
            .child(
                switch("regex", "Regex", spec.syntax == Syntax::Regex)
                    .tooltip("Read both patterns as regular expressions")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.change_filter(
                            |state| state.wanted_filter.syntax = state.wanted_filter.syntax.toggled(),
                            cx,
                        );
                    })),
            )
            .child(
                switch("fields", "JSON fields", spec.scope == Scope::AllFields)
                    .tooltip("Search every field of JSON lines too")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.change_filter(
                            |state| state.wanted_filter.scope = state.wanted_filter.scope.toggled(),
                            cx,
                        );
                    })),
            )
    }

    fn render_levels(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let levels = std::iter::once(None).chain(Level::ALL.map(Some));
        let buttons: Vec<_> = levels.map(|level| self.render_level(level, cx)).collect();
        div().flex().flex_wrap().gap_1().children(buttons)
    }

    fn render_level(&self, level: Option<Level>, cx: &mut Context<Self>) -> Button {
        let label = level.map_or("ALL", Level::label);
        let color = level.map_or(cx.theme().foreground, |level| level_color(cx.theme(), level));
        switch(label, label, self.state.wanted_filter.min_level == level)
            .text_color(color)
            .tooltip("Lowest level to show")
            .on_click(cx.listener(move |this, _, _, cx| {
                this.change_filter(|state| state.wanted_filter.min_level = level, cx);
            }))
    }

    fn render_sources(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let sources: Vec<_> =
            (0..self.state.names.len()).map(|source| self.render_source(source, cx)).collect();
        div()
            .id("sources")
            .max_h(px(SOURCES_MAX_HEIGHT))
            .overflow_y_scroll()
            .flex()
            .flex_wrap()
            .gap_1()
            .children(sources)
    }

    fn render_source(&self, source: SourceId, cx: &mut Context<Self>) -> Button {
        let is_hidden = self.state.wanted_filter.hidden_sources.contains(&source);
        let theme = cx.theme();
        let color = if is_hidden { theme.muted_foreground } else { source_color(theme, source) };
        let mark = if is_hidden { "○" } else { "●" };
        switch(("source", source), "", !is_hidden)
            .label(format!("{mark} {}", self.state.names[source]))
            .text_color(color)
            .tooltip("Show or hide this source")
            .on_click(cx.listener(move |this, _, _, cx| {
                this.change_filter(|state| state.toggle_source(source), cx);
            }))
    }
}

/// A button that stays pressed while its setting is on.
fn switch(id: impl Into<gpui::ElementId>, label: &'static str, is_on: bool) -> Button {
    Button::new(id).label(label).small().outline().selected(is_on)
}
