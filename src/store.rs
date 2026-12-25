//! The kept records and which of them the filter shows. Shared by the screen and the window.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use crate::entry::timestamp::{self, Millis};
use crate::entry::{Joining, LogEntry, SourceId};
use crate::filter::{Filter, Verdict};
use crate::timeline::Severity;

mod clock;
mod position;
mod refilter;
mod search;
#[cfg(test)]
mod tests;

use clock::Clocks;
use position::PositionList;
pub use position::{Order, Position, Sequence};
pub use search::{Direction, Target};

pub struct LogStore {
    entries: VecDeque<Arc<LogEntry>>,
    first_sequence: Sequence,
    max_lines: usize,
    filter: Filter,
    order: Order,
    joining: Joining,
    /// The kept records that pass the filter.
    shown: PositionList,
    /// Those that would pass it without the time range.
    outside_range: PositionList,
    latest_of_source: BTreeMap<SourceId, Sequence>,
    clocks: Clocks,
    /// Records that got more lines since the last [`Self::prepare`].
    joined_since_prepare: BTreeSet<Sequence>,
    bookmarks: BTreeSet<Sequence>,
    new_lines: Option<NewLines>,
}

/// Counts what arrives while the user looks at older records.
struct NewLines {
    since: Sequence,
    count: usize,
}

#[derive(Debug, PartialEq)]
pub enum Pushed {
    /// The line became part of an earlier record.
    Joined { record: Sequence },
    /// A new record, and the one that had to make room for it.
    Added { dropped: Option<Arc<LogEntry>> },
}

impl LogStore {
    pub fn new(filter: Filter, max_lines: usize) -> Self {
        Self {
            entries: VecDeque::new(),
            first_sequence: 0,
            max_lines,
            filter,
            order: Order::Arrival,
            joining: Joining::Records,
            shown: PositionList::default(),
            outside_range: PositionList::default(),
            latest_of_source: BTreeMap::new(),
            clocks: Clocks::default(),
            joined_since_prepare: BTreeSet::new(),
            bookmarks: BTreeSet::new(),
            new_lines: None,
        }
    }

    pub fn set_joining(&mut self, joining: Joining) {
        self.joining = joining;
    }

    pub fn push(&mut self, entry: LogEntry) -> Pushed {
        self.push_at(entry, timestamp::now())
    }

    fn push_at(&mut self, mut entry: LogEntry, received: Millis) -> Pushed {
        if let Some(sequence) = self.record_continued_by(&entry) {
            self.join(sequence, entry);
            return Pushed::Joined { record: sequence };
        }
        entry.moment = self.clocks.moment_of(&entry, received);
        let is_full = self.entries.len() == self.max_lines;
        let dropped = if is_full { self.drop_oldest() } else { None };
        let sequence = self.end_sequence();
        self.latest_of_source.insert(entry.source, sequence);
        self.entries.push_back(Arc::new(entry));
        if self.show(sequence) == Some(Verdict::Shown)
            && let Some(new_lines) = &mut self.new_lines
        {
            new_lines.count += 1;
        }
        Pushed::Added { dropped }
    }

    fn record_continued_by(&self, line: &LogEntry) -> Option<Sequence> {
        let sequence = *self.latest_of_source.get(&line.source)?;
        let record = self.get(sequence)?;
        (self.joining == Joining::Records && line.continues(record)).then_some(sequence)
    }

    fn join(&mut self, sequence: Sequence, line: LogEntry) {
        if let Some(record) = self.index_of(sequence).and_then(|index| self.entries.get_mut(index)) {
            Arc::make_mut(record).join(line);
        }
        self.joined_since_prepare.insert(sequence);
        // The new line can contain what the filter looks for, or what it hides.
        self.hide(sequence);
        self.show(sequence);
    }

    fn drop_oldest(&mut self) -> Option<Arc<LogEntry>> {
        self.hide(self.first_sequence);
        self.bookmarks.remove(&self.first_sequence);
        self.first_sequence += 1;
        self.entries.pop_front()
    }

    /// Puts a record into the list where the filter wants it.
    fn show(&mut self, sequence: Sequence) -> Option<Verdict> {
        let position = self.position_of(sequence)?;
        let verdict = self.filter.judge(self.get(sequence)?);
        match verdict {
            Verdict::Shown => self.shown.insert(position),
            Verdict::OutsideRange => self.outside_range.insert(position),
            Verdict::Hidden => {}
        }
        Some(verdict)
    }

