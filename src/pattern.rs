//! A text or a regular expression that is searched in log lines.

use std::ops::Range;

use regex::{Regex, RegexBuilder};

/// Memory limit for one compiled expression.
const MAX_REGEX_BYTES: usize = 4 * 1024 * 1024;

/// How a pattern is read.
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

/// A checked text or expression.
#[derive(Clone)]
pub enum Pattern {
    /// Text after [`fold_case`].
    Folded(String),
    Regex(Regex),
}

impl Pattern {
    /// Returns `None` for an empty text, which looks for nothing.
    pub fn compile(text: &str, syntax: Syntax) -> Result<Option<Self>, String> {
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

    pub fn matches(&self, text: &str) -> bool {
        match self {
            Self::Folded(pattern) => fold_case(text).contains(pattern),
            Self::Regex(regex) => regex.is_match(text),
        }
    }

    /// Where the pattern is found, to mark it.
    pub fn find_all(&self, text: &str) -> Vec<Range<usize>> {
        match self {
            Self::Folded(pattern) => find_folded(text, pattern),
            Self::Regex(regex) => {
                regex.find_iter(text).map(|found| found.range()).filter(|range| !range.is_empty()).collect()
            }
        }
    }
}

/// Folding can change the length of a character, so the ranges are traced back to `text`.
fn find_folded(text: &str, pattern: &str) -> Vec<Range<usize>> {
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
