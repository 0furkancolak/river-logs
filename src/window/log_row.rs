//! One line of the log: time, level, source and message.

use gpui::prelude::*;
use gpui::{Context, FontWeight, HighlightStyle, Hsla, Pixels, StyledText, div, px};

use super::main_view::MainView;
use super::text::{clock, shorten};
use super::theme::{Palette, tint};
use crate::entry::{Body, Level, LogEntry};
use crate::store::Sequence;

pub const ROW_HEIGHT: Pixels = px(26.0);
/// More does not fit on a screen. The details show the whole line.
const MAX_ROW_CHARS: usize = 600;
const TIME_WIDTH: f32 = 92.0;
const LEVEL_WIDTH: f32 = 48.0;
const SOURCE_WIDTH: f32 = 96.0;
const SELECTION_BAR_WIDTH: f32 = 3.0;

impl MainView {
    /// The look of a row. The list adds what happens on a click.
    pub fn render_row(
        &self,
        index: usize,
        sequence: Sequence,
        entry: &LogEntry,
        cx: &Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let palette = Palette::of(cx);
        let is_selected = self.state.is_selected(sequence);
        let bar_color = if is_selected { palette.accent } else { gpui::transparent_black() };
        div()
            .id(index)
            .h(ROW_HEIGHT)
            .w_full()
            .pr_4()
            .flex()
            .items_center()
            .gap_3()
            .whitespace_nowrap()
            .when(is_selected, |row| row.bg(tint(palette.accent)))
            .when(!is_selected, |row| row.hover(|row| row.bg(palette.muted.opacity(0.08))))
            .child(div().flex_none().w(px(SELECTION_BAR_WIDTH)).h_full().bg(bar_color))
            .child(
                div()
                    .flex_none()
                    .w(px(TIME_WIDTH))
                    .text_color(palette.muted)
                    .children(time_of(entry).map(|time| clock(time).to_string())),
            )
            .child(render_badge(entry, &palette))
            .child(self.render_source_label(entry, &palette))
            .child(self.render_message(entry, &palette))
    }

    fn render_source_label(&self, entry: &LogEntry, palette: &Palette) -> impl IntoElement + use<> {
        div()
            .flex_none()
            .w(px(SOURCE_WIDTH))
            .truncate()
            .text_color(palette.source(entry.source))
            .child(self.state.names[entry.source].clone())
    }

    fn render_message(&self, entry: &LogEntry, palette: &Palette) -> impl IntoElement + use<> {
        let message = match &entry.body {
            Body::Json { message, .. } => message,
            Body::Text(text) | Body::Notice(text) => text,
        };
        let message = shorten(message, MAX_ROW_CHARS).to_string();
        let mark = HighlightStyle {
            background_color: Some(palette.warning.opacity(0.3)),
            font_weight: Some(FontWeight::BOLD),
            ..HighlightStyle::default()
        };
        let is_notice = entry.is_notice();
        let matches = if is_notice { Vec::new() } else { self.state.store.filter().matches_in(&message) };
        let marks = matches.into_iter().map(|range| (range, mark));
        let text = StyledText::new(message).with_highlights(marks.collect::<Vec<_>>());
        div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .text_ellipsis()
            .when(is_notice, |line| line.italic().text_color(palette.muted))
            .child(text)
    }
}

pub fn time_of(entry: &LogEntry) -> Option<&str> {
    match &entry.body {
        Body::Json { time, .. } => time.as_deref(),
        Body::Text(_) | Body::Notice(_) => None,
    }
}

/// The level in a fixed column. River-logs marks its own messages there.
pub fn render_badge(entry: &LogEntry, palette: &Palette) -> impl IntoElement + use<> {
    let unknown_level = match &entry.body {
        Body::Json { unknown_level, .. } => unknown_level.as_deref(),
        Body::Text(_) | Body::Notice(_) => None,
    };
    let (label, color): (Option<&str>, Hsla) = match entry.level {
        Some(level) => (Some(level.label()), palette.level(level)),
        None if entry.is_notice() => (Some("NOTE"), palette.muted),
        None => (unknown_level, palette.muted),
    };
    let is_strong = entry.level.is_some_and(|level| level >= Level::Info);
    div().flex_none().w(px(LEVEL_WIDTH)).children(label.map(|label| {
        div()
            .w_full()
            .overflow_hidden()
            .rounded(px(4.0))
            .bg(tint(color))
            .text_color(color)
            .text_size(px(11.0))
            .line_height(px(18.0))
            .text_center()
            .when(is_strong, |badge| badge.font_weight(FontWeight::SEMIBOLD))
            .child(label.to_string())
    }))
}
