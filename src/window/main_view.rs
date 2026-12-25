//! Connects the state, the arriving lines and the parts of the window.

use std::cell::RefCell;
use std::io;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{
    AnyElement, ClipboardItem, Context, Entity, FocusHandle, Pixels, SharedString, Task,
    UniformListScrollHandle, Window,
};
use gpui::{div, font, px};
use gpui_component::ActiveTheme;
use gpui_component::input::{InputEvent, InputState};

use super::groups::GroupsPanel;
use super::log_row::ROW_HEIGHT;
use super::overview::{Overview, Span};
use super::river::RiverPointer;
use super::state::WindowState;
use super::theme::{self, BODY_SIZE, Palette};
use super::{
    Dismiss, Export, FocusExclusion, FocusFilter, OpenFiles, ToggleGroups, ToggleLanes, TogglePause,
    ToggleSaved,
};
use crate::entry::LogEntry;
use crate::export::{self, Existing};
use crate::filter::FilterSpec;
use crate::rules::Alert;
use crate::settings::{SavedFilter, SettingsFile, WindowSettings};
use crate::sources::{SharedState, SourceKind, Sources, StopFlag};

pub const KEY_CONTEXT: &str = "RiverLogs";

/// Time per round for taking lines, short enough to keep the window at 60 frames per second.
const COLLECT_TIME: Duration = Duration::from_millis(8);
const BUSY_INTERVAL: Duration = Duration::from_millis(8);
const IDLE_INTERVAL: Duration = Duration::from_millis(40);
/// The river and the map look at every record, so they are drawn anew less often.
const OVERVIEW_INTERVAL: Duration = Duration::from_millis(250);
/// Rounding can leave the list slightly before its end.
const END_TOLERANCE: f32 = 1.0;
/// Narrower windows leave out labels.
const NARROW_WIDTH: Pixels = px(900.0);
/// Width of one bar of the river with its gap.
const BAR_WIDTH: Pixels = px(7.0);
const FALLBACK_CHAR_WIDTH: Pixels = px(7.5);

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

/// How the records are laid out.
#[derive(Clone, Copy, PartialEq)]
pub enum ListLayout {
    Merged,
    /// Every source flows in a column of its own.
    Lanes,
}

/// Where the lines come from.
pub struct Feed {
    pub entries: Receiver<LogEntry>,
    pub source_states: Vec<SharedState>,
    /// Taken away when the program ends.
    pub sources: Rc<RefCell<Option<Sources>>>,
    pub stop: StopFlag,
}

impl Feed {
    pub fn start(&mut self, kind: SourceKind) -> io::Result<()> {
        if let Some(sources) = self.sources.borrow_mut().as_mut() {
            sources.add(kind)?;
            self.source_states = sources.states();
        }
        Ok(())
    }
}

pub struct MainView {
    pub state: WindowState,
    pub feed: Feed,
    pub settings: SettingsFile,
    /// Written to the settings when the program ends.
    remembered: Rc<RefCell<WindowSettings>>,
    /// `None` follows the system.
    chosen_dark: Option<bool>,
    pub include_input: Entity<InputState>,
    pub exclude_input: Entity<InputState>,
    pub name_input: Entity<InputState>,
    pub path_input: Entity<InputState>,
    /// Whether the path input is shown although there are sources.
    pub asks_for_path: bool,
    pub list_focus: FocusHandle,
    pub scroll: UniformListScrollHandle,
    was_at_end: bool,
    /// Height of the list when the scroll position was last checked.
    list_height: Pixels,
    char_width: Pixels,
    pub layout: ListLayout,
    /// Characters that are scrolled out to the left.
    pub sideways: usize,
    pub overview: Overview,
    overview_built: Instant,
    is_overview_outdated: bool,
    pub span: Span,
    pub river: RiverPointer,
    pub groups: Option<GroupsPanel>,
    /// The saved filters while their shelf is open.
    pub shelf: Option<Vec<(String, SavedFilter)>>,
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
        feed: Feed,
        settings: SettingsFile,
        remembered: Rc<RefCell<WindowSettings>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let chosen_dark = remembered.borrow().is_dark;
        theme::apply(chosen_dark, window, cx);
        cx.observe_window_appearance(window, |this, window, cx| theme::apply(this.chosen_dark, window, cx))
            .detach();

