//! Connects the state, the arriving lines and the parts of the window.

use std::sync::atomic::Ordering;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{
    ClipboardItem, Context, Entity, FocusHandle, SharedString, Task, UniformListScrollHandle, Window,
};
use gpui::{Pixels, div, px};
use gpui_component::ActiveTheme;
use gpui_component::input::{InputEvent, InputState};

use super::log_row::ROW_HEIGHT;
use super::state::WindowState;
use super::theme::{self, BODY_SIZE, Palette};
use super::{Dismiss, FocusExclusion, FocusFilter, TogglePause, ToggleSources};
use crate::entry::LogEntry;
use crate::filter::FilterSpec;
use crate::sources::{SharedState, StopFlag};

pub const KEY_CONTEXT: &str = "RiverLogs";

/// Time per round for taking lines, short enough to keep the window at 60 frames per second.
const COLLECT_TIME: Duration = Duration::from_millis(8);
const BUSY_INTERVAL: Duration = Duration::from_millis(8);
const IDLE_INTERVAL: Duration = Duration::from_millis(40);
/// Rounding can leave the list slightly before its end.
const END_TOLERANCE: f32 = 1.0;
/// Narrower windows show the details below the log and hide the sources at first.
const NARROW_WIDTH: Pixels = px(900.0);

#[derive(Clone, Copy, PartialEq)]
pub enum WindowWidth {
    Narrow,
    Wide,
}

impl WindowWidth {
    fn of(window: &Window) -> Self {
        if window.viewport_size().width < NARROW_WIDTH { Self::Narrow } else { Self::Wide }
    }
}

pub struct MainView {
    pub state: WindowState,
    entries: Receiver<LogEntry>,
    source_states: Vec<SharedState>,
    stop: StopFlag,
    /// What the user chose. Until then the width of the window decides.
    shows_sources: Option<bool>,
    pub include_input: Entity<InputState>,
    pub exclude_input: Entity<InputState>,
    pub list_focus: FocusHandle,
    pub scroll: UniformListScrollHandle,
    was_at_end: bool,
    /// Height of the list when the scroll position was last checked.
    list_height: Pixels,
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
        source_states: Vec<SharedState>,
        stop: StopFlag,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        theme::follow_system(window, cx);
        cx.observe_window_appearance(window, |_, window, cx| {
            theme::follow_system(window, cx);
        })
        .detach();

        let spec = &state.wanted_filter;
        let include_input = pattern_input("Search the log", &spec.include, window, cx);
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
            source_states,
            stop,
            shows_sources: None,
            include_input,
            exclude_input,
            list_focus,
            scroll: UniformListScrollHandle::new(),
            was_at_end: true,
            list_height: Pixels::ZERO,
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
        self.follow_source_states(cx);
        self.follow_scrolling(cx);
        let Ok(first) = self.entries.try_recv() else {
            return IDLE_INTERVAL;
        };
        self.keep_lines_in_place(|this| {
            this.state.push(first);
            let deadline = Instant::now() + COLLECT_TIME;
            while Instant::now() < deadline
                && let Ok(entry) = this.entries.try_recv()
            {
                this.state.push(entry);
            }
        });
        cx.notify();
        BUSY_INTERVAL
    }

    fn follow_source_states(&mut self, cx: &mut Context<Self>) {
        let states: Vec<_> = self.source_states.iter().map(SharedState::get).collect();
        if states != self.state.source_states {
            self.state.source_states = states;
            cx.notify();
        }
    }

    /// Changes the shown lines without moving those on the screen: rows that disappear above the
    /// first visible one would otherwise shift all others.
    fn keep_lines_in_place(&mut self, change: impl FnOnce(&mut Self)) {
        let handle = self.scroll.0.borrow().base_handle.clone();
        let top_row = (-handle.offset().y / ROW_HEIGHT).max(0.0) as usize;
        let top_sequence = self.state.store.shown_sequence(top_row);
        change(self);
        if !self.state.is_paused() {
            self.scroll.scroll_to_bottom();
        } else if let Some(sequence) = top_sequence {
            let new_top_row = self.state.store.shown_before(sequence);
            let moved_rows = top_row as f32 - new_top_row as f32;
            let mut offset = handle.offset();
            offset.y = (offset.y + ROW_HEIGHT * moved_rows).min(px(0.0));
            handle.set_offset(offset);
        }
    }

    /// Leaving the end of the list, by wheel or scroll bar, pauses. Coming back resumes.
    fn follow_scrolling(&mut self, cx: &mut Context<Self>) {
        let handle = {
            let scroll = self.scroll.0.borrow();
            if scroll.deferred_scroll_to_item.is_some() {
                return;
            }
            scroll.base_handle.clone()
        };
        let height = handle.bounds().size.height;
        let has_new_height = std::mem::replace(&mut self.list_height, height) != height;
        if has_new_height && !self.state.is_paused() {
            // Another size moves the end away without any scrolling.
            self.scroll.scroll_to_bottom();
            cx.notify();
            return;
        }
        let is_at_end = -handle.offset().y >= handle.max_offset().y - px(END_TOLERANCE);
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
        let (filter, error) = self.state.usable_filter();
        self.filter_error = error.map(Into::into);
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

    pub fn clear_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.change_filter(WindowState::clear_filter, cx);
        for input in [&self.include_input, &self.exclude_input] {
            input.update(cx, |input, cx| input.set_value("", window, cx));
        }
    }

    pub fn toggle_sources(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.shows_sources = Some(!self.are_sources_visible(WindowWidth::of(window)));
        cx.notify();
    }

    fn are_sources_visible(&self, width: WindowWidth) -> bool {
        self.shows_sources.unwrap_or(width == WindowWidth::Wide)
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

impl MainView {
    /// The sources, the log and the details. In a narrow window the details are below the log.
    fn render_content(&self, width: WindowWidth, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let sidebar = self.are_sources_visible(width).then(|| self.render_sidebar(cx).into_any_element());
        let log = self.render_log_list(cx).into_any_element();
        let log_and_details = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .when(width == WindowWidth::Narrow, |area| area.flex_col())
            .child(log)
            .children(self.render_details(width, cx));
        div().flex_1().min_h_0().flex().children(sidebar).child(log_and_details)
    }
}

impl Render for MainView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let width = WindowWidth::of(window);
        div()
            .key_context(KEY_CONTEXT)
            .size_full()
            .flex()
            .flex_col()
            .bg(palette.surface)
            .text_color(palette.text)
            .text_size(BODY_SIZE)
            .font_family(cx.theme().font_family.clone())
            .on_action(cx.listener(|this, _: &FocusFilter, window, cx| {
                this.include_input.update(cx, |input, cx| input.focus(window, cx));
            }))
            .on_action(cx.listener(|this, _: &FocusExclusion, window, cx| {
                this.exclude_input.update(cx, |input, cx| input.focus(window, cx));
            }))
            .on_action(cx.listener(|this, _: &TogglePause, _, cx| this.toggle_pause(cx)))
            .on_action(cx.listener(|this, _: &ToggleSources, window, cx| this.toggle_sources(window, cx)))
            .on_action(cx.listener(|this, _: &Dismiss, window, cx| this.dismiss(window, cx)))
            .child(self.render_toolbar(width, window, cx))
            .child(self.render_filter_bar(cx))
            .children(self.render_filter_error(cx))
            .child(self.render_content(width, cx))
            .child(self.render_status_bar(cx))
    }
}
