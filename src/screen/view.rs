//! What the screen shows: the kept lines, the filter and the position.

use crate::entry::{LogEntry, SourceId};
use crate::filter::{Filter, FilterSpec};
use crate::labels;
use crate::store::{LogStore, Sequence};

#[cfg(test)]
mod tests;

const MAX_PATTERN_CHARS: usize = 200;

pub struct View {
    store: LogStore,
    /// While paused, the bottom row shows this line or the closest shown line before it.
    /// Otherwise the screen follows the newest line.
    paused_at: Option<Sequence>,
    draft: Option<Draft>,
    /// Why the last change of the filter was refused.
    error: Option<String>,
    labels: Vec<String>,
    /// Rows of the log area in the last frame.
    pub page_height: usize,
    column: u16,
    /// How far the widest line of the last frame reaches beyond the screen.
    pub max_column: u16,
}

/// A pattern that is being typed.
pub struct Draft {
    pub target: PatternKind,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PatternKind {
    Include,
    Exclude,
}

impl PatternKind {
    fn text_in(self, spec: &mut FilterSpec) -> &mut String {
        match self {
            Self::Include => &mut spec.include,
            Self::Exclude => &mut spec.exclude,
        }
    }
}

impl View {
    pub fn new(names: &[String], filter: Filter, max_lines: usize) -> Self {
        Self {
            store: LogStore::new(filter, max_lines),
            paused_at: None,
            draft: None,
            error: None,
            labels: labels::align(names),
            page_height: 1,
            column: 0,
            max_column: 0,
        }
    }

    pub fn push(&mut self, entry: LogEntry) {
        self.store.push(entry);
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

    pub fn clear_error(&mut self) {
        self.error = None;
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

    pub fn is_paused(&self) -> bool {
        self.paused_at.is_some()
    }

    pub fn toggle_pause(&mut self) {
        if self.is_paused() {
            self.scroll_to_newest();
        } else if let Some(newest) = self.store.end_sequence().checked_sub(1) {
            self.pause_at(newest);
        }
    }

    /// Lines that arrived during the pause and pass the filter.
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

    /// The entries for the screen, oldest first.
    pub fn page(&self) -> impl Iterator<Item = &LogEntry> {
        let end = self.shown_up_to_bottom();
        let start = end.saturating_sub(self.page_height);
        (start..end).filter_map(|index| self.store.shown_entry(index)).map(AsRef::as_ref)
    }

    /// Moves towards older lines and pauses, but keeps the page full.
    pub fn scroll_up(&mut self, rows: usize) {
        let oldest_page = self.oldest_page_end();
        let end = self.shown_up_to_bottom();
        let target = end.saturating_sub(rows).max(oldest_page);
        // Once lines were dropped, the paused page can end above the oldest full one.
        if target < end || (target > end && self.has_dropped_lines()) {
            self.pause_at_end(target);
        }
    }

    /// Moves towards newer lines. Reaching the newest one ends the pause.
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
        self.store.stop_counting();
    }

    pub fn draft(&self) -> Option<&Draft> {
        self.draft.as_ref()
    }

    pub fn start_editing(&mut self, target: PatternKind) {
        let text = target.text_in(&mut self.spec().clone()).clone();
        self.draft = Some(Draft { target, text });
    }

    pub fn type_character(&mut self, character: char) {
        if let Some(draft) = &mut self.draft
            && draft.text.chars().count() < MAX_PATTERN_CHARS
        {
            draft.text.push(character);
        }
    }

    pub fn erase_character(&mut self) {
        if let Some(draft) = &mut self.draft {
            draft.text.pop();
        }
    }

    /// Applies the draft, or keeps it for correction when it is invalid.
    pub fn accept_draft(&mut self) {
        let Some(draft) = self.draft.take() else {
            return;
        };
        self.change_filter(|spec| *draft.target.text_in(spec) = draft.text.clone());
        if self.error.is_some() {
            self.draft = Some(draft);
        }
    }

    pub fn cancel_draft(&mut self) {
        self.draft = None;
    }

    /// Starts a pause, or moves the page of the current one.
    fn pause_at(&mut self, bottom: Sequence) {
        self.paused_at = Some(bottom);
        self.store.count_new_lines();
    }

    /// Pauses with `end` shown lines up to the bottom row.
    fn pause_at_end(&mut self, end: usize) {
        if let Some(bottom) = end.checked_sub(1).and_then(|index| self.store.shown_sequence(index)) {
            self.pause_at(bottom);
        }
    }

    fn shown_up_to_bottom(&self) -> usize {
        self.paused_at.map_or(self.store.shown_len(), |bottom| self.store.shown_before(bottom + 1))
    }

    /// The same count when the oldest lines fill the page.
    fn oldest_page_end(&self) -> usize {
        self.page_height.min(self.store.shown_len())
    }
}
