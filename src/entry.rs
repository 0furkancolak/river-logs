//! One log line after it was recognised and cleaned.

use std::fmt;

mod json;
mod level;
#[cfg(test)]
mod tests;
mod timestamp;

pub use level::Level;

use crate::sanitize::strip_controls;

pub type SourceId = usize;

#[derive(Debug, Clone, PartialEq)]
pub struct LogEntry {
    pub source: SourceId,
    pub level: Option<Level>,
    pub body: Body,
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
        match json::recognise(&line) {
            Some(json::Record { time, level, unknown_level, message: Some(message) }) => {
                Self { source, level, body: Body::Json { time, unknown_level, message } }
            }
            Some(json::Record { level, message: None, .. }) => {
                Self { source, level, body: Body::Text(strip_controls(&line)) }
            }
            None => {
                let text = strip_controls(&line);
                Self { source, level: Level::find_in_text(&text), body: Body::Text(text) }
            }
        }
    }

    pub fn notice(source: SourceId, text: &str) -> Self {
        Self { source, level: None, body: Body::Notice(strip_controls(text)) }
    }

    pub fn is_notice(&self) -> bool {
        matches!(self.body, Body::Notice(_))
    }
}

/// The line as the user sees it, without the source name.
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
