//! Applies another filter to the kept records. The slow part can run in another thread.

use std::collections::VecDeque;
use std::sync::Arc;

use super::{LogStore, Order, Position, PositionList, Sequence};
use crate::entry::LogEntry;
use crate::filter::{Filter, Verdict};

/// A filter that is about to be applied to the records of one moment.
pub struct Refilter {
    filter: Filter,
    order: Order,
    entries: VecDeque<Arc<LogEntry>>,
    first_sequence: Sequence,
}

pub struct Refiltered {
    filter: Filter,
    order: Order,
    shown: PositionList,
    outside_range: PositionList,
    end_sequence: Sequence,
}

impl LogStore {
    pub fn set_filter(&mut self, filter: Filter) {
        let result = self.prepare(filter).run();
        self.apply(result);
    }

    /// Splits [`Self::set_filter`], so that the slow part can run in another thread.
    pub fn prepare(&mut self, filter: Filter) -> Refilter {
        self.joined_since_prepare.clear();
        Refilter {
            filter,
            order: self.order,
            entries: self.entries.clone(),
            first_sequence: self.first_sequence,
        }
    }

    /// Takes over a finished result. Records may have come and gone since it was prepared.
    pub fn apply(&mut self, result: Refiltered) {
        self.filter = result.filter;
        self.shown = result.shown;
        self.outside_range = result.outside_range;
        let first_kept = self.first_sequence;
        self.shown.retain(|position| position.sequence >= first_kept);
        self.outside_range.retain(|position| position.sequence >= first_kept);
        if result.order != self.order {
            self.set_order(self.order);
        }
        let arrived = result.end_sequence.max(first_kept);
        for sequence in std::mem::take(&mut self.joined_since_prepare).range(..arrived) {
            self.hide(*sequence);
            self.show(*sequence);
        }
        for sequence in arrived..self.end_sequence() {
            self.show(sequence);
        }
        self.recount_new_lines();
    }
}

impl Refilter {
    pub fn run(self) -> Refiltered {
        let (mut shown, mut outside_range) = (Vec::new(), Vec::new());
        for (entry, sequence) in self.entries.iter().zip(self.first_sequence..) {
            let position = Position::new(self.order, entry.moment, sequence);
            match self.filter.judge(entry) {
                Verdict::Shown => shown.push(position),
                Verdict::OutsideRange => outside_range.push(position),
                Verdict::Hidden => {}
            }
        }
        Refiltered {
            end_sequence: self.first_sequence + self.entries.len() as Sequence,
            filter: self.filter,
            order: self.order,
            shown: shown.into_iter().collect(),
            outside_range: outside_range.into_iter().collect(),
        }
    }
}
