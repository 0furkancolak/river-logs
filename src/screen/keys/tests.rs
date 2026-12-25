use super::*;
use crate::entry::Level;
use crate::filter::{Filter, Scope, Syntax};
use crate::view_options::ViewOptions;

fn press(view: &mut View, codes: &[KeyCode]) {
    for code in codes {
        assert_eq!(handle(KeyEvent::from(*code), view), Outcome::Continue);
    }
}

fn empty_view() -> View {
    View::new(&["app".into()], ViewOptions::for_test(Filter::compile(FilterSpec::default()).unwrap(), 10))
}

#[test]
fn quits_with_q_and_control_c() {
    let mut view = empty_view();
    let control_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    assert_eq!(handle(KeyCode::Char('q').into(), &mut view), Outcome::Quit);
    view.start_editing(Prompt::Include);
    assert_eq!(handle(control_c, &mut view), Outcome::Quit);
}

#[test]
fn letters_are_text_while_the_filter_is_edited() {
    let mut view = empty_view();
    let typed = ['/', 'q', 'l', ' ', 'x'].map(KeyCode::Char);
    press(&mut view, &typed);
    press(&mut view, &[KeyCode::Backspace, KeyCode::Enter]);
    assert_eq!(view.spec().include, "ql ");
    assert_eq!(view.spec().min_level, None);
    press(&mut view, &[KeyCode::Esc]);
    assert_eq!(view.spec().include, "");
}

#[test]
fn escape_leaves_the_old_filter_while_editing() {
    let mut view = empty_view();
    press(&mut view, &[KeyCode::Char('/'), KeyCode::Char('a'), KeyCode::Enter]);
    press(&mut view, &[KeyCode::Char('/'), KeyCode::Char('b'), KeyCode::Esc]);
    assert_eq!(view.spec().include, "a");
}

#[test]
fn changes_level_and_column() {
    let mut view = empty_view();
    view.max_column = SIDEWAYS_STEP * 2 + 1;
    press(&mut view, &[KeyCode::Char('l'), KeyCode::Right, KeyCode::Right, KeyCode::Left]);
    assert_eq!(view.spec().min_level, Some(Level::Trace));
    assert_eq!(view.column(), SIDEWAYS_STEP);
    press(&mut view, &[KeyCode::Left, KeyCode::Left]);
    assert_eq!(view.column(), 0);
    press(&mut view, &[KeyCode::Right; 9]);
    assert_eq!(view.column(), view.max_column);
    press(&mut view, &[KeyCode::Left]);
    assert_eq!(view.column(), SIDEWAYS_STEP + 1);
}

#[test]
fn edits_the_exclusion_and_switches_syntax_and_scope() {
    let mut view = empty_view();
    let typed = ['x', 'a', 'x'].map(KeyCode::Char);
    press(&mut view, &typed);
    press(&mut view, &[KeyCode::Enter, KeyCode::Char('r'), KeyCode::Char('f')]);
    assert_eq!(view.spec().exclude, "ax");
    assert_eq!(view.spec().syntax, Syntax::Regex);
    assert_eq!(view.spec().scope, Scope::AllFields);
    press(&mut view, &[KeyCode::Esc, KeyCode::Char('r')]);
    assert_eq!(view.spec().exclude, "");
    assert_eq!(view.spec().syntax, Syntax::Text);
}
