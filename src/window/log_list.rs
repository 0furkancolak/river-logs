//! The log lines. Only the visible rows are built, however many lines there are.

use std::ops::Range;

use gpui::prelude::*;
use gpui::{AnyElement, App, Context, KeyBinding, MouseButton, MouseDownEvent, MouseMoveEvent};
use gpui::{ScrollStrategy, Window, actions, div, uniform_list};
use gpui_component::ActiveTheme;
use gpui_component::scroll::Scrollbar;

use super::TogglePause;
use super::log_row::ROW_HEIGHT;
use super::main_view::MainView;
use super::state::{Direction, Select};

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
            .min_w_0()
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
            .when(self.state.store.shown_len() == 0, |area| area.child(self.render_empty_log(cx)))
    }

    fn render_rows(&mut self, rows: Range<usize>, _: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        rows.filter_map(|index| {
            let sequence = self.state.store.shown_sequence(index)?;
            let entry = self.state.store.get(sequence)?;
            Some(Self::add_mouse(self.render_row(index, sequence, entry, cx), index, cx))
        })
        .collect()
    }

    fn add_mouse(row: gpui::Stateful<gpui::Div>, index: usize, cx: &Context<Self>) -> AnyElement {
        row.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                this.list_focus.focus(window, cx);
                this.state.select(index, Select::from_shift(event.modifiers.shift));
                this.state.shows_details = true;
                // The details can take room from the list and must not cover the line.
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
        .into_any_element()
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

    pub fn copy_selection(&mut self, cx: &mut Context<Self>) {
        let count = self.state.selected_count();
        if count > 0 {
            let text = self.state.selected_text();
            self.copy(text, format!("Copied lines: {count}"), cx);
        }
    }
}
