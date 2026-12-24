//! The log lines. Only the visible rows are built, however many lines there are.

use std::ops::Range;

use gpui::prelude::*;
use gpui::{AnyElement, App, Context, FontWeight, KeyBinding, MouseButton, MouseDownEvent, MouseMoveEvent};
use gpui::{Pixels, ScrollStrategy, Window, actions, div, px, uniform_list};
use gpui_component::ActiveTheme;
use gpui_component::scroll::Scrollbar;

use super::TogglePause;
use super::colors::{level_color, source_color};
use super::main_view::MainView;
use super::state::{Direction, Select};
use crate::entry::{Body, LogEntry};
use crate::store::Sequence;

pub const ROW_HEIGHT: Pixels = px(20.0);
/// More does not fit on a screen. The details show the whole line.
const MAX_ROW_CHARS: usize = 600;
/// Kept free when the window is too low for everything.
const MIN_VISIBLE_ROWS: f32 = 3.0;
const KEY_CONTEXT: &str = "LogList";

actions!(
    log_list,
    [Up, Down, ExtendUp, ExtendDown, PageUp, PageDown, Oldest, Newest, SelectAll, Copy, ToggleDetails]
);

pub fn bind_keys(cx: &mut App) {
    let list = Some(KEY_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("up", Up, list),
        KeyBinding::new("down", Down, list),
        KeyBinding::new("shift-up", ExtendUp, list),
        KeyBinding::new("shift-down", ExtendDown, list),
        KeyBinding::new("pageup", PageUp, list),
        KeyBinding::new("pagedown", PageDown, list),
        KeyBinding::new("home", Oldest, list),
        KeyBinding::new("end", Newest, list),
        KeyBinding::new(command_key!("a"), SelectAll, list),
        KeyBinding::new(command_key!("c"), Copy, list),
        KeyBinding::new("enter", ToggleDetails, list),
        KeyBinding::new("space", TogglePause, list),
    ]);
}

