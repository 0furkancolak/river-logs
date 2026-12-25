//! One log line after it was recognised and cleaned.

use std::fmt;

mod json;
mod level;
mod record;
#[cfg(test)]
mod tests;
pub mod timestamp;

pub use level::Level;
pub use record::Joining;
use timestamp::Millis;

use crate::sanitize::strip_controls;

pub type SourceId = usize;

#[derive(Debug, Clone, PartialEq)]
pub struct LogEntry {
    pub source: SourceId,
    pub level: Option<Level>,
    pub body: Body,
    /// Every top-level field, when the line is a JSON object.
    pub fields: Box<[Field]>,
    /// Further lines of the same record, such as a stack trace.
    pub more: Vec<String>,
    /// The time that the line itself tells.
    pub stamp: Option<Millis>,
    /// When it happened. Without a stamp the store estimates it.
    pub moment: Millis,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub name: String,
    /// Text as it is, other values as JSON. Line breaks are kept.
    pub value: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Body {
    /// A recognised JSON line. A known level is in [`LogEntry::level`].
    Json { time: Option<String>, unknown_level: Option<String>, message: String },
    /// Any other line, shown as it came.
    Text(String),
    /// A message from river-logs about the source itself.
    Notice(String),
}

impl LogEntry {
    pub fn from_line(source: SourceId, raw: &[u8]) -> Self {
        let line = String::from_utf8_lossy(raw);
        let Some(record) = json::recognise(&line) else {
            let text = strip_controls(&line);
            let stamp = timestamp::find_in_line(&text, timestamp::now());
            let level = Level::find_in_text(&text);
            return Self { level, stamp, ..Self::new(source, Body::Text(text)) };
        };
        let body = match record.message {
            Some(message) => Body::Json { time: record.time, unknown_level: record.unknown_level, message },
            None => Body::Text(strip_controls(&line)),
        };
        Self { level: record.level, fields: record.fields, stamp: record.stamp, ..Self::new(source, body) }
    }

    pub fn notice(source: SourceId, text: &str) -> Self {
        Self::new(source, Body::Notice(strip_controls(text)))
    }

    fn new(source: SourceId, body: Body) -> Self {
        Self { source, level: None, body, fields: Box::default(), more: Vec::new(), stamp: None, moment: 0 }
    }

    /// The text without the time and the level of a JSON line.
    pub fn message(&self) -> &str {
        match &self.body {
            Body::Json { message, .. } => message,
            Body::Text(text) | Body::Notice(text) => text,
        }
    }

    pub fn field(&self, name: &str) -> Option<&str> {
        self.fields.iter().find(|field| field.name == name).map(|field| field.value.as_str())
    }

    /// The fields of a JSON line that its time, level and message do not already tell.
    #[cfg(feature = "gui")]
    pub fn further_fields(&self) -> impl Iterator<Item = &Field> {
        let has_message = matches!(self.body, Body::Json { .. });
        self.fields.iter().filter(move |field| has_message && !json::is_known_key(&field.name))
    }

    pub fn is_notice(&self) -> bool {
        matches!(self.body, Body::Notice(_))
    }
}

/// The first line as the user sees it, without the source name.
impl fmt::Display for LogEntry {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        match &self.body {
            Body::Json { time, unknown_level, message } => {
                if let Some(time) = time {
                    write!(out, "{time} ")?;
                }
                if let Some(level) = self.level {
                    write!(out, "{:<5} ", level.label())?;
                }
                if let Some(name) = unknown_level {
                    write!(out, "{name:<5} ")?;
                }
                out.write_str(message)
            }
            Body::Text(text) => out.write_str(text),
            Body::Notice(text) => write!(out, "-- {text}"),
        }
    }
}
