//! The second row: the level, the exclusion and how the patterns are read.

use gpui::prelude::*;
use gpui::{Context, div, px};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::Input;
use gpui_component::{Icon, IconName, Selectable, Sizable};

use super::main_view::MainView;
use super::text;
use super::theme::{Palette, SMALL_SIZE, level_icon, tint};
use crate::entry::Level;
use crate::filter::{Scope, Syntax};

const EXCLUSION_WIDTH: f32 = 200.0;
const EXCLUSION_MIN_WIDTH: f32 = 140.0;
/// The levels worth a button. The command line can choose the others too.
const COMMON_LEVELS: [Level; 4] = [Level::Error, Level::Warn, Level::Info, Level::Debug];

impl MainView {
    pub fn render_filter_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let exclusion = Input::new(&self.exclude_input)
            .small()
            .prefix(Icon::new(IconName::EyeOff).xsmall().text_color(palette.muted))
            .cleanable(true);
        div()
            .flex_none()
            .px_3()
            .pb_3()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .bg(palette.surface)
            .border_b_1()
            .border_color(palette.border)
            .child(self.render_levels(cx))
            .child(div().flex_1().min_w(px(EXCLUSION_MIN_WIDTH)).max_w(px(EXCLUSION_WIDTH)).child(exclusion))
            .child(self.render_syntax_button(cx))
            .child(self.render_scope_button(cx))
    }

    fn render_levels(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let chosen = self.state.wanted_filter.min_level;
        let uncommon = chosen.filter(|level| !COMMON_LEVELS.contains(level));
        let mut buttons = vec![self.render_level(None, cx)];
        for level in COMMON_LEVELS.into_iter().chain(uncommon) {
            buttons.push(self.render_level(Some(level), cx));
        }
        div()
            .flex_none()
            .flex()
            .gap_1()
            .p(px(2.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(palette.border)
            .bg(palette.ground)
            .children(buttons)
    }

    fn render_level(&self, level: Option<Level>, cx: &mut Context<Self>) -> Button {
        let palette = Palette::of(cx);
        let is_chosen = self.state.wanted_filter.min_level == level;
        let button = match level {
            None => Button::new("all-levels").label("All").tooltip("Show every level"),
            Some(level) => {
                let icon = Icon::new(level_icon(level)).text_color(palette.level(level));
                let number = text::count(self.lines_of_level(level));
                Button::new(level.label())
                    .icon(icon)
                    .label(level_name(level))
                    .child(div().text_size(SMALL_SIZE).text_color(palette.muted).child(number))
                    .tooltip(format!("Hide everything below {}", level_name(level).to_lowercase()))
            }
        };
        button
            .ghost()
            .small()
            .selected(is_chosen)
            .aria_selected(is_chosen)
            .when(is_chosen, |button| button.bg(palette.surface).border_1().border_color(palette.border))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.change_filter(|state| state.wanted_filter.min_level = level, cx);
            }))
    }

    /// Fatal lines have no button of their own and are the worst errors.
    fn lines_of_level(&self, level: Level) -> usize {
        let fatal = if level == Level::Error { self.state.counts.of_level(Level::Fatal) } else { 0 };
        self.state.counts.of_level(level) + fatal
    }

    fn render_syntax_button(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let is_on = self.state.wanted_filter.syntax == Syntax::Regex;
        switch("regex", "Regex", is_on, cx).tooltip("Read both patterns as regular expressions").on_click(
            cx.listener(|this, _, _, cx| {
                this.change_filter(
                    |state| state.wanted_filter.syntax = state.wanted_filter.syntax.toggled(),
                    cx,
                );
            }),
        )
    }

    fn render_scope_button(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let is_on = self.state.wanted_filter.scope == Scope::AllFields;
        switch("fields", "JSON fields", is_on, cx).tooltip("Search every field of JSON lines too").on_click(
            cx.listener(|this, _, _, cx| {
                this.change_filter(
                    |state| state.wanted_filter.scope = state.wanted_filter.scope.toggled(),
                    cx,
                );
            }),
        )
    }
}

/// A button that stays marked while its setting is on.
fn switch(id: &'static str, label: &'static str, is_on: bool, cx: &Context<MainView>) -> Button {
    let accent = Palette::of(cx).accent;
    Button::new(id).label(label).small().outline().selected(is_on).toggled(is_on).when(is_on, |button| {
        button.icon(IconName::Check).bg(tint(accent)).border_color(accent).text_color(accent)
    })
}

pub fn level_name(level: Level) -> &'static str {
    match level {
        Level::Trace => "Trace",
        Level::Debug => "Debug",
        Level::Info => "Info",
        Level::Warn => "Warnings",
        Level::Error => "Errors",
        Level::Fatal => "Fatal",
    }
}