    fn hide(&mut self, sequence: Sequence) {
        if let Some(position) = self.position_of(sequence) {
            self.shown.remove(position);
            self.outside_range.remove(position);
        }
    }

    pub fn filter(&self) -> &Filter {
        &self.filter
    }

    pub fn order(&self) -> Order {
        self.order
    }

    /// Positions taken before are out of date afterwards, see [`Self::reposition`].
    pub fn set_order(&mut self, order: Order) {
        self.order = order;
        let sort_again = |list: &PositionList| {
            list.iter().filter_map(|position| self.position_of(position.sequence)).collect()
        };
        (self.shown, self.outside_range) = (sort_again(&self.shown), sort_again(&self.outside_range));
    }

    pub fn shown_len(&self) -> usize {
        self.shown.len()
    }

    pub fn shown_position(&self, index: usize) -> Option<Position> {
        self.shown.get(index)
    }

    #[cfg(any(feature = "gui", test))]
    pub fn shown_entry(&self, index: usize) -> Option<&Arc<LogEntry>> {
        self.get(self.shown_position(index)?.sequence)
    }

    pub fn shown_entries(&self) -> impl Iterator<Item = &Arc<LogEntry>> {
        self.shown.iter().filter_map(|position| self.get(position.sequence))
    }

    /// How many shown records come before `end`.
    pub fn shown_before(&self, end: Position) -> usize {
        self.shown.count_before(end)
    }

    /// The same, with `end` itself.
    pub fn shown_through(&self, end: Position) -> usize {
        self.shown.count_through(end)
    }

    /// Everything the timeline counts: the shown records and those outside the time range.
    pub fn severities(&self) -> impl Iterator<Item = (Millis, Severity)> + Clone {
        let positions = self.shown.iter().chain(self.outside_range.iter());
        let entries = positions.filter_map(|position| self.get(position.sequence));
        entries.map(|entry| (entry.moment, Severity::of(entry.level)))
    }

    pub fn get(&self, sequence: Sequence) -> Option<&Arc<LogEntry>> {
        self.entries.get(self.index_of(sequence)?)
    }

    fn index_of(&self, sequence: Sequence) -> Option<usize> {
        usize::try_from(sequence.checked_sub(self.first_sequence)?).ok()
    }

    pub fn position_of(&self, sequence: Sequence) -> Option<Position> {
        let entry = self.get(sequence)?;
        Some(Position::new(self.order, entry.moment, sequence))
    }

    /// Brings a position up to date after the order changed. A dropped record keeps its old one.
    pub fn reposition(&self, position: Position) -> Position {
        self.position_of(position.sequence).unwrap_or(position)
    }

    /// The position after which only new records come.
    pub fn newest_position(&self) -> Option<Position> {
        let latest = self.end_sequence().checked_sub(1).and_then(|sequence| self.position_of(sequence));
        latest.max(self.shown.last())
    }

    /// The sequence that the next record will get.
    pub fn end_sequence(&self) -> Sequence {
        self.first_sequence + self.entries.len() as Sequence
    }

    /// Whether the start of the log is no longer in memory.
    pub fn has_dropped_lines(&self) -> bool {
        self.first_sequence > 0
    }

    pub fn is_bookmarked(&self, sequence: Sequence) -> bool {
        self.bookmarks.contains(&sequence)
    }

    pub fn toggle_bookmark(&mut self, sequence: Sequence) {
        if !self.bookmarks.remove(&sequence) && self.get(sequence).is_some() {
            self.bookmarks.insert(sequence);
        }
    }

    pub fn bookmark_count(&self) -> usize {
        self.bookmarks.len()
    }

    /// Starts counting new records, unless they are counted already.
    pub fn count_new_lines(&mut self) {
        let since = self.end_sequence();
        self.new_lines.get_or_insert(NewLines { since, count: 0 });
    }

    pub fn stop_counting(&mut self) {
        self.new_lines = None;
    }

    /// Records that arrived since counting started and pass the filter.
    pub fn new_lines(&self) -> usize {
        self.new_lines.as_ref().map_or(0, |new_lines| new_lines.count)
    }

    /// A changed filter shows other records. Only those still in memory can be counted again.
    fn recount_new_lines(&mut self) {
        if let Some(since) = self.new_lines.as_ref().map(|new_lines| new_lines.since) {
            let count = self.shown.iter().filter(|position| position.sequence >= since).count();
            self.new_lines = Some(NewLines { since, count });
        }
    }
}
