//! The rows of the list. All have the same height, so opened details take several of them.

use super::WindowState;
use crate::store::Position;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Row {
    /// The shown record with this index.
    Entry(usize),
    /// One line of the details below their record.
    Detail(usize),
}

/// A row that is found again after the rows around it changed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    record: Position,
    rows_below_record: usize,
}

impl WindowState {
    pub fn row_count(&self) -> usize {
        self.store.shown_len() + self.open_index().map_or(0, |_| self.detail_lines.len())
    }

    pub fn row(&self, number: usize) -> Row {
        let details = self.detail_lines.len();
        match self.open_index() {
            Some(open) if number > open + details => Row::Entry(number - details),
            Some(open) if number > open => Row::Detail(number - open - 1),
            _ => Row::Entry(number),
        }
    }

    /// The row of the shown record with this index.
    pub fn row_of(&self, index: usize) -> usize {
        let is_below_details = self.open_index().is_some_and(|open| index > open);
        if is_below_details { index + self.detail_lines.len() } else { index }
    }

    pub fn anchor_at(&self, row: usize) -> Option<Anchor> {
        let (index, rows_below_record) = match self.row(row) {
            Row::Entry(index) => (index, 0),
            Row::Detail(number) => (self.open_index()?, number + 1),
        };
        Some(Anchor { record: self.store.shown_position(index)?, rows_below_record })
    }

    /// The row of the anchor, or where it would be if its record is not shown any more.
    pub fn row_of_anchor(&self, anchor: Anchor) -> usize {
        let index = self.store.shown_before(anchor.record);
        let is_open = self.open_index() == Some(index);
        let below = if is_open { anchor.rows_below_record.min(self.detail_lines.len()) } else { 0 };
        self.row_of(index) + below
    }

    /// The index of the record with open details, while the filter shows it.
    fn open_index(&self) -> Option<usize> {
        let head = self.selection.filter(|_| self.shows_details)?.head;
        let index = self.store.shown_before(head);
        (self.store.shown_position(index) == Some(head)).then_some(index)
    }
}
