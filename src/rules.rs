//! What the user wants to be marked in the log, or to be told about.

use std::ops::Range;
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::entry::LogEntry;
use crate::filter::Filter;
use crate::pattern::{Pattern, Syntax};

#[cfg(test)]
mod tests;

/// Lines from before the start also arrive then, and nobody has to be told about them.
const QUIET_AT_START: Duration = Duration::from_secs(2);
/// At most one signal in this time. Further lines are still counted.
const SIGNAL_INTERVAL: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum MarkColor {
    Magenta,
    Cyan,
    Green,
    Yellow,
    Blue,
    Red,
}

impl MarkColor {
    /// Rules without a color take turns.
    const ROTATION: [Self; 5] = [Self::Magenta, Self::Cyan, Self::Green, Self::Blue, Self::Red];

    fn nth(index: usize) -> Self {
        Self::ROTATION[index % Self::ROTATION.len()]
    }
}

/// A rule as it was written.
#[derive(Clone, Debug, PartialEq)]
pub struct RuleSpec {
    pub pattern: String,
    pub syntax: Syntax,
    pub color: Option<MarkColor>,
}

fn compile(spec: &RuleSpec) -> Result<Pattern, String> {
    Pattern::compile(&spec.pattern, spec.syntax)?.ok_or_else(|| "a rule has an empty pattern".into())
}

/// Why a part of a text is marked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark {
    Search,
    Rule(MarkColor),
}

#[derive(Clone, Default)]
pub struct Highlighter(Vec<(Pattern, MarkColor)>);

impl Highlighter {
    pub fn compile(specs: &[RuleSpec]) -> Result<Self, String> {
        let with_color = |(index, spec): (usize, &RuleSpec)| {
            Ok((compile(spec)?, spec.color.unwrap_or_else(|| MarkColor::nth(index))))
        };
        specs.iter().enumerate().map(with_color).collect::<Result<_, _>>().map(Self)
    }

    #[cfg(feature = "gui")]
    pub fn extend(&mut self, more: Self) {
        self.0.extend(more.0);
    }

    /// The marks of `text` from left to right. Where some overlap, the search and then the first
    /// rule win.
    pub fn marks_in(&self, filter: &Filter, text: &str) -> Vec<(Range<usize>, Mark)> {
        let mut marks: Vec<_> =
            filter.matches_in(text).into_iter().map(|range| (range, Mark::Search)).collect();
        for (pattern, color) in &self.0 {
            for range in pattern.find_all(text) {
                let is_free =
                    marks.iter().all(|(used, _)| range.end <= used.start || used.end <= range.start);
                if is_free {
                    marks.push((range, Mark::Rule(*color)));
                }
            }
        }
        marks.sort_by_key(|(range, _)| range.start);
        marks
    }
}

/// Watches arriving lines for patterns.
pub struct AlertWatch {
    patterns: Vec<Pattern>,
    started: Instant,
    last_signal: Option<Instant>,
}

/// What to do about a line that matched.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Alert {
    Signal,
    /// The last signal was only a moment ago.
    Count,
}

impl AlertWatch {
    pub fn compile(specs: &[RuleSpec]) -> Result<Self, String> {
        let patterns = specs.iter().map(compile).collect::<Result<_, _>>()?;
        Ok(Self { patterns, started: Instant::now(), last_signal: None })
    }

    /// Also starts anew, because the lines that new sources already have are not news.
    #[cfg(feature = "gui")]
    pub fn extend(&mut self, more: Self) {
        self.patterns.extend(more.patterns);
        self.started = more.started;
    }

    #[cfg(all(test, feature = "gui"))]
    pub fn started_long_ago(mut self) -> Self {
        self.started -= QUIET_AT_START;
        self
    }

    pub fn check(&mut self, entry: &LogEntry) -> Option<Alert> {
        self.check_at(entry, Instant::now())
    }

    fn check_at(&mut self, entry: &LogEntry, now: Instant) -> Option<Alert> {
        let is_quiet = self.patterns.is_empty() || now.duration_since(self.started) < QUIET_AT_START;
        if is_quiet || entry.is_notice() {
            return None;
        }
        let text = entry.to_string();
        if !self.patterns.iter().any(|pattern| pattern.matches(&text)) {
            return None;
        }
        if self.last_signal.is_some_and(|last| now.duration_since(last) < SIGNAL_INTERVAL) {
            return Some(Alert::Count);
        }
        self.last_signal = Some(now);
        Some(Alert::Signal)
    }
}
