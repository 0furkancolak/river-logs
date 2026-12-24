//! The kept lines and which of them the filter shows. Shared by the screen and the window.

use std::collections::VecDeque;
use std::sync::Arc;

use crate::entry::LogEntry;
use crate::filter::Filter;

#[cfg(test)]
mod tests;

/// Counts every line ever received, so it still names the same line after old ones are dropped.
pub type Sequence = u64;

pub struct LogStore {
    entries: VecDeque<Arc<LogEntry>>,
    first_sequence: Sequence,
    max_lines: usize,
    filter: Filter,
    /// The kept lines that pass the filter, oldest first.
    shown: VecDeque<Sequence>,
    new_lines: Option<NewLines>,
}

/// Counts what arrives while the user looks at older lines.
struct NewLines {
    since: Sequence,
    count: usize,
}

impl LogStore {
    pub fn new(filter: Filter, max_lines: usize) -> Self {
        Self {
            entries: VecDeque::new(),
            first_sequence: 0,
            max_lines,
            filter,
            shown: VecDeque::new(),
            new_lines: None,
        }
    }

    /// Adds a line and returns the one that had to make room for it.
    pub fn push(&mut self, entry: LogEntry) -> Option<Arc<LogEntry>> {
        let is_full = self.entries.len() == self.max_lines;
        let dropped = if is_full { self.drop_oldest() } else { None };
        if self.filter.accepts(&entry) {
            self.shown.push_back(self.end_sequence());
            if let Some(new_lines) = &mut self.new_lines {
                new_lines.count += 1;
            }
        }
        self.entries.push_back(Arc::new(entry));
        dropped
    }

    fn drop_oldest(&mut self) -> Option<Arc<LogEntry>> {
        if self.shown.front() == Some(&self.first_sequence) {
            self.shown.pop_front();
        }
        self.first_sequence += 1;
        self.entries.pop_front()
    }

    pub fn filter(&self) -> &Filter {
        &self.filter
    }

    pub fn set_filter(&mut self, filter: Filter) {
        let result = self.prepare(filter).run();
        self.apply(result);
    }

    /// Splits [`Self::set_filter`], so that the slow part can run in another thread.
    pub fn prepare(&self, filter: Filter) -> Refilter {
        Refilter { filter, entries: self.entries.clone(), first_sequence: self.first_sequence }
    }

    /// Takes over a finished result. Lines may have come and gone since it was prepared.
    pub fn apply(&mut self, result: Refiltered) {
        self.filter = result.filter;
        self.shown = result.shown;
        let dropped = self.shown.partition_point(|sequence| *sequence < self.first_sequence);
        self.shown.drain(..dropped);
        let arrived = result.end_sequence.max(self.first_sequence);
        for sequence in arrived..self.end_sequence() {
            if self.get(sequence).is_some_and(|entry| self.filter.accepts(entry)) {
                self.shown.push_back(sequence);
            }
        }
        self.recount_new_lines();
    }

    pub fn shown_len(&self) -> usize {
        self.shown.len()
    }

    pub fn shown_sequence(&self, index: usize) -> Option<Sequence> {
        self.shown.get(index).copied()
    }

    pub fn shown_entry(&self, index: usize) -> Option<&Arc<LogEntry>> {
        self.get(self.shown_sequence(index)?)
    }

    /// How many shown lines come before `end`.
    pub fn shown_before(&self, end: Sequence) -> usize {
        self.shown.partition_point(|sequence| *sequence < end)
    }

    pub fn get(&self, sequence: Sequence) -> Option<&Arc<LogEntry>> {
        let index = sequence.checked_sub(self.first_sequence)?;
        self.entries.get(usize::try_from(index).ok()?)
    }

    /// The sequence that the next line will get.
    pub fn end_sequence(&self) -> Sequence {
        self.first_sequence + self.entries.len() as Sequence
    }

    /// Whether the start of the log is no longer in memory.
    pub fn has_dropped_lines(&self) -> bool {
        self.first_sequence > 0
    }

    /// Starts counting new lines, unless they are counted already.
    pub fn count_new_lines(&mut self) {
        let since = self.end_sequence();
        self.new_lines.get_or_insert(NewLines { since, count: 0 });
    }

    pub fn stop_counting(&mut self) {
        self.new_lines = None;
    }

    /// Lines that arrived since counting started and pass the filter.
    pub fn new_lines(&self) -> usize {
        self.new_lines.as_ref().map_or(0, |new_lines| new_lines.count)
    }

    /// A changed filter shows other lines. Only those still in memory can be counted again.
    fn recount_new_lines(&mut self) {
        let Some(since) = self.new_lines.as_ref().map(|new_lines| new_lines.since) else {
            return;
        };
        let count = self.shown_len() - self.shown_before(since);
        self.new_lines = Some(NewLines { since, count });
    }
}

/// A filter that is about to be applied to the lines of one moment.
pub struct Refilter {
    filter: Filter,
    entries: VecDeque<Arc<LogEntry>>,
    first_sequence: Sequence,
}

pub struct Refiltered {
    filter: Filter,
    shown: VecDeque<Sequence>,
    end_sequence: Sequence,
}

impl Refilter {
    pub fn run(self) -> Refiltered {
        let end_sequence = self.first_sequence + self.entries.len() as Sequence;
        let numbered = self.entries.iter().zip(self.first_sequence..);
        let accepted = numbered.filter(|(entry, _)| self.filter.accepts(entry));
        let shown = accepted.map(|(_, sequence)| sequence).collect();
        Refiltered { filter: self.filter, shown, end_sequence }
    }
}
