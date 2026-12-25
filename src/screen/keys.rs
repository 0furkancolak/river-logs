//! What each key does.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::pages::Page;
use super::view::{Prompt, View};
use crate::filter::FilterSpec;
use crate::store::{Direction, Target};

#[cfg(test)]
mod tests;

const SIDEWAYS_STEP: u16 = 8;

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Continue,
    Quit,
}

pub fn handle(key: KeyEvent, view: &mut View) -> Outcome {
    view.clear_messages();
    let is_control = key.modifiers.contains(KeyModifiers::CONTROL);
    if is_control {
        return if key.code == KeyCode::Char('c') { Outcome::Quit } else { Outcome::Continue };
    }
    if view.draft().is_some() {
        edit_draft(key.code, view);
        return Outcome::Continue;
    }
    if key.code == KeyCode::Char('q') {
        return Outcome::Quit;
    }
    if view.open_page.is_some() {
        read_page(key.code, view);
    } else {
        browse(key.code, view);
    }
    Outcome::Continue
}

fn edit_draft(key: KeyCode, view: &mut View) {
    match key {
        KeyCode::Enter => view.accept_draft(),
        KeyCode::Esc => view.cancel_draft(),
        KeyCode::Backspace => view.erase_character(),
        KeyCode::Char(character) => view.type_character(character),
        _ => {}
    }
}

fn read_page(key: KeyCode, view: &mut View) {
    let page_height = view.page_height;
    let mut scroll = |direction, rows| {
        if let Some(page) = &mut view.open_page {
            page.scroll(direction, rows);
        }
    };
    match key {
        KeyCode::Up | KeyCode::Char('k') => scroll(Direction::Older, 1),
        KeyCode::Down | KeyCode::Char('j') => scroll(Direction::Newer, 1),
        KeyCode::PageUp => scroll(Direction::Older, page_height),
        KeyCode::PageDown => scroll(Direction::Newer, page_height),
        KeyCode::Enter => view.accept_page(),
        KeyCode::Esc | KeyCode::Char('?' | 'g') => view.open_page = None,
        _ => {}
    }
}

fn browse(key: KeyCode, view: &mut View) {
    match key {
        KeyCode::Char(' ') => view.toggle_pause(),
        KeyCode::Esc => view.change_filter(FilterSpec::clear_content),
        KeyCode::Enter => view.open_details(),
        KeyCode::Up => view.scroll_up(1),
        KeyCode::Down => view.scroll_down(1),
        KeyCode::PageUp => view.scroll_up(view.page_height),
        KeyCode::PageDown => view.scroll_down(view.page_height),
        KeyCode::Home => view.scroll_to_oldest(),
        KeyCode::End => view.scroll_to_newest(),
        KeyCode::Left => view.scroll_left(SIDEWAYS_STEP),
        KeyCode::Right => view.scroll_right(SIDEWAYS_STEP),
        KeyCode::Char(letter) => {
            change_filter(letter, view);
            jump(letter, view);
            change_view(letter, view);
        }
        _ => {}
    }
}

fn change_filter(letter: char, view: &mut View) {
    match letter {
        '/' => view.start_editing(Prompt::Include),
        'x' => view.start_editing(Prompt::Exclude),
        'w' => view.start_editing(Prompt::FieldRule),
        'S' => view.start_editing(Prompt::SaveFilter),
        'F' => view.use_next_saved_filter(),
        'l' => view.change_filter(FilterSpec::cycle_level),
        'r' => view.change_filter(|spec| spec.syntax = spec.syntax.toggled()),
        'f' => view.change_filter(|spec| spec.scope = spec.scope.toggled()),
        'm' => view.change_filter(|spec| spec.others = spec.others.toggled()),
        _ => {}
    }
}

fn jump(letter: char, view: &mut View) {
    match letter {
        'j' => view.move_current(Direction::Newer),
        'k' => view.move_current(Direction::Older),
        'e' => view.jump(Target::Error, Direction::Newer),
        'E' => view.jump(Target::Error, Direction::Older),
        'n' => view.jump(Target::Match, Direction::Newer),
        'N' => view.jump(Target::Match, Direction::Older),
        ']' => view.jump(Target::Bookmark, Direction::Newer),
        '[' => view.jump(Target::Bookmark, Direction::Older),
        _ => {}
    }
}

fn change_view(letter: char, view: &mut View) {
    match letter {
        '?' => view.open_page = Some(Page::Keys),
        'g' => view.open_groups(),
        'b' => view.toggle_bookmark(),
        't' => view.shows_timeline = !view.shows_timeline,
        'o' => view.toggle_order(),
        'c' => view.start_editing(Prompt::Columns),
        's' => view.start_editing(Prompt::Export),
        _ => {}
    }
}
