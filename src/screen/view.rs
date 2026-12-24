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

#[derive(Clone, Copy, PartialEq, Debug)]
enum Position {
    Newest,
    /// Paused. The bottom row shows this line or the closest shown line before it.
    PausedAt(Sequence),
}

pub struct View {
    entries: VecDeque<LogEntry>,
    first_sequence: Sequence,
    max_lines: usize,
    position: Position,
    filter: Filter,
    /// The text being typed, while the filter is edited.
    draft: Option<String>,
    labels: Vec<String>,
    /// Rows of the log area in the last frame.
    pub page_height: usize,
    pub column: u16,
}

impl View {
    pub fn new(names: &[String], filter: Filter, max_lines: usize) -> Self {
        Self {
            entries: VecDeque::new(),
            first_sequence: 0,
            max_lines,
            position: Position::Newest,
            filter,
            draft: None,
            labels: labels::align(names),
            page_height: 1,
            column: 0,
        }
    }

    pub fn push(&mut self, entry: LogEntry) {
        if self.entries.len() == self.max_lines {
            self.entries.pop_front();
            self.first_sequence += 1;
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
    }

    pub fn is_paused(&self) -> bool {
        self.position != Position::Newest
    }

    pub fn toggle_pause(&mut self) {
        self.position = if self.is_paused() { Position::Newest } else { self.paused_at_newest() };
    }

    /// Lines received since the pause, whether or not the filter shows them.
    pub fn unseen_lines(&self) -> u64 {
        match self.position {
            Position::Newest => 0,
            Position::PausedAt(bottom) => self.end_sequence().saturating_sub(bottom + 1),
        }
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
        let Some(bottom) = self.bottom_index(&shown) else {
            return;
        };
        let target = bottom.saturating_sub(rows).max(self.first_full_page(&shown));
        if target < bottom {
            self.position = Position::PausedAt(shown[target]);
        }
    }

    /// Moves towards newer lines. Reaching the newest one ends the pause.
    pub fn scroll_down(&mut self, rows: usize) {
        let shown = self.shown_sequences();
        let below = self.bottom_index(&shown).unwrap_or(0) + rows;
        let target = below.max(self.first_full_page(&shown));
        self.position = match shown.get(target) {
            Some(sequence) if target + 1 < shown.len() => Position::PausedAt(*sequence),
            _ => Position::Newest,
        };
    }

    pub fn scroll_to_oldest(&mut self) {
        self.scroll_up(self.entries.len());
    }

    pub fn scroll_to_newest(&mut self) {
        self.position = Position::Newest;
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
        }
    }

    pub fn cancel_draft(&mut self) {
        self.draft = None;
    }

    pub fn clear_filter_text(&mut self) {
        self.filter.set_text("");
    }

    fn end_sequence(&self) -> Sequence {
        self.first_sequence + self.entries.len() as Sequence
    }

    fn paused_at_newest(&self) -> Position {
        match self.end_sequence().checked_sub(1) {
            Some(newest) => Position::PausedAt(newest),
            None => Position::Newest,
        }
    }

    fn bottom_sequence(&self) -> Sequence {
        match self.position {
            Position::Newest => self.end_sequence(),
            Position::PausedAt(sequence) => sequence,
        }
    }

    fn entries_up_to_bottom(&self) -> usize {
        match self.position {
            Position::Newest => self.entries.len(),
            Position::PausedAt(sequence) => (sequence + 1).saturating_sub(self.first_sequence) as usize,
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
        let bottom = self.bottom_sequence();
        shown.partition_point(|sequence| *sequence <= bottom).checked_sub(1)
    }
}
