//! Decides which entries are shown.

use crate::entry::{Level, LogEntry};

#[cfg(test)]
mod tests;

pub struct Filter {
    text: String,
    lowercase_text: String,
    pub min_level: Option<Level>,
}

impl Filter {
    pub fn new(text: &str, min_level: Option<Level>) -> Self {
        Self { text: text.into(), lowercase_text: text.to_lowercase(), min_level }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn set_text(&mut self, text: &str) {
        *self = Self::new(text, self.min_level);
    }

    /// Notices always pass, so a filter cannot hide that a source is gone.
    pub fn accepts(&self, entry: &LogEntry) -> bool {
        entry.is_notice() || (self.accepts_level(entry.level) && self.accepts_text(entry))
    }

    /// An active level filter hides lines without a known level.
    fn accepts_level(&self, level: Option<Level>) -> bool {
        self.min_level.is_none_or(|lowest| level.is_some_and(|level| level >= lowest))
    }

    fn accepts_text(&self, entry: &LogEntry) -> bool {
        self.text.is_empty() || entry.to_string().to_lowercase().contains(&self.lowercase_text)
    }

    /// Steps from "all" through each level and back to "all".
    pub fn cycle_level(&mut self) {
        self.min_level = match self.min_level {
            None => Level::ALL.first().copied(),
            Some(current) => Level::ALL.into_iter().find(|level| *level > current),
        };
    }
}