        let spec = &state.wanted_filter;
        let include_input = text_input("Search the log", &spec.include, window, cx);
        let exclude_input = text_input("Exclude", &spec.exclude, window, cx);
        let name_input = text_input("Name for the current filter", "", window, cx);
        follow_input(&include_input, |spec| &mut spec.include, cx);
        follow_input(&exclude_input, |spec| &mut spec.exclude, cx);
        cx.subscribe_in(&name_input, window, |this, _, event: &InputEvent, window, cx| {
            if let InputEvent::PressEnter { .. } = event {
                this.save_filter(window, cx);
            }
        })
        .detach();
        let path_input = text_input("or type a path, such as /var/log/system.log", "", window, cx);
        cx.subscribe_in(&path_input, window, |this, _, event: &InputEvent, window, cx| {
            if let InputEvent::PressEnter { .. } = event {
                this.open_typed_path(window, cx);
            }
        })
        .detach();
        let list_focus = cx.focus_handle();
        list_focus.focus(window, cx);
        cx.spawn_in(window, async move |this, cx| {
            while let Ok(pause) = this.update_in(cx, Self::collect_lines) {
                cx.background_executor().timer(pause).await;
            }
        })
        .detach();

        Self {
            state,
            feed,
            settings,
            remembered,
            chosen_dark,
            include_input,
            exclude_input,
            name_input,
            path_input,
            asks_for_path: false,
            list_focus,
            scroll: UniformListScrollHandle::new(),
            was_at_end: true,
            list_height: Pixels::ZERO,
            char_width: FALLBACK_CHAR_WIDTH,
            layout: ListLayout::Merged,
            sideways: 0,
            overview: Overview::default(),
            overview_built: Instant::now(),
            is_overview_outdated: true,
            span: Span::All,
            river: RiverPointer::default(),
            groups: None,
            shelf: None,
            filter_error: None,
            feedback: None,
            filter_task: None,
        }
    }

    /// Takes over arrived lines and returns the time until the next round.
    fn collect_lines(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Duration {
        if self.feed.stop.load(Ordering::Relaxed) {
            cx.quit();
            return IDLE_INTERVAL;
        }
        if self.state.is_paused() && self.scroll.0.borrow().deferred_scroll_to_item.is_some() {
            // The list still has to move to a row, whose number must not change until then.
            return BUSY_INTERVAL;
        }
        self.follow_source_states(cx);
        self.follow_scrolling(cx);
        self.refresh_overview(window, cx);
        let Ok(first) = self.feed.entries.try_recv() else {
            return IDLE_INTERVAL;
        };
        let mut alert = None;
        self.keep_lines_in_place(|this| {
            alert = this.state.push(first);
            let deadline = Instant::now() + COLLECT_TIME;
            while Instant::now() < deadline
                && let Ok(entry) = this.feed.entries.try_recv()
            {
                alert = this.state.push(entry).filter(|alert| *alert == Alert::Signal).or(alert);
            }
        });
        if alert == Some(Alert::Signal) {
            window.play_system_bell();
            window.request_attention();
        }
        self.is_overview_outdated = true;
        cx.notify();
        BUSY_INTERVAL
    }

    fn follow_source_states(&mut self, cx: &mut Context<Self>) {
        let states: Vec<_> = self.feed.source_states.iter().map(SharedState::get).collect();
        if states != self.state.source_states {
            self.state.source_states = states;
            cx.notify();
        }
    }

    fn refresh_overview(&mut self, window: &Window, cx: &mut Context<Self>) {
        if !self.is_overview_outdated || self.overview_built.elapsed() < OVERVIEW_INTERVAL {
            return;
        }
        let bars = (window.viewport_size().width / BAR_WIDTH) as usize;
        self.overview = Overview::build(&self.state.store, bars, self.span);
        self.is_overview_outdated = false;
        self.overview_built = Instant::now();
        self.refresh_groups(cx);
        cx.notify();
    }

    /// Shows a changed span or bookmark in the next round.
    pub fn outdate_overview(&mut self, cx: &mut Context<Self>) {
        self.is_overview_outdated = true;
        cx.notify();
    }

    fn top_row(&self) -> usize {
        (-self.scroll.0.borrow().base_handle.offset().y / ROW_HEIGHT).max(0.0) as usize
    }

    pub fn visible_rows(&self) -> usize {
        let height = self.scroll.0.borrow().base_handle.bounds().size.height;
        ((height / ROW_HEIGHT) as usize).max(1)
    }

    /// Scrolls so that this row is the first visible one.
    pub fn scroll_to_top_row(&self, row: usize) {
        let handle = self.scroll.0.borrow().base_handle.clone();
        let mut offset = handle.offset();
        offset.y = -ROW_HEIGHT * row as f32;
        handle.set_offset(offset);
    }

    /// Changes the shown lines without moving those on the screen: rows that disappear above the
    /// first visible one would otherwise shift all others.
    fn keep_lines_in_place(&mut self, change: impl FnOnce(&mut Self)) {
        self.keep_row_in_place(self.top_row(), change);
    }

    pub fn keep_row_in_place(&mut self, row: usize, change: impl FnOnce(&mut Self)) {
        let anchor = self.state.anchor_at(row);
        change(self);
        if !self.state.is_paused() {
            self.scroll.scroll_to_bottom();
        } else if let Some(anchor) = anchor {
            let moved_rows = row as f32 - self.state.row_of_anchor(anchor) as f32;
            let handle = self.scroll.0.borrow().base_handle.clone();
            let mut offset = handle.offset();
            offset.y = (offset.y + ROW_HEIGHT * moved_rows).min(px(0.0));
            handle.set_offset(offset);
        }
    }

    /// Scrolls as little as possible until the record and its details are visible.
    pub fn reveal(&mut self, index: usize) {
        let (top, visible) = (self.top_row(), self.visible_rows());
        let row = self.state.row_of(index);
        let details = self.state.row_of(index + 1) - row - 1;
        let last = row + details.min(visible.saturating_sub(1));
        if row < top || row >= top + visible {
            self.scroll_to_top_row(row.saturating_sub(visible / 3));
        } else if last >= top + visible {
            self.scroll_to_top_row(last + 1 - visible);
        }
    }

    /// Leaving the end of the list, by wheel or map, pauses. Coming back resumes, unless the user
    /// reads details, which can reach the end too.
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
                (true, true) if self.state.detailed_entry().is_none() => self.state.resume(),
                _ => return,
            }
            cx.notify();
        }
    }

    pub fn resume(&mut self, cx: &mut Context<Self>) {
        self.state.resume();
        self.state.shows_details = false;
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
                this.outdate_overview(cx);
            });
        }));
    }

    pub fn clear_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.use_filter(WindowState::clear_filter, window, cx);
    }

    /// Changes the filter from outside the inputs, which then show the new texts.
    pub fn use_filter(
        &mut self,
        change: impl FnOnce(&mut WindowState),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.change_filter(change, cx);
        let FilterSpec { include, exclude, .. } = self.state.wanted_filter.clone();
        for (input, text) in [(&self.include_input, include), (&self.exclude_input, exclude)] {
            input.update(cx, |input, cx| input.set_value(text, window, cx));
        }
    }

    pub fn toggle_order(&mut self, cx: &mut Context<Self>) {
        self.keep_lines_in_place(|this| this.state.toggle_order());
        self.outdate_overview(cx);
    }

    pub fn toggle_layout(&mut self, cx: &mut Context<Self>) {
        self.layout = match self.layout {
            ListLayout::Merged => ListLayout::Lanes,
            ListLayout::Lanes => ListLayout::Merged,
        };
        cx.notify();
    }

    pub fn toggle_mode(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.chosen_dark = Some(!cx.theme().is_dark());
        theme::apply(self.chosen_dark, window, cx);
        cx.notify();
    }

    pub fn toggle_shelf(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.feedback = None;
        if self.shelf.take().is_none() {
            self.open_shelf();
            self.name_input.update(cx, |input, cx| input.focus(window, cx));
        } else {
            self.list_focus.focus(window, cx);
        }
        cx.notify();
    }

    fn open_shelf(&mut self) {
        match self.settings.read() {
            Ok(settings) => self.shelf = Some(settings.filters.into_iter().collect()),
            Err(reason) => self.feedback = Some(reason.into()),
        }
    }

    pub fn save_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.name_input.read(cx).value().trim().to_string();
        let filter = SavedFilter::of(&self.state.wanted_filter, &self.state.names);
        match self.settings.save_filter(&name, filter) {
            Ok(()) => {
                self.feedback = Some(format!("Saved the filter {name}").into());
                self.name_input.update(cx, |input, cx| input.set_value("", window, cx));
                self.open_shelf();
            }
            Err(reason) => self.feedback = Some(reason.into()),
        }
        cx.notify();
    }

    pub fn forget_filter(&mut self, name: &str, cx: &mut Context<Self>) {
        let result = self.settings.change(|settings| {
            settings.filters.remove(name);
        });
        match result {
            Ok(()) => self.open_shelf(),
            Err(reason) => self.feedback = Some(reason.into()),
        }
        cx.notify();
    }

    pub fn copy(&mut self, text: String, what: impl Into<SharedString>, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.feedback = Some(what.into());
        cx.notify();
    }

    /// Asks for a file name. Without the dialog of the system, which Linux may lack, the file goes
    /// to the working directory.
    pub fn export(&mut self, cx: &mut Context<Self>) {
        let directory = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let name = export::suggested_name();
        let answer = cx.prompt_for_new_path(&directory, Some(&name));
        cx.spawn(async move |this, cx| {
            let target = match answer.await {
                Ok(Ok(Some(path))) => (path, Existing::Replace),
                Ok(Ok(None)) => return,
                Ok(Err(_)) | Err(_) => (directory.join(name), Existing::Refuse),
            };
            // The window can be closed by now, then nothing is written.
            let _ = this.update(cx, |this, cx| this.write_shown(&target.0, target.1, cx));
        })
        .detach();
    }

    fn write_shown(&mut self, path: &std::path::Path, existing: Existing, cx: &mut Context<Self>) {
        let names = &self.state.names;
        let records =
            self.state.store.shown_entries().map(|entry| export::record_text(entry, &names[entry.source]));
        self.feedback = Some(match export::write_file(path, records, existing) {
            Ok(count) => format!("{count} records written to {}", path.display()).into(),
            Err(reason) => reason.into(),
        });
        cx.notify();
    }

    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.asks_for_path)
            || self.shelf.take().is_some()
            || !self.list_focus.is_focused(window)
        {
            self.list_focus.focus(window, cx);
        } else if self.groups.take().is_some() {
        } else if self.state.shows_details {
            self.keep_lines_in_place(|this| this.state.shows_details = false);
        } else {
            self.state.clear_selection();
        }
        cx.notify();
    }

    /// What is between the river and the log.
    fn render_control_rows(
        &self,
        width: WindowWidth,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut rows = vec![
            self.render_arms(width, cx).into_any_element(),
            self.render_command_row(width, window, cx).into_any_element(),
        ];
        rows.extend(self.render_path_row(cx).map(IntoElement::into_any_element));
        rows.extend(self.render_shelf(cx).map(IntoElement::into_any_element));
        rows.extend(self.render_conditions(cx).map(IntoElement::into_any_element));
        rows.extend(self.render_filter_error(cx).map(IntoElement::into_any_element));
        rows.extend(self.render_alert(cx).map(IntoElement::into_any_element));
        rows
    }

    /// Breaks the open details for the current width of the list.
    pub fn arrange_details(&mut self) {
        let width = self.scroll.0.borrow().base_handle.bounds().size.width - super::details::INDENT;
        self.state.arrange_details((width / self.char_width).max(0.0) as usize);
    }

    fn measure_font(&mut self, window: &Window, cx: &Context<Self>) {
        let mono = font(cx.theme().mono_font_family.clone());
        let id = window.text_system().resolve_font(&mono);
        let width = window.text_system().ch_advance(id, cx.theme().mono_font_size);
        self.char_width = width.unwrap_or(FALLBACK_CHAR_WIDTH);
    }

    fn note_settings(&self, window: &Window) {
        let size = window.viewport_size();
        *self.remembered.borrow_mut() = WindowSettings {
            size: Some((size.width.into(), size.height.into())),
            is_dark: self.chosen_dark,
            filter: SavedFilter::of(&self.state.wanted_filter, &self.state.names),
            columns: self.state.columns.clone(),
        };
    }
}

