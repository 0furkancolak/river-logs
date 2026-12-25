//! The order of the shown records.

use std::collections::VecDeque;

use crate::entry::timestamp::Millis;

/// Counts every record ever received, so it still names the same one after old ones are dropped.
pub type Sequence = u64;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Order {
    #[default]
    Arrival,
    Time,
}

impl Order {
    pub fn toggled(self) -> Self {
        match self {
            Self::Arrival => Self::Time,
            Self::Time => Self::Arrival,
        }
    }
}

/// The place of one record among all others.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position {
    /// Compared first. Always 0 in the order of arrival.
    moment: Millis,
    pub sequence: Sequence,
}

impl Position {
    pub fn new(order: Order, moment: Millis, sequence: Sequence) -> Self {
        match order {
            Order::Arrival => Self { moment: 0, sequence },
            Order::Time => Self { moment, sequence },
        }
    }
}

/// Sorted positions. Changes near both ends are cheap.
#[derive(Default)]
pub struct PositionList(VecDeque<Position>);

impl PositionList {
    pub fn insert(&mut self, position: Position) {
        if self.last().is_none_or(|last| last < position) {
            self.0.push_back(position);
        } else {
            self.0.insert(self.count_before(position), position);
        }
    }

    pub fn remove(&mut self, position: Position) {
        if let Ok(index) = self.0.binary_search(&position) {
            self.0.remove(index);
        }
    }

    pub fn retain(&mut self, is_wanted: impl Fn(&Position) -> bool) {
        self.0.retain(is_wanted);
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn get(&self, index: usize) -> Option<Position> {
        self.0.get(index).copied()
    }

    pub fn last(&self) -> Option<Position> {
        self.0.back().copied()
    }

    pub fn iter(&self) -> impl Iterator<Item = Position> + Clone {
        self.0.iter().copied()
    }

    pub fn count_before(&self, end: Position) -> usize {
        self.0.partition_point(|position| *position < end)
    }

    pub fn count_through(&self, end: Position) -> usize {
        self.0.partition_point(|position| *position <= end)
    }
}

impl FromIterator<Position> for PositionList {
    fn from_iter<I: IntoIterator<Item = Position>>(positions: I) -> Self {
        let mut positions: Vec<Position> = positions.into_iter().collect();
        positions.sort_unstable();
        Self(positions.into())
    }
}
