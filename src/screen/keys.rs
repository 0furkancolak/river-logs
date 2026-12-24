//! What each key does.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::view::View;

#[cfg(test)]
mod tests;

const SIDEWAYS_STEP: u16 = 8;

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Continue,
    Quit,
}

pub fn handle(key: KeyEvent, view: &mut View) -> Outcome {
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
        KeyCode::Char('/') => view.start_editing(),
        KeyCode::Esc => view.clear_filter_text(),
        KeyCode::Char('l') => view.cycle_level(),
        KeyCode::Up => view.scroll_up(1),
        KeyCode::Down => view.scroll_down(1),
        KeyCode::PageUp => view.scroll_up(view.page_height),
        KeyCode::PageDown => view.scroll_down(view.page_height),
        KeyCode::Home => view.scroll_to_oldest(),
        KeyCode::End => view.scroll_to_newest(),
        KeyCode::Left => view.column = view.column.saturating_sub(SIDEWAYS_STEP),
        KeyCode::Right => view.column = view.column.saturating_add(SIDEWAYS_STEP),
        _ => {}
    }
}
