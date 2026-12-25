//! The two pictures of all shown records at once: the histogram and the map of errors.

use crate::entry::Level;
use crate::entry::timestamp::{HOUR, MINUTE, Millis};
use crate::store::LogStore;
use crate::timeline::Timeline;

#[cfg(test)]
mod tests;

/// The map has this many places, however many records there are.
pub const MAP_PLACES: usize = 240;

/// How much of the newest time the histogram covers.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Span {
    #[default]
    All,
    Hour,
    QuarterHour,
    Minutes,
}

impl Span {
    pub const ALL: [Self; 4] = [Self::All, Self::Hour, Self::QuarterHour, Self::Minutes];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Hour => "1 h",
            Self::QuarterHour => "15 min",
            Self::Minutes => "3 min",
        }
    }

    fn length(self) -> Option<Millis> {
        match self {
            Self::All => None,
            Self::Hour => Some(HOUR),
            Self::QuarterHour => Some(15 * MINUTE),
            Self::Minutes => Some(3 * MINUTE),
        }
    }
}

/// What a place on the map stands for. The later ones win when several fall together.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub enum MapMark {
    Error,
    Bookmark,
}

#[derive(Default)]
pub struct Overview {
    pub timeline: Option<Timeline>,
    pub map: Vec<Option<MapMark>>,
}

impl Overview {
    pub fn build(store: &LogStore, max_bars: usize, span: Span) -> Self {
        Self { timeline: Timeline::build(store.severities(), max_bars, span.length()), map: build_map(store) }
    }
}

fn build_map(store: &LogStore) -> Vec<Option<MapMark>> {
    let mut map = vec![None; MAP_PLACES];
    let count = store.shown_len();
    for index in 0..count {
        let Some(mark) = mark_of(store, index) else {
            continue;
        };
        let place = &mut map[index * MAP_PLACES / count];
        if place.is_none_or(|known| known < mark) {
            *place = Some(mark);
        }
    }
    map
}

fn mark_of(store: &LogStore, index: usize) -> Option<MapMark> {
    let sequence = store.shown_position(index)?.sequence;
    if store.is_bookmarked(sequence) {
        return Some(MapMark::Bookmark);
    }
    let is_error = store.get(sequence)?.level.is_some_and(|level| level >= Level::Error);
    is_error.then_some(MapMark::Error)
}