fn text_input(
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
            if *pattern(&mut this.state.wanted_filter) != text {
                this.change_filter(|state| *pattern(&mut state.wanted_filter) = text, cx);
            }
        }
    })
    .detach();
}

impl Render for MainView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.measure_font(window, cx);
        self.arrange_details();
        self.note_settings(window);
        let palette = Palette::of(cx);
        let width = WindowWidth::of(window);
        let has_sources = !self.state.names.is_empty();
        let rows = if has_sources { self.render_control_rows(width, window, cx) } else { Vec::new() };
        let content = match &self.groups {
            _ if !has_sources => self.render_start(cx).into_any_element(),
            Some(groups) => self.render_groups(groups, cx).into_any_element(),
            None => self.render_log(width, window, cx).into_any_element(),
        };
        div()
            .key_context(KEY_CONTEXT)
            .size_full()
            .flex()
            .flex_col()
            .bg(palette.ground)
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
            .on_action(cx.listener(|this, _: &ToggleSaved, window, cx| this.toggle_shelf(window, cx)))
            .on_action(cx.listener(|this, _: &ToggleGroups, _, cx| this.toggle_groups(cx)))
            .on_action(cx.listener(|this, _: &ToggleLanes, _, cx| this.toggle_layout(cx)))
            .on_action(cx.listener(|this, _: &Export, _, cx| this.export(cx)))
            .on_action(cx.listener(|this, _: &OpenFiles, window, cx| this.choose_files(window, cx)))
            .on_action(cx.listener(|this, _: &Dismiss, window, cx| this.dismiss(window, cx)))
            .child(self.render_river(width, cx))
            .children(rows)
            .child(content)
            .child(self.render_status_bar(cx))
    }
}
