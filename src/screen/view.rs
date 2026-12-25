//! What the screen shows: the kept records, the filter and the position.

use crate::entry::{LogEntry, SourceId};
use crate::filter::{Filter, FilterSpec};
use crate::labels;
use crate::rules::{Alert, AlertWatch, Highlighter};
use crate::settings::SettingsFile;
use crate::store::{LogStore, Order, Position, Sequence};
use crate::view_options::ViewOptions;

mod actions;
mod prompt;
#[cfg(test)]
mod tests;

pub use prompt::{Draft, Prompt};

use super::pages::Page;

pub struct View {
    store: LogStore,
    /// While paused, the bottom row shows this record or the closest shown one before it.
    /// Otherwise the screen follows the newest record.
    paused_at: Option<Position>,
    /// The record that single-record keys act on.
    current: Option<Sequence>,
    draft: Option<Draft>,
    /// Why the last key had no effect.
    error: Option<String>,
    /// What the last key did, when the screen does not show it.
    message: Option<String>,
    names: Vec<String>,
    labels: Vec<String>,
    pub columns: Vec<String>,
    pub highlighter: Highlighter,
    alerts: AlertWatch,
    pub alert_count: usize,
    must_signal: bool,
    settings: SettingsFile,
    last_saved_filter: Option<String>,
    pub shows_timeline: bool,
    /// Covers the log.
    pub open_page: Option<Page>,
    /// Rows of the log area in the last frame.
    pub page_height: usize,
    column: u16,
    /// How far the widest line of the last frame reaches beyond the screen.
    pub max_column: u16,
}

/// One row of the log area.
pub struct Row<'a> {
    pub entry: &'a LogEntry,
    pub is_current: bool,
    pub is_bookmarked: bool,
}

impl View {
    pub fn new(names: &[String], options: ViewOptions) -> Self {
        Self {
            store: options.create_store(),
            paused_at: None,
            current: None,
            draft: None,
            error: None,
            message: None,
            names: names.to_vec(),
            labels: labels::align(names),
            columns: options.columns,
            highlighter: options.highlighter,
            alerts: options.alerts,
            alert_count: 0,
            must_signal: false,
            settings: options.settings,
            last_saved_filter: None,
            shows_timeline: false,
            open_page: None,
            page_height: 1,
            column: 0,
            max_column: 0,
        }
    }

    pub fn push(&mut self, entry: LogEntry) {
        if let Some(alert) = self.alerts.check(&entry) {
            self.alert_count += 1;
            self.must_signal |= alert == Alert::Signal;
        }
        self.store.push(entry);
    }

    /// Whether the user has to be told about an alert. Each one is reported once.
    pub fn take_signal(&mut self) -> bool {
        std::mem::take(&mut self.must_signal)
    }

    pub fn store(&self) -> &LogStore {
        &self.store
    }

    pub fn label(&self, source: SourceId) -> &str {
        &self.labels[source]
    }

    pub fn spec(&self) -> &FilterSpec {
        self.store.filter().spec()
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    pub fn clear_messages(&mut self) {
        self.error = None;
        self.message = None;
    }

    /// Changes the filter. A change that makes a pattern invalid is refused and explained.
    pub fn change_filter(&mut self, change: impl FnOnce(&mut FilterSpec)) {
        let mut spec = self.spec().clone();
        change(&mut spec);
        match Filter::compile(spec) {
            Ok(filter) => self.store.set_filter(filter),
            Err(reason) => self.error = Some(reason),
        }
    }

    pub fn order(&self) -> Order {
        self.store.order()
    }

    pub fn toggle_order(&mut self) {
        self.store.set_order(self.order().toggled());
        self.paused_at = self.paused_at.map(|bottom| self.store.reposition(bottom));
    }

    pub fn is_paused(&self) -> bool {
        self.paused_at.is_some()
    }

    pub fn toggle_pause(&mut self) {
        if self.is_paused() {
            self.scroll_to_newest();
        } else {
            self.pause_at_newest();
        }
    }

    /// Records that arrived during the pause and pass the filter.
    pub fn new_lines(&self) -> usize {
        self.store.new_lines()
    }

    pub fn has_dropped_lines(&self) -> bool {
        self.store.has_dropped_lines()
    }

    pub fn column(&self) -> u16 {
        self.column.min(self.max_column)
    }

    pub fn scroll_left(&mut self, columns: u16) {
        self.column = self.column().saturating_sub(columns);
    }

    pub fn scroll_right(&mut self, columns: u16) {
        self.column = self.column().saturating_add(columns).min(self.max_column);
    }

    /// The rows for the screen from top to bottom.
    pub fn page(&self) -> impl Iterator<Item = Row<'_>> {
        self.visible_rows().filter_map(|index| {
            let sequence = self.store.shown_position(index)?.sequence;
            Some(Row {
                entry: self.store.get(sequence)?,
                is_current: self.current == Some(sequence),
                is_bookmarked: self.store.is_bookmarked(sequence),
            })
        })
    }

    fn visible_rows(&self) -> std::ops::Range<usize> {
        let end = self.shown_up_to_bottom();
        end.saturating_sub(self.page_height)..end
    }

    /// Moves towards older records and pauses, but keeps the page full.
    pub fn scroll_up(&mut self, rows: usize) {
        let oldest_page = self.oldest_page_end();
        let end = self.shown_up_to_bottom();
        let target = end.saturating_sub(rows).max(oldest_page);
        // Once records were dropped, the paused page can end above the oldest full one.
        if target < end || (target > end && self.has_dropped_lines()) {
            self.pause_at_end(target);
        }
    }

    /// Moves towards newer records. Reaching the newest one ends the pause.
    pub fn scroll_down(&mut self, rows: usize) {
        let target = self.shown_up_to_bottom().max(1).saturating_add(rows).max(self.oldest_page_end());
        if target < self.store.shown_len() {
            self.pause_at_end(target);
        } else {
            self.scroll_to_newest();
        }
    }

    pub fn scroll_to_oldest(&mut self) {
        self.scroll_up(self.store.shown_len());
    }

    pub fn scroll_to_newest(&mut self) {
        self.paused_at = None;
        self.current = None;
        self.store.stop_counting();
    }

    fn pause_at_newest(&mut self) {
        if let Some(newest) = self.store.newest_position() {
            self.pause_at(newest);
        }
    }

    /// Starts a pause, or moves the page of the current one.
    fn pause_at(&mut self, bottom: Position) {
        self.paused_at = Some(bottom);
        self.store.count_new_lines();
    }

    /// Pauses with `end` shown records up to the bottom row.
    fn pause_at_end(&mut self, end: usize) {
        if let Some(bottom) = end.checked_sub(1).and_then(|index| self.store.shown_position(index)) {
            self.pause_at(bottom);
        }
    }

    fn shown_up_to_bottom(&self) -> usize {
        self.paused_at.map_or(self.store.shown_len(), |bottom| self.store.shown_through(bottom))
    }

    /// The same count when the oldest records fill the page.
    fn oldest_page_end(&self) -> usize {
        self.page_height.min(self.store.shown_len())
    }
}
