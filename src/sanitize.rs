//! Removes everything from log text that a terminal would act on.

use std::str::Chars;

#[cfg(test)]
mod tests;

const ESCAPE: char = '\u{1b}';
const BELL: char = '\u{7}';
const TAB_AS_SPACES: &str = "    ";

// Single-character (C1) forms of the introducers that usually follow ESC.
const C1_CSI: char = '\u{9b}';
const C1_STRING_TERMINATOR: char = '\u{9c}';
const C1_STRING_INTRODUCERS: [char; 5] = ['\u{90}', '\u{98}', '\u{9d}', '\u{9e}', '\u{9f}'];

/// Drops escape sequences and control characters. Tabs become spaces and line breaks one space.
pub fn strip_controls(text: &str) -> String {
    let mut clean = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(character) = chars.next() {
        match character {
            ESCAPE => skip_escape(&mut chars),
            C1_CSI => skip_control_sequence(&mut chars),
            introducer if C1_STRING_INTRODUCERS.contains(&introducer) => skip_control_string(&mut chars),
            '\t' => clean.push_str(TAB_AS_SPACES),
            '\n' => clean.push(' '),
            control if control.is_control() => {}
            printable => clean.push(printable),
        }
    }
    clean
}

fn skip_escape(chars: &mut Chars) {
    match peek(chars) {
        Some('[') => {
            chars.next();
            skip_control_sequence(chars);
        }
        Some(']' | 'P' | 'X' | '^' | '_') => {
            chars.next();
            skip_control_string(chars);
        }
        _ => {
            skip_while(chars, |next| matches!(next, ' '..='/'));
            skip_one_if(chars, |next| matches!(next, '0'..='~'));
        }
    }
}

/// CSI: parameters and intermediates, then one final character.
fn skip_control_sequence(chars: &mut Chars) {
    skip_while(chars, |next| matches!(next, ' '..='?'));
    skip_one_if(chars, |next| matches!(next, '@'..='~'));
}

/// OSC, DCS and similar: everything up to the terminator. A string that is not terminated would
/// hide the rest of the line, so only its introducer is dropped.
fn skip_control_string(chars: &mut Chars) {
    let mut ahead = chars.clone();
    let is_terminated = match ahead.find(|character| character.is_control()) {
        Some(BELL | C1_STRING_TERMINATOR) => true,
        Some(ESCAPE) => ahead.next() == Some('\\'),
        _ => false,
    };
    if is_terminated {
        *chars = ahead;
    }
}

fn peek(chars: &Chars) -> Option<char> {
    chars.clone().next()
}

fn skip_while(chars: &mut Chars, unwanted: impl Fn(char) -> bool) {
    while peek(chars).is_some_and(&unwanted) {
        chars.next();
    }
}

fn skip_one_if(chars: &mut Chars, unwanted: impl Fn(char) -> bool) {
    if peek(chars).is_some_and(unwanted) {
        chars.next();
    }
}
