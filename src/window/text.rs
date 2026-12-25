//! Shorter forms of texts for small places.

use crate::entry::timestamp::{self, Millis};

#[cfg(test)]
mod tests;

/// Length of `2026-03-04` with the character after it.
const DATE_BYTES: usize = 11;
/// Length of `23:34:03.120`.
const CLOCK_CHARS: usize = 12;

/// Leaves the date and the time zone out of a timestamp. The details show all of it.
pub fn clock(time: &str) -> &str {
    let is_dated = time.bytes().take(DATE_BYTES).enumerate().all(|(index, byte)| match index {
        4 | 7 => byte == b'-',
        10 => byte == b'T' || byte == b' ',
        _ => byte.is_ascii_digit(),
    });
    let clock = if is_dated { time.get(DATE_BYTES..).unwrap_or_default() } else { time };
    let clock = if clock.is_empty() { time } else { clock };
    let end = clock.find(['Z', '+']).filter(|_| is_dated).unwrap_or(clock.len());
    shorten(&clock[..end], CLOCK_CHARS)
}

/// The time of day in UTC: `23:34:03.120`.
pub fn clock_of(moment: Millis) -> String {
    timestamp::format_clock(moment)
}

/// The time of day without fractions, for places that show rough moments.
pub fn minute_clock(moment: Millis) -> String {
    let mut clock = clock_of(moment);
    clock.truncate("23:34:03".len());
    clock
}

pub fn skip_chars(text: &str, count: usize) -> &str {
    text.char_indices().nth(count).map_or("", |(start, _)| &text[start..])
}

pub fn shorten(text: &str, max_chars: usize) -> &str {
    text.char_indices().nth(max_chars).map_or(text, |(end, _)| &text[..end])
}

/// Separates thousands: `12,345`.
pub fn count(number: usize) -> String {
    let digits = number.to_string();
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            text.push(',');
        }
        text.push(digit);
    }
    text
}
