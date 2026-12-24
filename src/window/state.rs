//! What the window shows and what is selected. Works without a window, so it can be tested.

use std::sync::Arc;

use crate::entry::{LogEntry, SourceId};
use crate::filter::{Filter, FilterSpec};
use crate::sources::SourceState;
use crate::store::{LogStore, Sequence};

mod counts;
#[cfg(test)]
mod tests;

pub use counts::Counts;

pub struct WindowState {
    pub store: LogStore,
    pub counts: Counts,
    pub names: Vec<String>,
    pub source_states: Vec<SourceState>,
    /// What the user asked for. The store may still use the last valid filter.
    pub wanted_filter: FilterSpec,
    selection: Option<Selection>,
    is_paused: bool,
    pub shows_details: bool,
}

/// The shown lines between two lines, both included.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Selection {
    anchor: Sequence,
    /// The line that moves when the selection is extended. Its details are shown.
    head: Sequence,
}

/// What happens to the current selection when another line is chosen.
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Direction {
    Older,
    Newer,
}

impl WindowState {
    pub fn new(names: Vec<String>, filter: Filter, max_lines: usize) -> Self {
        Self {
            counts: Counts::new(names.len()),
            source_states: vec![SourceState::default(); names.len()],
            names,
            wanted_filter: filter.spec().clone(),
            store: LogStore::new(filter, max_lines),
            selection: None,
            is_paused: false,
            shows_details: false,
        }
    }

    pub fn push(&mut self, entry: LogEntry) {
        self.counts.add(&entry);
        if let Some(dropped) = self.store.push(entry) {
            self.counts.remove(&dropped);
        }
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

    pub fn toggle_source(&mut self, source: SourceId) {
        let hidden = &mut self.wanted_filter.hidden_sources;
        if !hidden.remove(&source) {
            hidden.insert(source);
        }
    }

    /// The filter to use for what the user wants, and why a pattern of it cannot be used. In that
    /// case the last valid patterns stay, while the level and the sources still apply.
    pub fn usable_filter(&self) -> (Filter, Option<String>) {
        let wanted = self.wanted_filter.clone();
        let reason = match Filter::compile(wanted.clone()) {
            Ok(filter) => return (filter, None),
            Err(reason) => reason,
        };
        let current = self.store.filter();
        let FilterSpec { min_level, hidden_sources, .. } = wanted;
        let spec = FilterSpec { min_level, hidden_sources, ..current.spec().clone() };
        let filter = Filter::compile(spec).unwrap_or_else(|_| current.clone());
        (filter, Some(reason))
    }

    /// Shows every line again. How the patterns are read stays as it is.
    pub fn clear_filter(&mut self) {
        let FilterSpec { syntax, scope, .. } = self.wanted_filter;
        self.wanted_filter = FilterSpec { syntax, scope, ..FilterSpec::default() };
    }

    /// Chooses the shown line at `index` and pauses, so that it stays in place.
    pub fn select(&mut self, index: usize, mode: Select) {
        let Some(head) = self.store.shown_sequence(index) else {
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

    /// Moves by `rows` and returns the new row. Without a selection it starts at the newest line.
    pub fn move_selection(&mut self, direction: Direction, rows: usize, mode: Select) -> Option<usize> {
        let newest = self.store.shown_len().checked_sub(1)?;
        let target = match (self.head_index(), direction) {
            (None, _) => newest,
            (Some(index), Direction::Older) => index.saturating_sub(rows),
            (Some(index), Direction::Newer) => index.saturating_add(rows).min(newest),
        };
        self.select(target, mode);
        Some(target)
    }

    pub fn clear_selection(&mut self) {
        self.selection = None;
    }

    pub fn is_selected(&self, sequence: Sequence) -> bool {
        self.selected_range().is_some_and(|(first, last)| (first..=last).contains(&sequence))
    }

    pub fn selected_count(&self) -> usize {
        self.selected_rows().len()
    }

    /// The selected lines as the plain output prints them.
    pub fn selected_text(&self) -> String {
        let entries = self.selected_rows().filter_map(|index| self.store.shown_entry(index));
        let lines = entries.map(|entry| format!("{} | {entry}", self.names[entry.source]));
        lines.collect::<Vec<_>>().join("\n")
    }

    /// The line whose details are open.
    pub fn detailed_entry(&self) -> Option<&Arc<LogEntry>> {
        let head = self.selection.filter(|_| self.shows_details)?.head;
        self.store.get(head)
    }

    fn selected_range(&self) -> Option<(Sequence, Sequence)> {
        self.selection.map(|Selection { anchor, head }| (anchor.min(head), anchor.max(head)))
    }

    fn selected_rows(&self) -> std::ops::Range<usize> {
        self.selected_range()
            .map_or(0..0, |(first, last)| self.store.shown_before(first)..self.store.shown_before(last + 1))
    }

    /// The row of the head, or the closest one when the head is not shown any more.
    fn head_index(&self) -> Option<usize> {
        let head = self.selection?.head;
        Some(self.store.shown_before(head + 1).saturating_sub(1))
    }
}
