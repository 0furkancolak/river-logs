//! Rules about one field of JSON or `key=value` lines, as in `status=500`.

use std::fmt;

use crate::entry::LogEntry;

#[derive(Clone, Debug, PartialEq)]
pub struct FieldRule {
    pub name: String,
    pub comparison: Comparison,
    pub value: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Comparison {
    Equal,
    NotEqual,
}

impl Comparison {
    fn symbol(self) -> &'static str {
        match self {
            Self::Equal => "=",
            Self::NotEqual => "!=",
        }
    }
}

impl FieldRule {
    pub fn parse(text: &str) -> Result<Self, String> {
        let parts = text.split_once('=').map(|(name, value)| match name.strip_suffix('!') {
            Some(name) => (name, Comparison::NotEqual, value),
            None => (name, Comparison::Equal, value),
        });
        match parts {
            Some((name, comparison, value)) if !name.is_empty() => {
                Ok(Self { name: name.into(), comparison, value: value.into() })
            }
            _ => Err(format!("{text:?} is no rule for a field, use NAME=VALUE or NAME!=VALUE")),
        }
    }

    /// Whether one rule asks for exactly what the other one hides.
    pub fn contradicts(&self, other: &Self) -> bool {
        self.name == other.name && self.value == other.value && self.comparison != other.comparison
    }

    fn accepts(&self, entry: &LogEntry) -> bool {
        let is_equal = entry.field(&self.name).as_deref() == Some(self.value.as_str());
        is_equal == (self.comparison == Comparison::Equal)
    }
}

impl fmt::Display for FieldRule {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        write!(out, "{}{}{}", self.name, self.comparison.symbol(), self.value)
    }
}

/// Every rule must hold, but several wanted values of the same field are alternatives.
pub fn accept(rules: &[FieldRule], entry: &LogEntry) -> bool {
    rules.iter().all(|rule| {
        let is_alternative = |other: &&FieldRule| {
            rule.comparison == Comparison::Equal
                && other.comparison == Comparison::Equal
                && other.name == rule.name
        };
        rule.accepts(entry) || rules.iter().filter(is_alternative).any(|other| other.accepts(entry))
    })
}
