//! The panel beside the log: which sources and levels are shown, how is searched, and the filters
//! that were saved.

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, Pixels, Role, Stateful, div, px, relative};
use gpui_component::button::Button;
use gpui_component::checkbox::Checkbox;
use gpui_component::input::Input;
use gpui_component::{IconName, Sizable};

use super::main_view::MainView;
use super::text;
use super::theme::{BODY_SIZE, CONTROL_HEIGHT, Palette, SMALL_SIZE};
use super::widgets::{section_heading, small_icon_button, swatch, text_button};
use crate::entry::{Level, SourceId};
use crate::filter::{Others, Scope, Syntax};
use crate::sources::SourceState;

pub const WIDTH: Pixels = px(256.0);
const SHARE_WIDTH: Pixels = px(56.0);
const COUNT_WIDTH: Pixels = px(56.0);
/// The levels worth a row. The command line can choose the others too.
const COMMON_LEVELS: [Level; 4] = [Level::Error, Level::Warn, Level::Info, Level::Debug];

impl MainView {
    pub fn render_side_panel(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        div()
            .id("side-panel-content")
            .flex_none()
            .w(WIDTH)
            .h_full()
            .pb(px(12.0))
            .overflow_y_scroll()
            .bg(palette.panel)
            .border_r_1()
            .border_color(palette.border)
            .child(section_heading("Sources", "Lines in memory of each source", &palette))
            .children(self.render_sources(cx))
            .child(section_heading("Level", "Shows a level and what is worse", &palette))
            .children(self.render_levels(cx))
            .child(section_heading("Search", "What is searched and how", &palette))
            .children(self.render_search_options(cx))
            .child(section_heading("Saved filters", "Search, level and sources by name", &palette))
            .children(self.render_saved_filters(cx))
    }

    fn render_sources(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let sources = 0..self.state.names.len();
        sources.map(|source| self.render_source_row(source, cx).into_any_element()).collect()
    }

    fn render_source_row(&self, source: SourceId, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let is_shown = !self.state.wanted_filter.hidden_sources.contains(&source);
        let state = self.state.source_states[source];
        let name = self.state.names[source].clone();
        let content = div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(swatch(palette.source(source)))
            .child(div().flex_1().min_w_0().truncate().child(name.clone()))
            .children(unusual_state(state).map(|word| {
                div().flex_none().text_size(SMALL_SIZE).text_color(palette.state(state)).child(word)
            }))
            .child(count_label(self.state.counts.of_source(source), &palette));
        // An open tooltip keeps its text after the click, so it names both directions.
        let hint = format!("{name}: {}. Click to hide or show its lines", describe_state(state));
        checkbox_row(Checkbox::new(("source", source)))
            .accessibility_label(name)
            .checked(is_shown)
            .tooltip(hint)
            .child(content)
            .on_change(cx.listener(move |this, _, _, cx| {
                this.change_filter(|state| state.toggle_source(source), cx);
            }))
    }

    fn render_levels(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let chosen = self.state.wanted_filter.min_level;
        let uncommon = chosen.filter(|level| !COMMON_LEVELS.contains(level));
        let mut rows = vec![self.render_level(None, cx).into_any_element()];
        for level in COMMON_LEVELS.into_iter().chain(uncommon) {
            rows.push(self.render_level(Some(level), cx).into_any_element());
        }
        rows
    }

