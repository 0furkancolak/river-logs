//! Decides which entries are shown.

use crate::entry::{Level, LogEntry};

#[cfg(test)]
mod tests;

pub struct Filter {
    text: String,
    folded_text: String,
    pub min_level: Option<Level>,
}

impl Filter {
    pub fn new(text: &str, min_level: Option<Level>) -> Self {
        Self { text: text.into(), folded_text: fold_case(text), min_level }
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
        self.text.is_empty() || fold_case(&entry.to_string()).contains(&self.folded_text)
    }

    /// Steps from "all" through each level and back to "all".
    pub fn cycle_level(&mut self) {
        self.min_level = match self.min_level {
            None => Level::ALL.first().copied(),
            Some(current) => Level::ALL.into_iter().find(|level| *level > current),
        };
    }
}

/// Makes texts comparable without case. The four Turkish forms of the letter i count as one,
/// because the general rules never match `ı` with `I` or `i` with `İ`.
fn fold_case(text: &str) -> String {
    let unify_i = |character| if matches!(character, 'I' | 'ı' | 'İ') { 'i' } else { character };
    text.chars().map(unify_i).collect::<String>().to_lowercase()
}
