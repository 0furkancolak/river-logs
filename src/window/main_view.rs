//! Connects the state, the arriving lines and the parts of the window.

use std::sync::atomic::Ordering;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{
    ClipboardItem, Context, Entity, FocusHandle, SharedString, Task, UniformListScrollHandle, Window,
};
use gpui::{div, px};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::{ActiveTheme, Theme};

use super::state::WindowState;
use super::{Dismiss, FocusExclusion, FocusFilter, TogglePause};
use crate::entry::LogEntry;
use crate::filter::{Filter, FilterSpec};
use crate::sources::StopFlag;

pub const KEY_CONTEXT: &str = "RiverLogs";

/// Time per round for taking lines, short enough to keep the window at 60 frames per second.
const COLLECT_TIME: Duration = Duration::from_millis(8);
const BUSY_INTERVAL: Duration = Duration::from_millis(8);
const IDLE_INTERVAL: Duration = Duration::from_millis(40);
/// Rounding can leave the list slightly before its end.
const END_TOLERANCE: f32 = 1.0;

pub struct MainView {
    pub state: WindowState,
    entries: Receiver<LogEntry>,
    stop: StopFlag,
    pub include_input: Entity<InputState>,
    pub exclude_input: Entity<InputState>,
    pub list_focus: FocusHandle,
    pub scroll: UniformListScrollHandle,
    was_at_end: bool,
    /// Why the wanted filter is not in use.
    pub filter_error: Option<SharedString>,
    /// The result of the last command, such as copying.
    pub feedback: Option<SharedString>,
    /// Replacing the task cancels a filter that is out of date.
    filter_task: Option<Task<()>>,
}

impl MainView {
    pub fn new(
        state: WindowState,
        entries: Receiver<LogEntry>,
        stop: StopFlag,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Theme::sync_system_appearance(Some(window), cx);
        cx.observe_window_appearance(window, |_, window, cx| {
            Theme::sync_system_appearance(Some(window), cx);
        })
        .detach();

        let spec = &state.wanted_filter;
        let include_input = pattern_input("Filter", &spec.include, window, cx);
        let exclude_input = pattern_input("Exclude", &spec.exclude, window, cx);
        follow_input(&include_input, |spec| &mut spec.include, cx);
        follow_input(&exclude_input, |spec| &mut spec.exclude, cx);
        let list_focus = cx.focus_handle();
        list_focus.focus(window, cx);
        cx.spawn(async move |this, cx| {
            while let Ok(pause) = this.update(cx, Self::collect_lines) {
                cx.background_executor().timer(pause).await;
            }
        })
        .detach();

        Self {
            state,
            entries,
            stop,
            include_input,
            exclude_input,
            list_focus,
            scroll: UniformListScrollHandle::new(),
            was_at_end: true,
            filter_error: None,
            feedback: None,
            filter_task: None,
        }
    }

    /// Takes over arrived lines and returns the time until the next round.
    fn collect_lines(&mut self, cx: &mut Context<Self>) -> Duration {
        if self.stop.load(Ordering::Relaxed) {
            cx.quit();
            return IDLE_INTERVAL;
        }
        if self.state.is_paused() && self.scroll.0.borrow().deferred_scroll_to_item.is_some() {
            // The list still has to move to a row, whose number must not change until then.
            return BUSY_INTERVAL;
        }
        self.follow_scrolling(cx);
        let Ok(first) = self.entries.try_recv() else {
            return IDLE_INTERVAL;
        };
        self.keep_lines_in_place(|this| {
            this.state.store.push(first);
            let deadline = Instant::now() + COLLECT_TIME;
            while Instant::now() < deadline
                && let Ok(entry) = this.entries.try_recv()
            {
                this.state.store.push(entry);
            }
        });
        cx.notify();
        BUSY_INTERVAL
    }

    /// Changes the shown lines without moving those on the screen: rows that disappear above the
    /// first visible one would otherwise shift all others.
    fn keep_lines_in_place(&mut self, change: impl FnOnce(&mut Self)) {
        let handle = self.scroll.0.borrow().base_handle.clone();
        let top_row = (-handle.offset().y / super::log_list::ROW_HEIGHT).max(0.0) as usize;
        let top_sequence = self.state.store.shown_sequence(top_row);
        change(self);
        if !self.state.is_paused() {
            self.scroll.scroll_to_bottom();
        } else if let Some(sequence) = top_sequence {
            let new_top_row = self.state.store.shown_before(sequence);
            let moved_rows = top_row as f32 - new_top_row as f32;
            let mut offset = handle.offset();
            offset.y = (offset.y + super::log_list::ROW_HEIGHT * moved_rows).min(px(0.0));
            handle.set_offset(offset);
        }
    }

