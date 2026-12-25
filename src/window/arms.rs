//! The arms of the river: one chip for each source, and the levels next to them.

use gpui::prelude::*;
use gpui::{Context, FontWeight, div, px};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::tooltip::Tooltip;
use gpui_component::{Icon, IconName, Selectable, Sizable};

use super::OpenFiles;
use super::main_view::{KEY_CONTEXT, MainView, WindowWidth};
use super::text;
use super::theme::{Palette, SMALL_SIZE, tint};
use crate::entry::{Level, SourceId};
use crate::sources::SourceState;

const NAME_MAX_WIDTH: f32 = 160.0;
/// The levels worth a button. The command line can choose the others too.
const COMMON_LEVELS: [Level; 4] = [Level::Error, Level::Warn, Level::Info, Level::Debug];

impl MainView {
    pub fn render_arms(&self, width: WindowWidth, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let mut arms = Vec::new();
        for source in 0..self.state.names.len() {
            arms.push(self.render_arm(source, cx).into_any_element());
        }
        let open = Button::new("open-files")
            .icon(IconName::Plus)
            .small()
            .ghost()
            .accessibility_label("Open files")
            .tooltip_with_action("Open files", &OpenFiles, Some(KEY_CONTEXT))
            .on_click(cx.listener(|this, _, window, cx| this.choose_files(window, cx)));
        arms.push(open.into_any_element());
        // Many sources scroll, so that the log keeps its room.
        let arms = div()
            .id("arms")
            .flex_1()
            .min_w(px(200.0))
            .overflow_x_scroll()
            .child(div().flex().items_center().gap_2().children(arms));
        div()
            .flex_none()
            .px_3()
            .py_2()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .bg(palette.surface)
            .child(arms)
            .child(self.render_levels(width, cx))
    }

    fn render_arm(&self, source: SourceId, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let is_shown = !self.state.wanted_filter.hidden_sources.contains(&source);
        let color = palette.source(source);
        let state = self.state.source_states[source];
        let (state_icon, state_name) = describe_state(state);
        let name = self.state.names[source].clone();
        // An open tooltip keeps its text after the click, so it names both directions.
        let tooltip = format!("{name}: {state_name}. Click to hide or show its lines");
        div()
            .id(("arm", source))
            .flex_none()
            .h(px(28.0))
            .pl_2()
            .pr_3()
            .flex()
            .items_center()
            .gap_2()
            .rounded_full()
            .border_1()
            .border_color(if is_shown { color.opacity(0.55) } else { palette.border })
            .when(is_shown, |arm| arm.bg(tint(color)))
            .when(!is_shown, |arm| arm.text_color(palette.muted).line_through())
            .cursor_pointer()
            .hover(|arm| arm.border_color(color))
            .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.change_filter(|state| state.toggle_source(source), cx);
            }))
            .child(Icon::new(state_icon).xsmall().text_color(palette.state(state)))
            .child(div().max_w(px(NAME_MAX_WIDTH)).truncate().font_weight(FontWeight::MEDIUM).child(name))
            .child(
                div()
                    .text_size(SMALL_SIZE)
                    .text_color(palette.muted)
                    .child(text::count(self.state.counts.of_source(source))),
            )
    }

    fn render_levels(&self, width: WindowWidth, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let chosen = self.state.wanted_filter.min_level;
        let uncommon = chosen.filter(|level| !COMMON_LEVELS.contains(level));
        let mut buttons = vec![self.render_level(None, width, cx)];
        for level in COMMON_LEVELS.into_iter().chain(uncommon) {
            buttons.push(self.render_level(Some(level), width, cx));
        }
        div().flex_none().flex().gap(px(2.0)).children(buttons)
    }

    fn render_level(&self, level: Option<Level>, width: WindowWidth, cx: &mut Context<Self>) -> Button {
        let palette = Palette::of(cx);
        let is_chosen = self.state.wanted_filter.min_level == level;
        let button = match level {
            None => Button::new("all-levels").label("All levels").tooltip("Show every level"),
            Some(level) => {
                let number = text::count(self.lines_of_level(level));
                Button::new(level.label())
                    .child(div().size(px(8.0)).rounded(px(2.0)).bg(palette.level(level)))
                    .child(level_name(level))
                    .when(width == WindowWidth::Wide, |button| {
                        button.child(div().text_size(SMALL_SIZE).text_color(palette.muted).child(number))
                    })
                    .tooltip(format!("Hide everything below {}", level_name(level).to_lowercase()))
            }
        };
        button.ghost().small().selected(is_chosen).aria_selected(is_chosen).on_click(cx.listener(
            move |this, _, _, cx| {
                this.change_filter(|state| state.wanted_filter.min_level = level, cx);
            },
        ))
    }

    /// Fatal lines have no button of their own and are the worst errors.
    fn lines_of_level(&self, level: Level) -> usize {
        let fatal = if level == Level::Error { self.state.counts.of_level(Level::Fatal) } else { 0 };
        self.state.counts.of_level(level) + fatal
    }
}

fn describe_state(state: SourceState) -> (IconName, &'static str) {
    match state {
        SourceState::Starting => (IconName::LoaderCircle, "starting"),
        SourceState::Running => (IconName::CircleCheck, "following"),
        SourceState::Interrupted => (IconName::TriangleAlert, "interrupted, it is tried again"),
        SourceState::Ended => (IconName::Minus, "ended"),
    }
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
