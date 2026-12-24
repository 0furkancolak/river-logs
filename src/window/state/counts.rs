//! How many of the lines in memory belong to each level and source.

use crate::entry::{Level, LogEntry, SourceId};

pub struct Counts {
    by_level: [usize; Level::ALL.len()],
    by_source: Vec<usize>,
}

impl Counts {
    pub fn new(sources: usize) -> Self {
        Self { by_level: [0; Level::ALL.len()], by_source: vec![0; sources] }
    }

    pub fn add(&mut self, entry: &LogEntry) {
        self.by_source[entry.source] += 1;
        if let Some(level) = entry.level {
            self.by_level[level as usize] += 1;
        }
    }

    pub fn remove(&mut self, entry: &LogEntry) {
        self.by_source[entry.source] -= 1;
        if let Some(level) = entry.level {
            self.by_level[level as usize] -= 1;
        }
    }

    pub fn total(&self) -> usize {
        self.by_source.iter().sum()
    }

    pub fn of_level(&self, level: Level) -> usize {
        self.by_level[level as usize]
    }

    pub fn of_source(&self, source: SourceId) -> usize {
        self.by_source[source]
    }
}
