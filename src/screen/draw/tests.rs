use ratatui::Terminal;
use ratatui::backend::TestBackend;

use super::*;
use crate::filter::{Filter, FilterSpec};
use crate::screen::view::Prompt;
use crate::view_options::ViewOptions;

const WIDTH: u16 = 100;
const HEIGHT: u16 = 4;

fn rows(view: &mut View) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(WIDTH, HEIGHT)).unwrap();
    terminal.draw(|frame| draw(frame, view)).unwrap();
    let cells = terminal.backend().buffer().content();
    let row_text = |row: &[ratatui::buffer::Cell]| row.iter().map(|cell| cell.symbol()).collect::<String>();
    cells.chunks(WIDTH.into()).map(|row| row_text(row).trim_end().to_string()).collect()
}

fn no_filter() -> Filter {
    Filter::compile(FilterSpec::default()).unwrap()
}

fn sample_view() -> View {
    let mut view = View::new(&["api".into(), "web-1".into()], ViewOptions::for_test(no_filter(), 100));
    view.push(LogEntry::from_line(0, br#"{"time":"10:00","level":"warn","msg":"slow"}"#));
    view.push(LogEntry::from_line(1, b"\x1b[31mplain ERROR\x1b[0m"));
    view.push(LogEntry::notice(1, "command ended"));
    view
}

#[test]
fn shows_names_lines_and_status() {
    let rows = rows(&mut sample_view());
    assert_eq!(rows[0], "api   │ 10:00 WARN  slow");
    assert_eq!(rows[1], "web-1 │ plain ERROR");
    assert_eq!(rows[2], "web-1 │ -- command ended");
    assert!(rows[3].starts_with("LIVE │ level: all │ q quit"), "{}", rows[3]);
}

#[test]
fn status_shows_pause_filter_and_draft() {
    let mut view = sample_view();
    view.toggle_pause();
    view.push(LogEntry::from_line(0, b"TRACE z"));
    view.start_editing(Prompt::Include);
    view.type_character('z');
    assert!(rows(&mut view)[3].starts_with("filter: z▏"));
    view.accept_draft();
    view.change_filter(FilterSpec::cycle_level);
    assert!(rows(&mut view)[3].starts_with("PAUSED +1 new │ level: TRACE │ filter: z │"));
}

#[test]
fn survives_a_tiny_terminal() {
    let mut view = sample_view();
    for (width, height) in [(1, 1), (3, 2), (0, 0)] {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| draw(frame, &mut view)).unwrap();
        view.scroll_up(1);
        view.scroll_to_newest();
    }
}

#[test]
fn sideways_scrolling_ends_at_the_widest_visible_line() {
    let mut view = View::new(&["a".into()], ViewOptions::for_test(no_filter(), 100));
    let long_line = format!("{}END", "x".repeat(WIDTH.into()));
    view.push(LogEntry::from_line(0, long_line.as_bytes()));
    rows(&mut view);
    (0..100).for_each(|_| view.scroll_right(8));
    let row = &rows(&mut view)[0];
    assert!(row.ends_with("END") && row.chars().count() == usize::from(WIDTH), "{row}");

    (0..3).for_each(|_| view.push(LogEntry::from_line(0, b"short")));
    assert_eq!(rows(&mut view)[0], "a │ short");
    view.scroll_right(8);
    assert_eq!(rows(&mut view)[0], "a │ short");
}

#[test]
fn explains_an_empty_page_after_paused_lines_were_dropped() {
    let mut view = View::new(&["a".into()], ViewOptions::for_test(no_filter(), 3));
    view.push(LogEntry::from_line(0, b"old"));
    view.toggle_pause();
    assert_eq!(rows(&mut view)[0], "a │ old");
    (0..5).for_each(|_| view.push(LogEntry::from_line(0, b"new")));
    let rows = rows(&mut view);
    assert!(rows[0].contains("dropped from memory"), "{}", rows[0]);
    assert!(rows[3].starts_with("PAUSED +5 new"), "{}", rows[3]);
}

#[test]
fn the_explanation_of_an_empty_page_fits_a_narrow_terminal() {
    let mut view = View::new(&["a".into()], ViewOptions::for_test(no_filter(), 1));
    view.push(LogEntry::from_line(0, b"old"));
    view.toggle_pause();
    view.push(LogEntry::from_line(0, b"new"));
    let mut terminal = Terminal::new(TestBackend::new(60, HEIGHT)).unwrap();
    terminal.draw(|frame| draw(frame, &mut view)).unwrap();
    let screen = terminal.backend().to_string();
    for part in ["dropped from memory", "Home: oldest kept lines", "End: newest lines"] {
        assert!(screen.contains(part), "{part:?} is missing in\n{screen}");
    }
}

#[test]
fn status_shows_the_other_filter_settings_and_errors() {
    let mut view = sample_view();
    view.change_filter(|spec| {
        spec.exclude = "a|b".into();
        spec.syntax = Syntax::Regex;
        spec.scope = Scope::AllFields;
    });
    assert!(rows(&mut view)[3].starts_with("LIVE │ level: all │ exclude: a|b │ regex │ all fields │"));
    view.change_filter(|spec| spec.include = "[".into());
    assert!(rows(&mut view)[3].starts_with("bad regular expression \"[\": unclosed"));
}

#[test]
fn marks_columns_and_bookmarks_are_visible() {
    let mut options = ViewOptions::for_test(no_filter(), 10);
    options.columns = vec!["status".into()];
    let mut view = View::new(&["api".into()], options);
    view.push(LogEntry::from_line(0, br#"{"msg":"done","status":503}"#));
    view.move_current(crate::store::Direction::Older);
    view.toggle_bookmark();
    let rows = rows(&mut view);
    assert_eq!(rows[0], "api*▶ status=503         done");
    assert!(rows[3].contains("bookmarks: 1"), "{}", rows[3]);
}

#[test]
fn the_timeline_has_bars_between_two_clocks() {
    let mut view = View::new(&["api".into()], ViewOptions::for_test(no_filter(), 10));
    view.shows_timeline = true;
    for line in ["2026-03-04 10:00:00 INFO a", "2026-03-04 10:00:00 INFO b", "2026-03-04 10:01:00 ERROR c"] {
        view.push(LogEntry::from_line(0, line.as_bytes()));
    }
    let row = &rows(&mut view)[0];
    assert!(row.starts_with("10:00:00 █") && row.contains('▄') && row.contains("10:01:0"), "{row}");
}
