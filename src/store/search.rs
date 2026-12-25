//! Finds the next record of a kind among the shown ones.

use super::{LogStore, Position};
use crate::entry::Level;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Direction {
    Older,
    Newer,
}

/// What can be jumped to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    Error,
    Match,
    Bookmark,
}

impl LogStore {
    /// The index of the closest target. Without a start the search begins at the newest record.
    pub fn find_shown(&self, target: Target, from: Option<Position>, direction: Direction) -> Option<usize> {
        let is_target = |index: &usize| {
            self.shown_position(*index).is_some_and(|position| self.is_target(position, target))
        };
        match (from, direction) {
            (None, _) => (0..self.shown_len()).rev().find(is_target),
            (Some(from), Direction::Older) => (0..self.shown_before(from)).rev().find(is_target),
            (Some(from), Direction::Newer) => (self.shown_through(from)..self.shown_len()).find(is_target),
        }
    }

    fn is_target(&self, position: Position, target: Target) -> bool {
        self.get(position.sequence).is_some_and(|entry| match target {
            Target::Error => entry.level.is_some_and(|level| level >= Level::Error),
            Target::Match => self.filter.is_match(entry),
            Target::Bookmark => self.is_bookmarked(position.sequence),
        })
    }
}
