//! The log lines. Only the visible rows are built, however many records there are.

use std::ops::Range;

use gpui::prelude::*;
use gpui::{AnyElement, App, Context, KeyBinding, MouseButton, MouseDownEvent, MouseMoveEvent};
use gpui::{Window, actions, div, uniform_list};
use gpui_component::ActiveTheme;

use super::TogglePause;
use super::log_row::ROW_HEIGHT;
use super::main_view::{MainView, WindowWidth};
use super::state::{Row, Select};
use crate::store::{Direction, Target};

/// Kept free when the window is too low for everything.
const MIN_VISIBLE_ROWS: f32 = 3.0;
const SIDEWAYS_STEP: usize = 16;
/// The rows show no more of a line.
const MAX_SIDEWAYS: usize = 2000;
pub const KEY_CONTEXT: &str = "LogList";

actions!(
    log_list,
    [
        Up,
        Down,
        ExtendUp,
        ExtendDown,
        PageUp,
        PageDown,
        Oldest,
        Newest,
        SelectAll,
        Copy,
        ToggleDetails,
        ScrollLeft,
        ScrollRight,
        NextError,
        PreviousError,
        NextMatch,
        PreviousMatch,
        NextBookmark,
        PreviousBookmark,
        ToggleBookmark
    ]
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
        KeyBinding::new("left", ScrollLeft, list),
        KeyBinding::new("right", ScrollRight, list),
        KeyBinding::new("e", NextError, list),
        KeyBinding::new("shift-e", PreviousError, list),
        KeyBinding::new("n", NextMatch, list),
        KeyBinding::new("shift-n", PreviousMatch, list),
        KeyBinding::new("]", NextBookmark, list),
        KeyBinding::new("[", PreviousBookmark, list),
        KeyBinding::new("b", ToggleBookmark, list),
        KeyBinding::new(command_key!("a"), SelectAll, list),
        KeyBinding::new(command_key!("c"), Copy, list),
        KeyBinding::new("enter", ToggleDetails, list),
        KeyBinding::new("space", TogglePause, list),
    ]);
}

impl MainView {
    /// The heading, the lines and the map next to them.
    pub fn render_log(
        &self,
        width: WindowWidth,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let list = self.render_log_list(width, window, cx).into_any_element();
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .children(self.render_heading(width, window, cx))
            .child(div().flex_1().min_h_0().flex().child(list).child(self.render_map(cx)))
    }

    fn render_log_list(
        &self,
        width: WindowWidth,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let lanes = self.lanes(window);
        let build =
            cx.processor(move |this, rows, _: &mut Window, cx| this.render_rows(rows, width, &lanes, cx));
        let rows = uniform_list("log", self.state.row_count(), build).track_scroll(&self.scroll).size_full();
        let area = div()
            .id("log-area")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.list_focus)
            .relative()
            .flex_1()
            .min_w_0()
            .min_h(ROW_HEIGHT * MIN_VISIBLE_ROWS)
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(cx.theme().mono_font_size)
            .child(rows)
            .when(self.state.store.shown_len() == 0, |area| area.child(self.render_empty_log(cx)));
        add_jump_actions(add_move_actions(area, cx), cx)
    }

    fn render_rows(
        &mut self,
        rows: Range<usize>,
        width: WindowWidth,
        lanes: &[usize],
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut elements = Vec::new();
        for number in rows {
            elements.extend(match self.state.row(number) {
                Row::Entry(index) => self.render_entry(number, index, width, lanes, cx),
                Row::Detail(line) => self.render_detail(number, line, cx),
            });
        }
        elements
    }

    fn render_entry(
        &self,
        number: usize,
        index: usize,
        width: WindowWidth,
        lanes: &[usize],
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let position = self.state.store.shown_position(index)?;
        let entry = self.state.store.get(position.sequence)?;
        let row = self.render_row(number, position, entry, width, lanes, cx);
        let row = row
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.list_focus.focus(window, cx);
                    this.press_row(number, index, Select::from_shift(event.modifiers.shift), cx);
                }),
            )
            .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                if event.pressed_button == Some(MouseButton::Left) {
                    this.drag_over_row(number, index, cx);
                }
            }));
        Some(row.into_any_element())
    }

    /// Chooses a record and opens its details in place. Pressing it again closes them.
    fn press_row(&mut self, number: usize, index: usize, mode: Select, cx: &mut Context<Self>) {
        let is_open = self.state.is_open(index);
        self.keep_row_in_place(number, |this| {
            this.state.select(index, mode);
            this.state.shows_details = !is_open && mode == Select::Replace;
            this.arrange_details();
        });
        self.reveal(index);
        self.feedback = None;
        cx.notify();
    }

    /// Several records have no details, and rows that open would move away under the mouse.
    fn drag_over_row(&mut self, number: usize, index: usize, cx: &mut Context<Self>) {
        if self.state.is_head(index) {
            return;
        }
        self.keep_row_in_place(number, |this| {
            this.state.shows_details = false;
            this.state.select(index, Select::Extend);
            this.arrange_details();
        });
        cx.notify();
    }

    fn move_by(&mut self, direction: Direction, count: usize, mode: Select, cx: &mut Context<Self>) {
        if let Some(index) = self.state.move_selection(direction, count, mode) {
            self.arrange_details();
            self.reveal(index);
            self.feedback = None;
            cx.notify();
        }
    }

    pub fn jump(&mut self, target: Target, direction: Direction, cx: &mut Context<Self>) {
        self.groups = None;
        self.feedback = None;
        match self.state.jump(target, direction) {
            Some(index) => {
                self.arrange_details();
                self.reveal(index);
            }
            None => self.feedback = Some("Nothing further in this direction".into()),
        }
        cx.notify();
    }

    fn scroll_sideways(&mut self, direction: Direction, cx: &mut Context<Self>) {
        self.sideways = match direction {
            Direction::Older => self.sideways.saturating_sub(SIDEWAYS_STEP),
            Direction::Newer => (self.sideways + SIDEWAYS_STEP).min(MAX_SIDEWAYS),
        };
        cx.notify();
    }

    pub fn toggle_bookmark(&mut self, cx: &mut Context<Self>) {
        self.state.toggle_bookmark();
        self.outdate_overview(cx);
    }

    pub fn copy_selection(&mut self, cx: &mut Context<Self>) {
        let count = self.state.selected_count();
        if count > 0 {
            let text = self.state.selected_text();
            self.copy(text, format!("Copied records: {count}"), cx);
        }
    }

    fn toggle_details(&mut self, cx: &mut Context<Self>) {
        self.state.shows_details = !self.state.shows_details;
        self.move_by(Direction::Newer, 0, Select::Replace, cx);
    }
}

