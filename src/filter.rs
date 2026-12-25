//! Decides which entries are shown.

use std::collections::BTreeSet;
use std::ops::Range;

use crate::entry::timestamp::Millis;
use crate::entry::{Level, LogEntry, SourceId};
use crate::pattern::Pattern;
pub use crate::pattern::Syntax;
use crate::similar;

mod field_rule;

#[cfg(feature = "gui")]
pub use field_rule::Comparison;
pub use field_rule::FieldRule;

#[cfg(test)]
mod tests;

/// What the user asked for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FilterSpec {
    /// The wanted text. [`Self::others`] says what happens to lines without it.
    pub include: String,
    pub others: Others,
    /// Lines that match this are hidden, unless it is empty.
    pub exclude: String,
    pub syntax: Syntax,
    pub scope: Scope,
    pub min_level: Option<Level>,
    pub hidden_sources: BTreeSet<SourceId>,
    pub fields: Vec<FieldRule>,
    /// Only records with this template are shown, see [`similar::template_of`].
    pub template: Option<String>,
    pub time_range: Option<TimeRange>,
}

/// What happens to lines that do not match the wanted pattern.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Others {
    #[default]
    Hide,
    /// They stay, and the matches among them are only marked.
    Keep,
}

impl Others {
    pub fn toggled(self) -> Self {
        match self {
            Self::Hide => Self::Keep,
            Self::Keep => Self::Hide,
        }
    }
}

/// Both ends are included.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimeRange {
    pub from: Millis,
    pub to: Millis,
}

impl TimeRange {
    pub fn contains(self, moment: Millis) -> bool {
        (self.from..=self.to).contains(&moment)
    }
}

/// Where the two patterns are searched.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Scope {
    /// The line as it is shown.
    #[default]
    Line,
    /// Also every field of a JSON or `key=value` line, as `name=value`.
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
    /// Replaces the parts of a saved filter that were chosen again.
    pub fn over(self, saved: Self) -> Self {
        let choose = |own: String, saved: String| if own.is_empty() { saved } else { own };
        let mut fields = saved.fields;
        fields.extend(self.fields);
        Self {
            include: choose(self.include, saved.include),
            exclude: choose(self.exclude, saved.exclude),
            syntax: if self.syntax == Syntax::default() { saved.syntax } else { self.syntax },
            scope: if self.scope == Scope::default() { saved.scope } else { self.scope },
            min_level: self.min_level.or(saved.min_level),
            fields,
            ..saved
        }
    }

    /// Removes every rule about the content. How patterns are read, the level and the sources stay.
    pub fn clear_content(&mut self) {
        self.include.clear();
        self.exclude.clear();
        self.fields.clear();
        self.template = None;
    }

    /// Adds a rule, or takes it back when it is already there.
    pub fn toggle_field(&mut self, rule: FieldRule) {
        match self.fields.iter().position(|known| *known == rule) {
            Some(index) => {
                self.fields.remove(index);
            }
            None => {
                self.fields.retain(|known| !known.contradicts(&rule));
                self.fields.push(rule);
            }
        }
    }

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

/// What a filter decides about one record.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    Shown,
    /// Only the time range excludes it. The timeline still counts it.
    OutsideRange,
    Hidden,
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
        self.judge(entry) == Verdict::Shown
    }

    pub fn judge(&self, entry: &LogEntry) -> Verdict {
        if self.spec.hidden_sources.contains(&entry.source) || !self.accepts_content(entry) {
            return Verdict::Hidden;
        }
        let is_in_range = self.spec.time_range.is_none_or(|range| range.contains(entry.moment));
        if is_in_range { Verdict::Shown } else { Verdict::OutsideRange }
    }

    /// Whether the wanted text is in the record.
    pub fn is_match(&self, entry: &LogEntry) -> bool {
        self.include
            .as_ref()
            .is_some_and(|include| self.searched_texts(entry).iter().any(|text| include.matches(text)))
    }

    /// Whether the unwanted text is in the record.
    pub fn is_excluded(&self, entry: &LogEntry) -> bool {
        self.exclude
            .as_ref()
            .is_some_and(|exclude| self.searched_texts(entry).iter().any(|text| exclude.matches(text)))
    }

    /// Where the wanted text is found in `text`, to mark it.
    pub fn matches_in(&self, text: &str) -> Vec<Range<usize>> {
        self.include.as_ref().map_or_else(Vec::new, |pattern| pattern.find_all(text))
    }

    /// The rules about the content do not apply to notices, so they cannot hide that a source
    /// is gone.
    fn accepts_content(&self, entry: &LogEntry) -> bool {
        entry.is_notice()
            || (self.accepts_level(entry.level)
                && field_rule::accept(&self.spec.fields, entry)
                && self.accepts_text(entry)
                && self.accepts_template(entry))
    }

    fn accepts_template(&self, entry: &LogEntry) -> bool {
        self.spec.template.as_ref().is_none_or(|wanted| similar::template_of(entry.message()) == *wanted)
    }

    /// An active level filter hides lines without a known level.
    fn accepts_level(&self, level: Option<Level>) -> bool {
        self.spec.min_level.is_none_or(|lowest| level.is_some_and(|level| level >= lowest))
    }

    fn accepts_text(&self, entry: &LogEntry) -> bool {
        let include = self.include.as_ref().filter(|_| self.spec.others == Others::Hide);
        if include.is_none() && self.exclude.is_none() {
            return true;
        }
        let texts = self.searched_texts(entry);
        let is_found = |pattern: &Pattern| texts.iter().any(|text| pattern.matches(text));
        include.is_none_or(is_found) && !self.exclude.as_ref().is_some_and(is_found)
    }

    fn searched_texts(&self, entry: &LogEntry) -> Vec<String> {
        let mut texts = vec![entry.to_string()];
        texts.extend(entry.more.iter().cloned());
        if self.spec.scope == Scope::AllFields {
            texts.extend(entry.fields().iter().map(|field| format!("{}={}", field.name, field.value)));
        }
        texts
    }
}