    /// Leaving the end of the list, by wheel or scroll bar, pauses. Coming back resumes.
    fn follow_scrolling(&mut self, cx: &mut Context<Self>) {
        let is_at_end = {
            let scroll = self.scroll.0.borrow();
            if scroll.deferred_scroll_to_item.is_some() {
                return;
            }
            let handle = &scroll.base_handle;
            -handle.offset().y >= handle.max_offset().y - px(END_TOLERANCE)
        };
        if is_at_end != self.was_at_end {
            self.was_at_end = is_at_end;
            match (is_at_end, self.state.is_paused()) {
                (false, false) => self.state.pause(),
                (true, true) => self.state.resume(),
                _ => return,
            }
            cx.notify();
        }
    }

    pub fn resume(&mut self, cx: &mut Context<Self>) {
        self.state.resume();
        self.feedback = None;
        self.scroll.scroll_to_bottom();
        cx.notify();
    }

    pub fn toggle_pause(&mut self, cx: &mut Context<Self>) {
        if self.state.is_paused() {
            self.resume(cx);
        } else {
            self.state.pause();
            cx.notify();
        }
    }

    /// Applies a change of the filter. Checking many lines takes time, so it happens in the
    /// background while the window still shows the old result.
    pub fn change_filter(&mut self, change: impl FnOnce(&mut WindowState), cx: &mut Context<Self>) {
        change(&mut self.state);
        self.feedback = None;
        cx.notify();
        let filter = match Filter::compile(self.state.wanted_filter.clone()) {
            Ok(filter) => filter,
            Err(reason) => {
                self.filter_error = Some(reason.into());
                self.filter_task = None;
                return;
            }
        };
        self.filter_error = None;
        let refilter = self.state.store.prepare(filter);
        let work = cx.background_spawn(async move { refilter.run() });
        self.filter_task = Some(cx.spawn(async move |this, cx| {
            let result = work.await;
            // The window can be closed by now, then there is nothing left to update.
            let _ = this.update(cx, |this, cx| {
                this.keep_lines_in_place(|this| this.state.store.apply(result));
                cx.notify();
            });
        }));
    }

    pub fn copy(&mut self, text: String, what: impl Into<SharedString>, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.feedback = Some(what.into());
        cx.notify();
    }

    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.list_focus.is_focused(window) {
            self.list_focus.focus(window, cx);
        } else if self.state.shows_details {
            self.state.shows_details = false;
        } else {
            self.state.clear_selection();
        }
        cx.notify();
    }
}

fn pattern_input(
    name: &'static str,
    value: &str,
    window: &mut Window,
    cx: &mut Context<MainView>,
) -> Entity<InputState> {
    let value = value.to_string();
    cx.new(|cx| InputState::new(window, cx).placeholder(name).default_value(value))
}

/// Applies the text of an input to its part of the filter while it is typed.
fn follow_input(
    input: &Entity<InputState>,
    pattern: fn(&mut FilterSpec) -> &mut String,
    cx: &mut Context<MainView>,
) {
    cx.subscribe(input, move |this, input, event: &InputEvent, cx| {
        if let InputEvent::Change = event {
            let text = input.read(cx).value().to_string();
            this.change_filter(|state| *pattern(&mut state.wanted_filter) = text, cx);
        }
    })
    .detach();
}

impl Render for MainView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .key_context(KEY_CONTEXT)
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.background)
            .text_color(theme.foreground)
            .text_sm()
            .on_action(cx.listener(|this, _: &FocusFilter, window, cx| {
                this.include_input.update(cx, |input, cx| input.focus(window, cx));
            }))
            .on_action(cx.listener(|this, _: &FocusExclusion, window, cx| {
                this.exclude_input.update(cx, |input, cx| input.focus(window, cx));
            }))
            .on_action(cx.listener(|this, _: &TogglePause, _, cx| this.toggle_pause(cx)))
            .on_action(cx.listener(|this, _: &Dismiss, window, cx| this.dismiss(window, cx)))
            .child(self.render_toolbar(cx))
            .child(self.render_log_list(cx))
            .children(self.render_details(cx))
            .child(self.render_status_bar(cx))
    }
}