impl MainView {
    pub fn render_log_list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = uniform_list("log", self.state.store.shown_len(), cx.processor(Self::render_rows))
            .track_scroll(&self.scroll)
            .size_full();
        div()
            .id("log-area")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.list_focus)
            .relative()
            .flex_1()
            .min_h(ROW_HEIGHT * MIN_VISIBLE_ROWS)
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(cx.theme().mono_font_size)
            .on_action(
                cx.listener(|this, _: &Up, _, cx| this.move_by(Direction::Older, 1, Select::Replace, cx)),
            )
            .on_action(
                cx.listener(|this, _: &Down, _, cx| this.move_by(Direction::Newer, 1, Select::Replace, cx)),
            )
            .on_action(
                cx.listener(|this, _: &ExtendUp, _, cx| {
                    this.move_by(Direction::Older, 1, Select::Extend, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &ExtendDown, _, cx| {
                this.move_by(Direction::Newer, 1, Select::Extend, cx)
            }))
            .on_action(cx.listener(|this, _: &PageUp, _, cx| {
                this.move_by(Direction::Older, this.visible_rows(), Select::Replace, cx);
            }))
            .on_action(cx.listener(|this, _: &PageDown, _, cx| {
                this.move_by(Direction::Newer, this.visible_rows(), Select::Replace, cx);
            }))
            .on_action(cx.listener(|this, _: &Oldest, _, cx| {
                this.move_by(Direction::Older, usize::MAX, Select::Replace, cx);
                // Without a selection the first step only reaches the newest line.
                this.move_by(Direction::Older, usize::MAX, Select::Replace, cx);
            }))
            .on_action(cx.listener(|this, _: &Newest, _, cx| {
                this.state.clear_selection();
                this.resume(cx);
            }))
            .on_action(cx.listener(|this, _: &SelectAll, _, cx| {
                this.state.select_all();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &Copy, _, cx| this.copy_selection(cx)))
            .on_action(cx.listener(|this, _: &ToggleDetails, _, cx| {
                this.state.shows_details = !this.state.shows_details;
                cx.notify();
            }))
            .child(rows)
            .child(Scrollbar::vertical(&self.scroll))
            .when(self.state.store.shown_len() == 0, |area| area.child(self.render_empty_hint(cx)))
    }

    fn render_empty_hint(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let is_empty = self.state.store.end_sequence() == 0;
        let hint = if is_empty { "Waiting for lines" } else { "No line passes the filter" };
        div().absolute().top_4().left_4().text_color(cx.theme().muted_foreground).child(hint)
    }

    fn render_rows(&mut self, rows: Range<usize>, _: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        rows.filter_map(|index| {
            let sequence = self.state.store.shown_sequence(index)?;
            let entry = self.state.store.get(sequence)?;
            Some(self.render_row(index, sequence, entry, cx).into_any_element())
        })
        .collect()
    }

    fn render_row(
        &self,
        index: usize,
        sequence: Sequence,
        entry: &LogEntry,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let is_selected = self.state.is_selected(sequence);
        let hover_color = theme.list_hover;
        div()
            .id(index)
            .h(ROW_HEIGHT)
            .w_full()
            .px_2()
            .flex()
            .items_center()
            .gap_2()
            .whitespace_nowrap()
            .when(is_selected, |row| row.bg(theme.selection))
            .when(!is_selected, |row| row.hover(|row| row.bg(hover_color)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.list_focus.focus(window, cx);
                    this.state.select(index, Select::from_shift(event.modifiers.shift));
                    this.state.shows_details = true;
                    // The details take room from the list and must not cover the line.
                    this.scroll.scroll_to_item(index, ScrollStrategy::Nearest);
                    this.feedback = None;
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                if event.pressed_button == Some(MouseButton::Left) {
                    this.state.select(index, Select::Extend);
                    cx.notify();
                }
            }))
            .child(
                div()
                    .flex_none()
                    .text_color(source_color(theme, entry.source))
                    .child(self.state.label(entry.source).to_string()),
            )
            .children(render_line(entry, cx))
    }

    fn move_by(&mut self, direction: Direction, rows: usize, mode: Select, cx: &mut Context<Self>) {
        if let Some(row) = self.state.move_selection(direction, rows, mode) {
            self.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
            self.feedback = None;
            cx.notify();
        }
    }

    fn visible_rows(&self) -> usize {
        let height = self.scroll.0.borrow().base_handle.bounds().size.height;
        ((height / ROW_HEIGHT) as usize).max(1)
    }

    fn copy_selection(&mut self, cx: &mut Context<Self>) {
        let count = self.state.selected_count();
        if count > 0 {
            let text = self.state.selected_text();
            self.copy(text, format!("Copied lines: {count}"), cx);
        }
    }
}

/// The parts of a line after the source name.
fn render_line(entry: &LogEntry, cx: &App) -> Vec<AnyElement> {
    let theme = cx.theme();
    let message = |text: &str| div().min_w_0().overflow_hidden().text_ellipsis().child(shorten(text));
    match &entry.body {
        Body::Json { time, unknown_level, message: text } => {
            let time = time.as_ref().map(|time| dim(time, cx));
            let level = entry.level.map(|level| {
                div()
                    .flex_none()
                    .text_color(level_color(theme, level))
                    .font_weight(FontWeight::BOLD)
                    .child(format!("{:<5}", level.label()))
                    .into_any_element()
            });
            let unknown_level = unknown_level.as_ref().map(|name| dim(name, cx));
            let message = message(text).into_any_element();
            time.into_iter().chain(level).chain(unknown_level).chain([message]).collect()
        }
        Body::Text(text) => {
            let color = entry.level.filter(|level| *level >= crate::entry::Level::Warn);
            let color = color.map_or(theme.foreground, |level| level_color(theme, level));
            vec![message(text).text_color(color).into_any_element()]
        }
        Body::Notice(_) => {
            vec![message(&entry.to_string()).italic().text_color(theme.muted_foreground).into_any_element()]
        }
    }
}

fn dim(text: &str, cx: &App) -> AnyElement {
    div().flex_none().text_color(cx.theme().muted_foreground).child(shorten(text)).into_any_element()
}

fn shorten(text: &str) -> String {
    text.chars().take(MAX_ROW_CHARS).collect()
}
