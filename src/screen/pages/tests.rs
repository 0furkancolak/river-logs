use ratatui::Terminal;
use ratatui::backend::TestBackend;

use super::*;
use crate::filter::{Filter, FilterSpec};
use crate::view_options::ViewOptions;

fn view_of(lines: &[&str]) -> View {
    let filter = Filter::compile(FilterSpec::default()).unwrap();
    let mut view = View::new(&["api".into()], ViewOptions::for_test(filter, 100));
    lines.iter().for_each(|line| view.push(LogEntry::from_line(0, line.as_bytes())));
    view
}

fn screen(view: &mut View, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|frame| super::super::draw::draw(frame, view)).unwrap();
    terminal.backend().to_string()
}

#[test]
fn details_show_every_line_and_field() {
    let mut view = view_of(&[r#"{"level":"error","msg":"failed","http":{"status":503}}"#, "    at run"]);
    assert!(screen(&mut view, 60, 5).contains("failed (+1 lines)"));
    view.open_details();
    let text = screen(&mut view, 60, 12);
    for part in ["ERROR failed", "    at run", r#"http = {"status":503}"#, "(estimated)"] {
        assert!(text.contains(part), "{part:?} is missing in\n{text}");
    }
}

#[test]
fn long_details_scroll_to_their_end() {
    let mut view = view_of(&["start"]);
    (0..50).for_each(|number| view.push(LogEntry::from_line(0, format!("  line {number}").as_bytes())));
    view.open_details();
    view.open_page.as_mut().unwrap().scroll(Direction::Newer, 1000);
    assert!(screen(&mut view, 40, 10).contains("line 49"));
    view.open_page.as_mut().unwrap().scroll(Direction::Older, 1);
    assert!(!screen(&mut view, 40, 10).contains("line 49"));
}

#[test]
fn the_chosen_group_stays_visible() {
    let names: Vec<String> = ('a'..='t').map(|letter| format!("INFO {letter}")).collect();
    let mut view = view_of(&names.iter().map(String::as_str).collect::<Vec<_>>());
    view.open_groups();
    assert!(screen(&mut view, 40, 5).contains("1 x INFO  INFO a"));
    view.open_page.as_mut().unwrap().scroll(Direction::Newer, 1000);
    assert!(screen(&mut view, 40, 5).contains("INFO t"));
}

#[test]
fn every_page_survives_a_tiny_terminal() {
    let mut view = view_of(&[]);
    view.open_groups();
    screen(&mut view, 1, 1);
    view.open_page = Some(Page::Keys);
    screen(&mut view, 3, 2);
    view.open_page = Some(Page::Details { scroll: 5 });
    assert!(screen(&mut view, 60, 4).contains("no longer in memory"));
}
