//! How many of the records in memory belong to each level and source.

use crate::entry::{Level, SourceId};

pub struct Counts {
    by_level: [usize; Level::ALL.len()],
    by_source: Vec<usize>,
}

impl Counts {
    pub fn new(sources: usize) -> Self {
        Self { by_level: [0; Level::ALL.len()], by_source: vec![0; sources] }
    }

    pub fn add_source(&mut self) {
        self.by_source.push(0);
    }

    pub fn add(&mut self, source: SourceId, level: Option<Level>) {
        self.by_source[source] += 1;
        if let Some(level) = level {
            self.by_level[level as usize] += 1;
        }
    }

    pub fn remove(&mut self, source: SourceId, level: Option<Level>) {
        self.by_source[source] -= 1;
        if let Some(level) = level {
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
