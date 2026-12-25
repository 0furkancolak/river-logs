//! Breaks one record into rows for the opened details.

use crate::entry::LogEntry;

#[cfg(test)]
mod tests;

/// Bounds one long text. All of it can still be copied.
const MAX_ROWS_PER_TEXT: usize = 40;
const CUT_MARK: &str = "… (copy to see the rest)";
/// Room for the names of the fields, in characters.
const NAME_CHARS: usize = 20;
const MIN_CHARS: usize = 20;
/// From here on characters are mostly twice as wide, as in Chinese or Korean.
const FIRST_WIDE_CHAR: char = '\u{1100}';

#[derive(Clone, Debug, PartialEq)]
pub enum DetailLine {
    Actions,
    Text(String),
    /// A part of the value of the field with this number. The first part also has the name.
    Field {
        number: usize,
        text: String,
        is_first: bool,
    },
}

pub fn arrange(entry: &LogEntry, chars_per_row: usize) -> Vec<DetailLine> {
    let chars = chars_per_row.max(MIN_CHARS);
    let mut lines = vec![DetailLine::Actions];
    let fields = entry.fields();
    let is_message_a_field = fields.iter().any(|field| field.value == entry.message());
    if !is_message_a_field {
        lines.extend(wrap(entry.message(), chars).into_iter().map(DetailLine::Text));
    }
    lines.extend(entry.more.iter().flat_map(|text| wrap(text, chars)).map(DetailLine::Text));
    for (number, field) in fields.iter().enumerate() {
        let parts = wrap(&field.value, chars.saturating_sub(NAME_CHARS).max(MIN_CHARS));
        let to_line = |(index, text)| DetailLine::Field { number, text, is_first: index == 0 };
        lines.extend(parts.into_iter().enumerate().map(to_line));
    }
    lines
}

/// Breaks at line breaks and wherever a row is full. An empty text is one empty row.
fn wrap(text: &str, chars: usize) -> Vec<String> {
    let mut rows = Vec::new();
    for line in text.split('\n') {
        let mut row = String::new();
        let mut width = 0;
        for character in line.chars() {
            let own_width = if character >= FIRST_WIDE_CHAR { 2 } else { 1 };
            if width + own_width > chars {
                rows.push(std::mem::take(&mut row));
                width = 0;
            }
            row.push(character);
            width += own_width;
        }
        rows.push(row);
        if rows.len() > MAX_ROWS_PER_TEXT {
            rows.truncate(MAX_ROWS_PER_TEXT);
            rows.push(CUT_MARK.into());
            return rows;
        }
    }
    rows
}
