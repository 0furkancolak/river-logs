//! What the window shows and what is selected. Works without a window, so it can be tested.

use std::sync::Arc;

use crate::entry::{LogEntry, SourceId};
use crate::export;
use crate::filter::{Filter, FilterSpec};
use crate::rules::{Alert, AlertWatch, Highlighter};
use crate::sources::SourceState;
use crate::store::{Direction, LogStore, Position, Pushed, Sequence, Target};
use crate::view_options::ViewOptions;

mod counts;
mod rows;
#[cfg(test)]
mod tests;

pub use counts::Counts;
pub use rows::Row;

use super::detail_lines::{self, DetailLine};

pub struct WindowState {
    pub store: LogStore,
    pub counts: Counts,
    pub names: Vec<String>,
    pub source_states: Vec<SourceState>,
    pub columns: Vec<String>,
    pub highlighter: Highlighter,
    alerts: AlertWatch,
    pub alert_report: Option<AlertReport>,
    /// What the user asked for. The store may still use the last valid filter.
    pub wanted_filter: FilterSpec,
    /// The store gets it later, when the lines were checked in the background.
    last_valid_filter: Filter,
    selection: Option<Selection>,
    is_paused: bool,
    pub shows_details: bool,
    /// The opened details, one element for each row they take below their record.
    detail_lines: Vec<DetailLine>,
}

/// The lines that an alert is about, until the user dismisses them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AlertReport {
    pub count: usize,
    pub latest: Sequence,
}

/// The shown records between two of them, both included.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Selection {
    anchor: Position,
    /// The record that moves when the selection is extended. Its details are shown.
    head: Position,
}

/// What happens to the current selection when another record is chosen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Select {
    Replace,
    Extend,
}

impl Select {
    pub fn from_shift(is_shift_held: bool) -> Self {
        if is_shift_held { Self::Extend } else { Self::Replace }
    }
}

impl WindowState {
    pub fn new(names: Vec<String>, options: ViewOptions) -> Self {
        Self {
            counts: Counts::new(names.len()),
            source_states: vec![SourceState::default(); names.len()],
            names,
            wanted_filter: options.filter.spec().clone(),
            last_valid_filter: options.filter.clone(),
            store: options.create_store(),
            columns: options.columns,
            highlighter: options.highlighter,
            alerts: options.alerts,
            alert_report: None,
            selection: None,
            is_paused: false,
            shows_details: false,
            detail_lines: Vec::new(),
        }
    }

    /// Adds a line and tells whether the user has to be alerted about it.
    pub fn push(&mut self, entry: LogEntry) -> Option<Alert> {
        let alert = self.alerts.check(&entry);
        let (source, level) = (entry.source, entry.level);
        let latest = match self.store.push(entry) {
            Pushed::Joined { record } => record,
            Pushed::Added { dropped } => {
                self.counts.add(source, level);
                if let Some(dropped) = dropped {
                    self.counts.remove(dropped.source, dropped.level);
                }
                self.store.end_sequence() - 1
            }
        };
        if alert.is_some() {
            let count = self.alert_report.map_or(0, |report| report.count) + 1;
            self.alert_report = Some(AlertReport { count, latest });
        }
        alert
    }

    pub fn is_paused(&self) -> bool {
        self.is_paused
    }

    pub fn pause(&mut self) {
        self.is_paused = true;
        self.store.count_new_lines();
    }

    pub fn resume(&mut self) {
        self.is_paused = false;
        self.store.stop_counting();
    }

    pub fn add_source(&mut self, name: String) {
        self.names.push(name);
        self.source_states.push(SourceState::default());
        self.counts.add_source();
    }

    pub fn add_rules(&mut self, highlighter: Highlighter, alerts: AlertWatch) {
        self.highlighter.extend(highlighter);
        self.alerts.extend(alerts);
    }

    pub fn toggle_source(&mut self, source: SourceId) {
        let hidden = &mut self.wanted_filter.hidden_sources;
        if !hidden.remove(&source) {
            hidden.insert(source);
        }
    }

    /// Sources whose lines are shown.
    pub fn visible_sources(&self) -> Vec<SourceId> {
        let hidden = &self.wanted_filter.hidden_sources;
        (0..self.names.len()).filter(|source| !hidden.contains(source)).collect()
    }

    pub fn toggle_order(&mut self) {
        self.store.set_order(self.store.order().toggled());
        self.selection = self.selection.map(|Selection { anchor, head }| Selection {
            anchor: self.store.reposition(anchor),
            head: self.store.reposition(head),
        });
    }

    pub fn toggle_column(&mut self, name: &str) {
        match self.columns.iter().position(|column| column == name) {
            Some(index) => {
                self.columns.remove(index);
            }
            None => self.columns.push(name.into()),
        }
    }