    fn render_level(&self, level: Option<Level>, cx: &mut Context<Self>) -> Stateful<Div> {
        let palette = Palette::of(cx);
        let is_chosen = self.state.wanted_filter.min_level == level;
        let total = self.state.counts.total();
        let (name, count) = match level {
            None => ("All levels", total),
            Some(level) => (level_name(level), self.lines_of_level(level)),
        };
        let bar = level.map(|level| {
            let color = if level >= Level::Warn { palette.level(level) } else { palette.bar };
            share_bar(count, total, color, &palette)
        });
        div()
            .id(name)
            .role(Role::RadioButton)
            .aria_label(name)
            .aria_selected(is_chosen)
            .tab_index(0)
            .h(CONTROL_HEIGHT)
            .px(px(12.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .border_1()
            .border_color(gpui::transparent_black())
            .focus_visible(move |row| row.border_color(palette.accent))
            .cursor_pointer()
            .when(is_chosen, |row| row.bg(palette.hover).font_weight(FontWeight::SEMIBOLD))
            .when(!is_chosen, |row| row.hover(move |row| row.bg(palette.hover)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.change_filter(|state| state.wanted_filter.min_level = level, cx);
            }))
            .child(div().flex_1().min_w_0().child(name))
            .children(bar)
            .child(count_label(count, &palette))
    }

    /// Fatal lines have no row of their own and are the worst errors.
    fn lines_of_level(&self, level: Level) -> usize {
        let fatal = if level == Level::Error { self.state.counts.of_level(Level::Fatal) } else { 0 };
        self.state.counts.of_level(level) + fatal
    }

    fn render_search_options(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let spec = &self.state.wanted_filter;
        let exclusion = div()
            .px(px(12.0))
            .py(px(4.0))
            .child(Input::new(&self.exclude_input).h(CONTROL_HEIGHT).cleanable(true));
        let regex = checkbox_row(Checkbox::new("regex"))
            .label("Regular expressions")
            .checked(spec.syntax == Syntax::Regex)
            .tooltip("Read both texts as regular expressions")
            .on_change(cx.listener(|this, _, _, cx| {
                this.change_filter(
                    |state| state.wanted_filter.syntax = state.wanted_filter.syntax.toggled(),
                    cx,
                );
            }));
        let fields = checkbox_row(Checkbox::new("fields"))
            .label("Search every field")
            .checked(spec.scope == Scope::AllFields)
            .tooltip("Search the fields too, as in status=500")
            .on_change(cx.listener(|this, _, _, cx| {
                this.change_filter(
                    |state| state.wanted_filter.scope = state.wanted_filter.scope.toggled(),
                    cx,
                );
            }));
        let mark_only = checkbox_row(Checkbox::new("mark-only"))
            .label("Only mark matches")
            .checked(spec.others == Others::Keep)
            .tooltip("Keep the other lines too (N: next match, Shift-N: previous)")
            .on_change(cx.listener(|this, _, _, cx| {
                this.change_filter(
                    |state| state.wanted_filter.others = state.wanted_filter.others.toggled(),
                    cx,
                );
            }));
        vec![
            exclusion.into_any_element(),
            regex.into_any_element(),
            fields.into_any_element(),
            mark_only.into_any_element(),
        ]
    }

    /// The saved filters and a place to save the current one.
    fn render_saved_filters(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut rows = Vec::new();
        for (index, (name, filter)) in self.saved_filters.iter().enumerate() {
            let (filter, forgotten) = (filter.clone(), name.clone());
            let label = div().w_full().text_left().truncate().child(name.clone());
            let apply = text_button(("saved-filter", index), "")
                .child(label)
                .accessibility_label(name.clone())
                .flex_1()
                .min_w_0()
                .on_click(cx.listener(move |this, _, window, cx| {
                    let spec = filter.to_spec(&this.state.names);
                    this.use_filter(|state| state.wanted_filter = spec, window, cx);
                }));
            let forget =
                small_icon_button(("forget-filter", index), IconName::Close, "Delete this saved filter")
                    .on_click(cx.listener(move |this, _, _, cx| this.forget_filter(&forgotten, cx)));
            let row = div().pl(px(4.0)).pr(px(12.0)).flex().items_center().child(apply).child(forget);
            rows.push(row.into_any_element());
        }
        let save: Button = text_button("save-filter", "Save")
            .on_click(cx.listener(|this, _, window, cx| this.save_filter(window, cx)));
        let new_filter = div()
            .px(px(12.0))
            .py(px(4.0))
            .flex()
            .items_center()
            .gap(px(4.0))
            .child(div().flex_1().min_w_0().child(Input::new(&self.name_input).h(CONTROL_HEIGHT)))
            .child(save);
        rows.push(new_filter.into_any_element());
        rows
    }
}

fn checkbox_row(checkbox: Checkbox) -> Checkbox {
    checkbox.small().w_full().h(CONTROL_HEIGHT).px(px(12.0)).items_center().text_size(BODY_SIZE)
}

fn count_label(count: usize, palette: &Palette) -> Div {
    div().flex_none().w(COUNT_WIDTH).text_right().text_color(palette.muted).child(text::count(count))
}

/// How much of all lines this is.
fn share_bar(count: usize, total: usize, color: gpui::Hsla, palette: &Palette) -> Div {
    let share = count as f32 / total.max(1) as f32;
    let filled = div().h_full().w(relative(share)).bg(color).when(count > 0, |bar| bar.min_w(px(1.0)));
    div().flex_none().w(SHARE_WIDTH).h(px(4.0)).bg(palette.border).child(filled)
}

/// Following is what is expected, so only the other states need a word.
fn unusual_state(state: SourceState) -> Option<&'static str> {
    match state {
        SourceState::Running => None,
        SourceState::Starting => Some("starting"),
        SourceState::Interrupted => Some("interrupted"),
        SourceState::Ended => Some("ended"),
    }
}

fn describe_state(state: SourceState) -> &'static str {
    match state {
        SourceState::Starting => "starting",
        SourceState::Running => "following",
        SourceState::Interrupted => "interrupted, it is tried again",
        SourceState::Ended => "ended",
    }
}

fn level_name(level: Level) -> &'static str {
    match level {
        Level::Trace => "Trace",
        Level::Debug => "Debug",
        Level::Info => "Info",
        Level::Warn => "Warnings",
        Level::Error => "Errors",
        Level::Fatal => "Fatal",
    }
}