type Area = gpui::Stateful<gpui::Div>;

fn add_move_actions(area: Area, cx: &mut Context<MainView>) -> Area {
    area.on_action(cx.listener(|this, _: &Up, _, cx| this.move_by(Direction::Older, 1, Select::Replace, cx)))
        .on_action(
            cx.listener(|this, _: &Down, _, cx| this.move_by(Direction::Newer, 1, Select::Replace, cx)),
        )
        .on_action(
            cx.listener(|this, _: &ExtendUp, _, cx| this.move_by(Direction::Older, 1, Select::Extend, cx)),
        )
        .on_action(
            cx.listener(|this, _: &ExtendDown, _, cx| this.move_by(Direction::Newer, 1, Select::Extend, cx)),
        )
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
            this.state.shows_details = false;
            this.state.select_all();
            cx.notify();
        }))
        .on_action(cx.listener(|this, _: &Copy, _, cx| this.copy_selection(cx)))
        .on_action(cx.listener(|this, _: &ToggleDetails, _, cx| this.toggle_details(cx)))
}

fn add_jump_actions(area: Area, cx: &mut Context<MainView>) -> Area {
    area.on_action(cx.listener(|this, _: &ScrollLeft, _, cx| this.scroll_sideways(Direction::Older, cx)))
        .on_action(cx.listener(|this, _: &ScrollRight, _, cx| this.scroll_sideways(Direction::Newer, cx)))
        .on_action(cx.listener(|this, _: &NextError, _, cx| this.jump(Target::Error, Direction::Newer, cx)))
        .on_action(
            cx.listener(|this, _: &PreviousError, _, cx| this.jump(Target::Error, Direction::Older, cx)),
        )
        .on_action(cx.listener(|this, _: &NextMatch, _, cx| this.jump(Target::Match, Direction::Newer, cx)))
        .on_action(
            cx.listener(|this, _: &PreviousMatch, _, cx| this.jump(Target::Match, Direction::Older, cx)),
        )
        .on_action(
            cx.listener(|this, _: &NextBookmark, _, cx| this.jump(Target::Bookmark, Direction::Newer, cx)),
        )
        .on_action(cx.listener(|this, _: &PreviousBookmark, _, cx| {
            this.jump(Target::Bookmark, Direction::Older, cx);
        }))
        .on_action(cx.listener(|this, _: &ToggleBookmark, _, cx| this.toggle_bookmark(cx)))
}
