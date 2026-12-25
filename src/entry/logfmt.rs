//! Lines of `key=value` pairs, as in `level=info status=200 err="connection lost"`.

use super::{Field, Level, timestamp};
use crate::sanitize::strip_controls;

/// Reads the pairs. Every word after the time, the origin of a syslog line and the level must be
/// a pair, so a sentence that happens to contain `a=b` has no fields.
pub fn fields_of(line: &str) -> Vec<Field> {
    // Indented lines belong to the record above them.
    if line.starts_with(' ') || !line.contains('=') {
        return Vec::new();
    }
    let pairs = without_level(without_origin(timestamp::without_stamp(line)));
    read_pairs(pairs).unwrap_or_default()
}

/// Leaves out `host program[12]: `.
fn without_origin(text: &str) -> &str {
    let mut words = text.splitn(3, ' ');
    match (words.next(), words.next(), words.next()) {
        (Some(_host), Some(program), Some(rest)) if program.ends_with(':') => rest,
        _ => text,
    }
}

/// Leaves out a level such as `INFO`, `warn:` or `[error]`.
fn without_level(text: &str) -> &str {
    let text = text.trim_start();
    let (word, rest) = text.split_once(' ').unwrap_or((text, ""));
    let name = word.trim_matches(['[', ']', ':']);
    if Level::from_name(name).is_some() { rest } else { text }
}

/// Returns `None` when anything is not a pair.
fn read_pairs(text: &str) -> Option<Vec<Field>> {
    let mut fields = Vec::new();
    let mut rest = text.trim();
    while !rest.is_empty() {
        let (name, after_name) = rest.split_once('=')?;
        if !is_name(name) {
            return None;
        }
        let (value, after_value) = read_value(after_name)?;
        fields.push(Field { name: name.into(), value });
        rest = after_value.trim_start();
    }
    Some(fields)
}

fn is_name(text: &str) -> bool {
    let is_name_char = |character: char| character.is_alphanumeric() || "_-.@/".contains(character);
    !text.is_empty() && text.chars().all(is_name_char)
}

/// Returns the value and what follows it.
fn read_value(text: &str) -> Option<(String, &str)> {
    if !text.starts_with('"') {
        let (value, rest) = text.split_at(text.find(' ').unwrap_or(text.len()));
        return (!value.contains('"')).then(|| (value.into(), rest));
    }
    let (quoted, rest) = text.split_at(end_of_quotes(text)?);
    (rest.is_empty() || rest.starts_with(' ')).then(|| (unquote(quoted), rest))
}

/// The position after the closing quote of a text that starts with a quote.
fn end_of_quotes(text: &str) -> Option<usize> {
    let mut is_escaped = false;
    for (index, byte) in text.bytes().enumerate().skip(1) {
        match byte {
            _ if is_escaped => is_escaped = false,
            b'\\' => is_escaped = true,
            b'"' => return Some(index + 1),
            _ => {}
        }
    }
    None
}

/// The escapes are those of JSON. A text with others stays as it was written.
fn unquote(quoted: &str) -> String {
    match serde_json::from_str::<String>(quoted) {
        Ok(text) => text.split('\n').map(strip_controls).collect::<Vec<_>>().join("\n"),
        Err(_) => quoted[1..quoted.len() - 1].into(),
    }
}
