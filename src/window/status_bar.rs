//! The bottom row: what is shown, and the jumps between errors, matches and bookmarks.

use gpui::prelude::*;
use gpui::{Context, div, px};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::{Icon, IconName, Sizable};
use gpui_kit_assets::IconName as ExtraIcon;

use super::main_view::MainView;
use super::text;
use super::theme::{Palette, SMALL_SIZE};
use crate::store::{Direction, Target};

impl MainView {
    pub fn render_status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let (state_color, state) =
            if self.state.is_paused() { (palette.warning, "Paused") } else { (palette.success, "Live") };
        let selected = match self.state.selected_count() {
            0 | 1 => None,
            selected => Some(format!("{} selected", text::count(selected))),
        };
        div()
            .flex_none()
            .h(px(32.0))
            .px_3()
            .flex()
            .items_center()
            .gap_4()
            .overflow_hidden()
            .whitespace_nowrap()
            .bg(palette.surface)
            .border_t_1()
            .border_color(palette.border)
            .text_size(SMALL_SIZE)
            .text_color(palette.muted)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().size(px(8.0)).rounded_full().bg(state_color))
                    .child(state),
            )
            .child(div().flex_none().child(self.describe_size()))
            .children(selected)
            .child(
                div().flex_1().min_w_0().truncate().text_color(palette.text).children(self.feedback.clone()),
            )
            .child(jump_buttons(Target::Error, cx))
            .when(!self.state.wanted_filter.include.is_empty(), |bar| {
                bar.child(jump_buttons(Target::Match, cx))
            })
            .when(self.state.store.bookmark_count() > 0, |bar| bar.child(jump_buttons(Target::Bookmark, cx)))
    }

    fn describe_size(&self) -> String {
        let shown = text::count(self.state.store.shown_len());
        let kept = text::count(self.state.counts.total());
        let limit = if self.state.store.has_dropped_lines() { ", older ones dropped" } else { "" };
        format!("{shown} of {kept} lines{limit}")
    }
}

/// A pair of buttons for the previous and the next target.
fn jump_buttons(target: Target, cx: &mut Context<MainView>) -> impl IntoElement + use<> {
    let palette = Palette::of(cx);
    let (name, icon, previous_hint, next_hint) = match target {
        Target::Error => (
            "error",
            Icon::new(IconName::CircleAlert).text_color(palette.error),
            "Previous error (Shift-E)",
            "Next error (E)",
        ),
        Target::Match => (
            "match",
            Icon::new(IconName::Search).text_color(palette.warning),
            "Previous match (Shift-N)",
            "Next match (N)",
        ),
        Target::Bookmark => (
            "bookmark",
            Icon::new(ExtraIcon::Bookmark).text_color(palette.own),
            "Previous bookmark ([)",
            "Next bookmark (])",
        ),
    };
    let button = |direction, icon: IconName, hint: &'static str, cx: &mut Context<MainView>| {
        Button::new(format!("{name}-{direction:?}"))
            .icon(icon)
            .xsmall()
            .ghost()
            .accessibility_label(hint)
            .tooltip(hint)
            .on_click(cx.listener(move |this, _, _, cx| this.jump(target, direction, cx)))
    };
    let previous = button(Direction::Older, IconName::ChevronUp, previous_hint, cx);
    let next = button(Direction::Newer, IconName::ChevronDown, next_hint, cx);
    div().flex_none().flex().items_center().child(icon.xsmall()).child(previous).child(next)
}
