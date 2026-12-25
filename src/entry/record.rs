//! Decides which lines continue the one before them, as in a stack trace.

use super::{Body, Level, LogEntry};

/// Bounds one record. What follows starts a new one.
const MAX_LINES: usize = 500;
const MAX_BYTES: usize = 256 * 1024;

const TRACE_START: &str = "Traceback (most recent call last)";
/// Lines of a trace that are not indented.
const TRACE_PARTS: [&str; 6] = [
    "Caused by:",
    "Suppressed:",
    "During handling of the above exception",
    "The above exception was the direct cause",
    "stack backtrace:",
    TRACE_START,
];
const EXCEPTION_ENDINGS: [&str; 2] = ["Exception", "Error"];
const CLOSING_BRACKETS: [char; 4] = ['}', ']', ')', ','];

/// Whether the lines of one record are joined.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Joining {
    #[default]
    Records,
    SingleLines,
}

impl LogEntry {
    /// Whether this line is a further line of `record`, the latest one of the same source.
    pub fn continues(&self, record: &Self) -> bool {
        let Body::Text(text) = &self.body else {
            return false;
        };
        let has_own_identity = self.stamp.is_some() || !self.json_fields.is_empty();
        if has_own_identity || text.trim().is_empty() || record.is_notice() || record.is_full() {
            return false;
        }
        text.starts_with(' ') || record.expects_unindented(text)
    }

    pub fn join(&mut self, line: Self) {
        if let Body::Text(text) = line.body {
            self.more.push(text);
        }
    }

    fn is_full(&self) -> bool {
        self.more.len() >= MAX_LINES || self.more.iter().map(String::len).sum::<usize>() >= MAX_BYTES
    }

    fn expects_unindented(&self, text: &str) -> bool {
        let is_error = self.level.is_some_and(|level| level >= Level::Error);
        let has_trace = !self.more.is_empty() || is_error;
        let is_trace_part = TRACE_PARTS.iter().any(|part| text.starts_with(part));
        let closes_block = !self.more.is_empty() && text.trim_end_matches(CLOSING_BRACKETS).is_empty();
        has_trace && (is_trace_part || is_exception(text)) || closes_block || self.ends_in_python_trace()
    }

    /// Python ends a trace with one unindented line that can have any name.
    fn ends_in_python_trace(&self) -> bool {
        let is_start = |line: &String| line.starts_with(TRACE_START);
        let has_start = self.more.iter().any(is_start)
            || matches!(&self.body, Body::Text(text) if text.starts_with(TRACE_START));
        has_start && self.more.last().is_some_and(|line| line.starts_with(' '))
    }
}

/// `java.lang.IllegalStateException: closed` or `ValueError: bad`.
fn is_exception(text: &str) -> bool {
    let name = text.split([':', ' ']).next().unwrap_or_default();
    EXCEPTION_ENDINGS.iter().any(|ending| name.len() > ending.len() && name.ends_with(ending))
}
