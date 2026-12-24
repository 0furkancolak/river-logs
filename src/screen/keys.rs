//! What each key does.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::view::{PatternKind, View};
use crate::filter::FilterSpec;

#[cfg(test)]
mod tests;

const SIDEWAYS_STEP: u16 = 8;

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Continue,
    Quit,
}

pub fn handle(key: KeyEvent, view: &mut View) -> Outcome {
    view.clear_error();
    let is_control = key.modifiers.contains(KeyModifiers::CONTROL);
    if is_control {
        return if key.code == KeyCode::Char('c') { Outcome::Quit } else { Outcome::Continue };
    }
    if view.draft().is_some() {
        edit_filter(key.code, view);
        return Outcome::Continue;
    }
    if key.code == KeyCode::Char('q') {
        return Outcome::Quit;
    }
    browse(key.code, view);
    Outcome::Continue
}

fn edit_filter(key: KeyCode, view: &mut View) {
    match key {
        KeyCode::Enter => view.accept_draft(),
        KeyCode::Esc => view.cancel_draft(),
        KeyCode::Backspace => view.erase_character(),
        KeyCode::Char(character) => view.type_character(character),
        _ => {}
    }
}

fn browse(key: KeyCode, view: &mut View) {
    match key {
        KeyCode::Char(' ') => view.toggle_pause(),
        KeyCode::Char('/') => view.start_editing(PatternKind::Include),
        KeyCode::Char('x') => view.start_editing(PatternKind::Exclude),
        KeyCode::Esc => view.change_filter(|spec| {
            spec.include.clear();
            spec.exclude.clear();
        }),
        KeyCode::Char('l') => view.change_filter(FilterSpec::cycle_level),
        KeyCode::Char('r') => view.change_filter(|spec| spec.syntax = spec.syntax.toggled()),
        KeyCode::Char('f') => view.change_filter(|spec| spec.scope = spec.scope.toggled()),
        KeyCode::Up => view.scroll_up(1),
        KeyCode::Down => view.scroll_down(1),
        KeyCode::PageUp => view.scroll_up(view.page_height),
        KeyCode::PageDown => view.scroll_down(view.page_height),
        KeyCode::Home => view.scroll_to_oldest(),
        KeyCode::End => view.scroll_to_newest(),
        KeyCode::Left => view.scroll_left(SIDEWAYS_STEP),
        KeyCode::Right => view.scroll_right(SIDEWAYS_STEP),
        _ => {}
    }
}
