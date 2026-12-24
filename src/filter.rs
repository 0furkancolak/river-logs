//! Decides which entries are shown.

use std::collections::BTreeSet;

use regex::{Regex, RegexBuilder};

use crate::entry::{Level, LogEntry, SourceId};

#[cfg(test)]
mod tests;

/// Memory limit for one compiled expression.
const MAX_REGEX_BYTES: usize = 4 * 1024 * 1024;

/// What the user asked for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FilterSpec {
    /// Only lines that match this are shown, unless it is empty.
    pub include: String,
    /// Lines that match this are hidden, unless it is empty.
    pub exclude: String,
    pub syntax: Syntax,
    pub scope: Scope,
    pub min_level: Option<Level>,
    pub hidden_sources: BTreeSet<SourceId>,
}

/// How the two patterns are read.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Syntax {
    #[default]
    Text,
    Regex,
}

impl Syntax {
    pub fn toggled(self) -> Self {
        match self {
            Self::Text => Self::Regex,
            Self::Regex => Self::Text,
        }
    }
}

/// Where the two patterns are searched.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Scope {
    /// The line as it is shown.
    #[default]
    Line,
    /// Also every field of a JSON line, as `name=value`.
    AllFields,
}

impl Scope {
    pub fn toggled(self) -> Self {
        match self {
            Self::Line => Self::AllFields,
            Self::AllFields => Self::Line,
        }
    }
}

impl FilterSpec {
    /// Steps the level from "all" through each level and back to "all".
    pub fn cycle_level(&mut self) {
        self.min_level = match self.min_level {
            None => Level::ALL.first().copied(),
            Some(current) => Level::ALL.into_iter().find(|level| *level > current),
        };
    }
}

/// A checked [`FilterSpec`].
#[derive(Clone)]
pub struct Filter {
    spec: FilterSpec,
    include: Option<Pattern>,
    exclude: Option<Pattern>,
}

impl Filter {
    /// Fails with a short reason when a pattern is not a valid regular expression.
    pub fn compile(spec: FilterSpec) -> Result<Self, String> {
        let include = Pattern::compile(&spec.include, spec.syntax)?;
        let exclude = Pattern::compile(&spec.exclude, spec.syntax)?;
        Ok(Self { spec, include, exclude })
    }

    pub fn spec(&self) -> &FilterSpec {
        &self.spec
    }

    pub fn accepts(&self, entry: &LogEntry) -> bool {
        if self.spec.hidden_sources.contains(&entry.source) {
            return false;
        }
        // Other conditions do not apply to notices, so they cannot hide that a source is gone.
        entry.is_notice() || (self.accepts_level(entry.level) && self.accepts_text(entry))
    }

    /// Where the wanted pattern is found in `text`, to mark it. Only the window does that.
    #[cfg(feature = "gui")]
    pub fn matches_in(&self, text: &str) -> Vec<std::ops::Range<usize>> {
        self.include.as_ref().map_or_else(Vec::new, |pattern| pattern.find_all(text))
    }

    /// An active level filter hides lines without a known level.
    fn accepts_level(&self, level: Option<Level>) -> bool {
        self.spec.min_level.is_none_or(|lowest| level.is_some_and(|level| level >= lowest))
    }

    fn accepts_text(&self, entry: &LogEntry) -> bool {
        if self.include.is_none() && self.exclude.is_none() {
            return true;
        }
        let texts = self.searched_texts(entry);
        let is_found = |pattern: &Pattern| texts.iter().any(|text| pattern.matches(text));
        self.include.as_ref().is_none_or(is_found) && !self.exclude.as_ref().is_some_and(is_found)
    }

    fn searched_texts(&self, entry: &LogEntry) -> Vec<String> {
        let mut texts = vec![entry.to_string()];
        if self.spec.scope == Scope::AllFields {
            texts.extend(entry.fields.iter().map(|field| format!("{}={}", field.name, field.value)));
        }
        texts
    }
}

#[derive(Clone)]
enum Pattern {
    /// Text after [`fold_case`].
    Folded(String),
    Regex(Regex),
}

impl Pattern {
    fn compile(text: &str, syntax: Syntax) -> Result<Option<Self>, String> {
        if text.is_empty() {
            return Ok(None);
        }
        match syntax {
            Syntax::Text => Ok(Some(Self::Folded(fold_case(text)))),
            Syntax::Regex => RegexBuilder::new(text)
                .case_insensitive(true)
                .size_limit(MAX_REGEX_BYTES)
                .build()
                .map(|regex| Some(Self::Regex(regex)))
                .map_err(|error| format!("bad regular expression {text:?}: {}", short_reason(&error))),
        }
    }

    fn matches(&self, text: &str) -> bool {
        match self {
            Self::Folded(pattern) => fold_case(text).contains(pattern),
            Self::Regex(regex) => regex.is_match(text),
        }
    }
}

#[cfg(feature = "gui")]
impl Pattern {
    fn find_all(&self, text: &str) -> Vec<std::ops::Range<usize>> {
        match self {
            Self::Folded(pattern) => find_folded(text, pattern),
            Self::Regex(regex) => {
                regex.find_iter(text).map(|found| found.range()).filter(|range| !range.is_empty()).collect()
            }
        }
    }
}

/// Folding can change the length of a character, so the ranges are traced back to `text`.
#[cfg(feature = "gui")]
fn find_folded(text: &str, pattern: &str) -> Vec<std::ops::Range<usize>> {
    let mut folded = String::new();
    // The original character of every byte of `folded`.
    let mut origins = Vec::new();
    for (start, character) in text.char_indices() {
        let original = &text[start..start + character.len_utf8()];
        folded.push_str(&fold_case(original));
        origins.resize(folded.len(), start..start + original.len());
    }
    let found = folded.match_indices(pattern);
    found.map(|(start, part)| origins[start].start..origins[start + part.len() - 1].end).collect()
}

/// The library explains errors with a drawing over several lines. The last one says what is wrong.
fn short_reason(error: &regex::Error) -> String {
    let text = error.to_string();
    let last_line = text.lines().last().unwrap_or_default();
    last_line.trim_start_matches("error: ").to_string()
}

/// Makes texts comparable without case. The four Turkish forms of the letter i count as one,
/// because the general rules never match `ı` with `I` or `i` with `İ`.
fn fold_case(text: &str) -> String {
    let unify_i = |character| if matches!(character, 'I' | 'ı' | 'İ') { 'i' } else { character };
    text.chars().map(unify_i).collect::<String>().to_lowercase()
}