    /// The filter to use for what the user wants, and why a pattern of it cannot be used. In that
    /// case the last valid patterns stay, while everything else still applies.
    pub fn usable_filter(&mut self) -> (Filter, Option<String>) {
        let wanted = self.wanted_filter.clone();
        let reason = match Filter::compile(wanted.clone()) {
            Ok(filter) => {
                self.last_valid_filter = filter.clone();
                return (filter, None);
            }
            Err(reason) => reason,
        };
        let FilterSpec { include, exclude, syntax, .. } = self.last_valid_filter.spec().clone();
        let filter = Filter::compile(FilterSpec { include, exclude, syntax, ..wanted });
        (filter.unwrap_or_else(|_| self.last_valid_filter.clone()), Some(reason))
    }

    /// Shows every line again. How the patterns are read stays as it is.
    pub fn clear_filter(&mut self) {
        let FilterSpec { syntax, scope, others, .. } = self.wanted_filter;
        self.wanted_filter = FilterSpec { syntax, scope, others, ..FilterSpec::default() };
    }

    /// Chooses the shown record at `index` and pauses, so that it stays in place.
    pub fn select(&mut self, index: usize, mode: Select) {
        let Some(head) = self.store.shown_position(index) else {
            return;
        };
        let kept_anchor = self.selection.filter(|_| mode == Select::Extend).map(|old| old.anchor);
        self.selection = Some(Selection { anchor: kept_anchor.unwrap_or(head), head });
        self.pause();
    }

    pub fn select_all(&mut self) {
        self.select(0, Select::Replace);
        self.select(self.store.shown_len().saturating_sub(1), Select::Extend);
    }

    /// Moves by `count` and returns the new index. Without a selection it starts at the newest.
    pub fn move_selection(&mut self, direction: Direction, count: usize, mode: Select) -> Option<usize> {
        let newest = self.store.shown_len().checked_sub(1)?;
        let target = match (self.head_index(), direction) {
            (None, _) => newest,
            (Some(index), Direction::Older) => index.saturating_sub(count),
            (Some(index), Direction::Newer) => index.saturating_add(count).min(newest),
        };
        self.select(target, mode);
        Some(target)
    }

    /// Chooses the closest target and returns its index.
    pub fn jump(&mut self, target: Target, direction: Direction) -> Option<usize> {
        let index =
            self.store.find_shown(target, self.selection.map(|selection| selection.head), direction)?;
        self.select(index, Select::Replace);
        Some(index)
    }

    /// Chooses a record by its sequence, when the filter shows it.
    pub fn go_to(&mut self, sequence: Sequence) -> Option<usize> {
        let position = self.store.position_of(sequence)?;
        let index = self.store.shown_before(position);
        (self.store.shown_position(index) == Some(position)).then(|| {
            self.select(index, Select::Replace);
            index
        })
    }

    /// Whether the details of the shown record at `index` are open.
    pub fn is_open(&self, index: usize) -> bool {
        self.shows_details && self.is_head(index)
    }

    /// Whether the shown record at `index` was chosen last.
    pub fn is_head(&self, index: usize) -> bool {
        let head = self.selection.map(|selection| selection.head);
        head.is_some() && self.store.shown_position(index) == head
    }

    pub fn clear_selection(&mut self) {
        self.selection = None;
    }

    pub fn is_selected(&self, position: Position) -> bool {
        self.selected_range().is_some_and(|(first, last)| (first..=last).contains(&position))
    }

    pub fn selected_count(&self) -> usize {
        self.selected_indexes().len()
    }

    /// The selected records as the plain output prints them.
    pub fn selected_text(&self) -> String {
        let entries = self.selected_indexes().filter_map(|index| self.store.shown_entry(index));
        let lines = entries.map(|entry| export::record_text(entry, &self.names[entry.source]));
        lines.collect::<Vec<_>>().join("\n")
    }

    /// Sets the bookmark of the record chosen last, or takes it back.
    pub fn toggle_bookmark(&mut self) {
        if let Some(selection) = self.selection {
            self.store.toggle_bookmark(selection.head.sequence);
        }
    }

    /// The record whose details are open.
    pub fn detailed_entry(&self) -> Option<&Arc<LogEntry>> {
        let head = self.selection.filter(|_| self.shows_details)?.head;
        self.store.get(head.sequence)
    }

    /// Breaks the details into rows of `chars_per_row`.
    pub fn arrange_details(&mut self, chars_per_row: usize) {
        self.detail_lines =
            self.detailed_entry().map_or_else(Vec::new, |entry| detail_lines::arrange(entry, chars_per_row));
    }

    pub fn detail_line(&self, number: usize) -> Option<&DetailLine> {
        self.detail_lines.get(number)
    }

    fn selected_range(&self) -> Option<(Position, Position)> {
        self.selection.map(|Selection { anchor, head }| (anchor.min(head), anchor.max(head)))
    }

    fn selected_indexes(&self) -> std::ops::Range<usize> {
        self.selected_range()
            .map_or(0..0, |(first, last)| self.store.shown_before(first)..self.store.shown_through(last))
    }

    /// The index of the head, or the closest one when the head is not shown any more.
    fn head_index(&self) -> Option<usize> {
        let head = self.selection?.head;
        Some(self.store.shown_through(head).saturating_sub(1))
    }
}
