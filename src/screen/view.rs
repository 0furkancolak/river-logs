//! What the screen shows: the kept lines, the filter and the position.

use std::collections::VecDeque;

use crate::entry::{LogEntry, SourceId};
use crate::filter::Filter;
use crate::labels;

#[cfg(test)]
mod tests;

const MAX_FILTER_CHARS: usize = 200;

/// Counts every line ever received, so it still names the same line after old ones are dropped.
type Sequence = u64;

/// A frozen page. Without one the screen follows the newest line.
struct Pause {
    /// The bottom row shows this line or the closest shown line before it.
    bottom: Sequence,
    /// The first line that arrives after the pause started.
    since: Sequence,
    /// Lines since then that the filter shows.
    new_lines: usize,
}

pub struct View {
    entries: VecDeque<LogEntry>,
    first_sequence: Sequence,
    max_lines: usize,
    pause: Option<Pause>,
    filter: Filter,
    /// The text being typed, while the filter is edited.
    draft: Option<String>,
    labels: Vec<String>,
    /// Rows of the log area in the last frame.
    pub page_height: usize,
    column: u16,
    /// How far the widest line of the last frame reaches beyond the screen.
    pub max_column: u16,
}

impl View {
    pub fn new(names: &[String], filter: Filter, max_lines: usize) -> Self {
        Self {
            entries: VecDeque::new(),
            first_sequence: 0,
            max_lines,
            pause: None,
            filter,
            draft: None,
            labels: labels::align(names),
            page_height: 1,
            column: 0,
            max_column: 0,
        }
    }

    pub fn push(&mut self, entry: LogEntry) {
        if self.entries.len() == self.max_lines {
            self.entries.pop_front();
            self.first_sequence += 1;
        }
        if let Some(pause) = &mut self.pause
            && self.filter.accepts(&entry)
        {
            pause.new_lines += 1;
        }
        self.entries.push_back(entry);
    }

    pub fn label(&self, source: SourceId) -> &str {
        &self.labels[source]
    }

    pub fn filter(&self) -> &Filter {
        &self.filter
    }

    pub fn cycle_level(&mut self) {
        self.filter.cycle_level();
        self.recount_new_lines();
    }

    pub fn is_paused(&self) -> bool {
        self.pause.is_some()
    }

    pub fn toggle_pause(&mut self) {
        if self.is_paused() {
            self.pause = None;
        } else if let Some(newest) = self.end_sequence().checked_sub(1) {
            self.pause_at(newest);
        }
    }

    /// Lines that arrived during the pause and pass the filter.
    pub fn new_lines(&self) -> usize {
        self.pause.as_ref().map_or(0, |pause| pause.new_lines)
    }

    /// Whether the start of the log is no longer in memory.
    pub fn has_dropped_lines(&self) -> bool {
        self.first_sequence > 0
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
    pub fn page(&self) -> Vec<&LogEntry> {
        let mut page: Vec<&LogEntry> = self
            .entries
            .iter()
            .take(self.entries_up_to_bottom())
            .rev()
            .filter(|entry| self.filter.accepts(entry))
            .take(self.page_height)
            .collect();
        page.reverse();
        page
    }

    /// Moves towards older lines and pauses, but keeps the page full.
    pub fn scroll_up(&mut self, rows: usize) {
        let shown = self.shown_sequences();
        let oldest_page = self.first_full_page(&shown);
        let bottom = self.bottom_index(&shown);
        let target = bottom.map_or(oldest_page, |bottom| bottom.saturating_sub(rows).max(oldest_page));
        // Once lines were dropped, the paused page can end above the oldest full one.
        let can_move = bottom.is_some_and(|bottom| target < bottom) || self.has_dropped_lines();
        if can_move && bottom != Some(target) && !shown.is_empty() {
            self.pause_at(shown[target]);
        }
    }

    /// Moves towards newer lines. Reaching the newest one ends the pause.
    pub fn scroll_down(&mut self, rows: usize) {
        let shown = self.shown_sequences();
        let below = self.bottom_index(&shown).unwrap_or(0) + rows;
        let target = below.max(self.first_full_page(&shown));
        match shown.get(target) {
            Some(sequence) if target + 1 < shown.len() => self.pause_at(*sequence),
            _ => self.pause = None,
        }
    }

    pub fn scroll_to_oldest(&mut self) {
        self.scroll_up(self.entries.len());
    }

    pub fn scroll_to_newest(&mut self) {
        self.pause = None;
    }

    pub fn draft(&self) -> Option<&str> {
        self.draft.as_deref()
    }

    pub fn start_editing(&mut self) {
        self.draft = Some(self.filter.text().into());
    }

    pub fn type_character(&mut self, character: char) {
        if let Some(draft) = &mut self.draft
            && draft.chars().count() < MAX_FILTER_CHARS
        {
            draft.push(character);
        }
    }

    pub fn erase_character(&mut self) {
        if let Some(draft) = &mut self.draft {
            draft.pop();
        }
    }

    pub fn accept_draft(&mut self) {
        if let Some(draft) = self.draft.take() {
            self.filter.set_text(&draft);
            self.recount_new_lines();
        }
    }

    pub fn cancel_draft(&mut self) {
        self.draft = None;
    }

    pub fn clear_filter_text(&mut self) {
        self.filter.set_text("");
        self.recount_new_lines();
    }

    fn end_sequence(&self) -> Sequence {
        self.first_sequence + self.entries.len() as Sequence
    }

    /// Starts a pause, or moves the page of the current one.
    fn pause_at(&mut self, bottom: Sequence) {
        let since = self.end_sequence();
        self.pause.get_or_insert(Pause { bottom, since, new_lines: 0 }).bottom = bottom;
    }

    /// A changed filter shows other lines. Only those still in memory can be counted again.
    fn recount_new_lines(&mut self) {
        if let Some(pause) = &mut self.pause {
            let old_entries = pause.since.saturating_sub(self.first_sequence) as usize;
            let new_entries = self.entries.iter().skip(old_entries);
            pause.new_lines = new_entries.filter(|entry| self.filter.accepts(entry)).count();
        }
    }

    fn entries_up_to_bottom(&self) -> usize {
        match &self.pause {
            None => self.entries.len(),
            Some(pause) => (pause.bottom + 1).saturating_sub(self.first_sequence) as usize,
        }
    }

    fn shown_sequences(&self) -> Vec<Sequence> {
        self.entries
            .iter()
            .zip(self.first_sequence..)
            .filter(|(entry, _)| self.filter.accepts(entry))
            .map(|(_, sequence)| sequence)
            .collect()
    }

    /// The index of the bottom line when the oldest lines fill the page.
    fn first_full_page(&self, shown: &[Sequence]) -> usize {
        self.page_height.min(shown.len()).saturating_sub(1)
    }

    fn bottom_index(&self, shown: &[Sequence]) -> Option<usize> {
        let end = self.first_sequence + self.entries_up_to_bottom() as Sequence;
        shown.partition_point(|sequence| *sequence < end).checked_sub(1)
    }
}
