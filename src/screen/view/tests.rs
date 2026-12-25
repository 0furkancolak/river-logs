use super::*;
use crate::filter::Syntax;
use crate::store::{Direction, Target};

fn no_filter() -> Filter {
    Filter::compile(FilterSpec::default()).unwrap()
}

fn set_text(view: &mut View, text: &str) {
    view.change_filter(|spec| spec.include = text.into());
}

fn view_with(lines: std::ops::Range<usize>, max_lines: usize) -> View {
    let mut view = View::new(&["app".into()], ViewOptions::for_test(no_filter(), max_lines));
    view.page_height = 3;
    push_lines(&mut view, lines);
    view
}

fn push_lines(view: &mut View, lines: std::ops::Range<usize>) {
    for number in lines {
        view.push(LogEntry::from_line(0, number.to_string().as_bytes()));
    }
}

fn page(view: &View) -> Vec<String> {
    view.page().map(|row| row.entry.to_string()).collect()
}

#[test]
fn keeps_a_bounded_number_of_lines() {
    let view = view_with(0..100, 10);
    assert!(view.has_dropped_lines());
    assert_eq!(page(&view), ["97", "98", "99"]);
}

#[test]
fn pausing_freezes_the_page_and_counts_new_lines() {
    let mut view = view_with(0..5, 100);
    view.toggle_pause();
    push_lines(&mut view, 5..12);
    assert_eq!(page(&view), ["2", "3", "4"]);
    assert_eq!(view.new_lines(), 7);
    view.toggle_pause();
    assert_eq!(page(&view), ["9", "10", "11"]);
    assert_eq!(view.new_lines(), 0);
}

#[test]
fn a_page_that_is_not_full_stays_frozen_too() {
    let mut view = view_with(0..1, 100);
    view.toggle_pause();
    push_lines(&mut view, 1..5);
    assert_eq!(page(&view), ["0"]);
}

#[test]
fn scrolling_stops_at_both_ends() {
    let mut view = view_with(0..10, 100);
    view.scroll_up(1);
    assert_eq!(page(&view), ["6", "7", "8"]);
    view.scroll_up(50);
    assert_eq!(page(&view), ["0", "1", "2"]);
    view.scroll_down(2);
    assert_eq!(page(&view), ["2", "3", "4"]);
    assert!(view.is_paused());
    view.scroll_down(50);
    assert_eq!(page(&view), ["7", "8", "9"]);
    assert!(!view.is_paused());
    view.scroll_to_oldest();
    assert_eq!(page(&view), ["0", "1", "2"]);
}

#[test]
fn scrolling_a_short_or_empty_log_does_nothing() {
    for count in [0, 2] {
        let mut view = view_with(0..count, 100);
        view.scroll_up(1);
        view.scroll_down(1);
        assert!(!view.is_paused());
        assert_eq!(page(&view).len(), count);
    }
}

#[test]
fn a_paused_page_loses_only_lines_dropped_from_memory() {
    let mut view = view_with(0..10, 10);
    view.toggle_pause();
    push_lines(&mut view, 10..18);
    assert_eq!(page(&view), ["8", "9"]);
    push_lines(&mut view, 18..30);
    assert!(page(&view).is_empty());
    view.scroll_down(1);
    assert_eq!(page(&view), ["20", "21", "22"]);
}

#[test]
fn scrolling_visits_only_lines_the_filter_shows() {
    let mut view = view_with(0..50, 100);
    set_text(&mut view, "5");
    assert_eq!(page(&view), ["25", "35", "45"]);
    view.scroll_up(1);
    assert_eq!(page(&view), ["15", "25", "35"]);
    set_text(&mut view, "");
    assert_eq!(page(&view), ["33", "34", "35"]);
}

#[test]
fn the_filter_draft_is_bounded_and_applied_only_when_accepted() {
    let mut view = view_with(0..10, 100);
    view.start_editing(Prompt::Include);
    "77".chars().for_each(|character| view.type_character(character));
    view.erase_character();
    assert_eq!(page(&view), ["7", "8", "9"]);
    view.accept_draft();
    assert_eq!(page(&view), ["7"]);
    view.start_editing(Prompt::Include);
    (0..1000).for_each(|_| view.type_character('x'));
    assert_eq!(view.draft().unwrap().text.len(), 200);
    view.cancel_draft();
    assert_eq!(view.spec().include, "7");
}

#[test]
fn scrolling_back_does_not_count_old_lines_as_new() {
    let mut view = view_with(0..100, 1000);
    view.scroll_to_oldest();
    assert_eq!(view.new_lines(), 0);
    push_lines(&mut view, 100..103);
    view.scroll_down(5);
    assert_eq!(view.new_lines(), 3);
}

#[test]
fn new_lines_are_counted_through_the_filter() {
    let mut view = view_with(0..10, 1000);
    set_text(&mut view, "5");
    view.toggle_pause();
    push_lines(&mut view, 10..30);
    assert_eq!(view.new_lines(), 2);
    set_text(&mut view, "");
    assert_eq!(view.new_lines(), 20);
    view.change_filter(FilterSpec::cycle_level);
    assert_eq!(view.new_lines(), 0);
}

#[test]
fn new_lines_are_counted_after_they_left_the_memory() {
    let mut view = view_with(0..10, 10);
    view.toggle_pause();
    push_lines(&mut view, 10..100);
    assert_eq!(view.new_lines(), 90);
}

#[test]
fn scrolling_up_after_the_paused_lines_were_dropped_shows_the_oldest_kept_ones() {
    let ways_up: [fn(&mut View); 3] =
        [|view| view.scroll_up(1), |view| view.scroll_up(view.page_height), View::scroll_to_oldest];
    for (new_lines, left_on_page) in [(18, 2), (40, 0)] {
        for go_up in ways_up {
            let mut view = view_with(0..10, 10);
            view.toggle_pause();
            push_lines(&mut view, 10..new_lines);
            assert_eq!(page(&view).len(), left_on_page);
            go_up(&mut view);
            let oldest = new_lines - 10;
            assert_eq!(page(&view), [oldest, oldest + 1, oldest + 2].map(|number| number.to_string()));
            assert!(view.is_paused());
            assert_eq!(view.new_lines(), new_lines - 10);
        }
    }
}

#[test]
fn scrolling_up_keeps_a_short_frozen_page() {
    let mut view = view_with(0..1, 100);
    view.toggle_pause();
    push_lines(&mut view, 1..5);
    view.scroll_up(1);
    assert_eq!(page(&view), ["0"]);
}

#[test]
fn an_invalid_expression_is_explained_and_changes_nothing() {
    let mut view = view_with(0..10, 100);
    set_text(&mut view, "7");
    view.change_filter(|spec| spec.syntax = Syntax::Regex);
    view.start_editing(Prompt::Exclude);
    view.type_character('(');
    view.accept_draft();
    assert!(view.error().unwrap().contains("unclosed group"));
    assert_eq!(view.draft().unwrap().text, "(");
    assert_eq!(view.spec().exclude, "");
    assert_eq!(page(&view), ["7"]);

    view.clear_messages();
    view.erase_character();
    view.accept_draft();
    assert!(view.error().is_none() && view.draft().is_none());
}

#[test]
fn a_plain_text_that_is_no_expression_keeps_the_syntax() {
    let mut view = view_with(0..3, 100);
    set_text(&mut view, "(");
    view.change_filter(|spec| spec.syntax = Syntax::Regex);
    assert!(view.error().is_some());
    assert_eq!(view.spec().syntax, Syntax::Text);
}

fn push_texts(view: &mut View, texts: &[&str]) {
    texts.iter().for_each(|text| view.push(LogEntry::from_line(0, text.as_bytes())));
}

fn current(view: &View) -> Option<String> {
    view.page().find(|row| row.is_current).map(|row| row.entry.to_string())
}

#[test]
fn jumps_make_the_target_visible_and_current() {
    let mut view = view_with(0..20, 100);
    push_texts(&mut view, &["ERROR a"]);
    push_lines(&mut view, 20..40);
    push_texts(&mut view, &["ERROR b"]);
    view.jump(Target::Error, Direction::Older);
    assert_eq!(current(&view).as_deref(), Some("ERROR b"));
    assert!(view.is_paused());
    push_lines(&mut view, 40..50);
    view.jump(Target::Error, Direction::Older);
    assert_eq!(page(&view), ["19", "ERROR a", "20"]);
    view.jump(Target::Error, Direction::Older);
    assert!(view.message().unwrap().contains("no further error"));
    view.jump(Target::Error, Direction::Newer);
    assert_eq!(current(&view).as_deref(), Some("ERROR b"));
    view.scroll_to_newest();
    assert_eq!(current(&view), None);
}

#[test]
fn the_current_line_moves_and_can_be_bookmarked() {
    let mut view = view_with(0..10, 100);
    view.move_current(Direction::Older);
    assert_eq!(current(&view).as_deref(), Some("9"));
    (0..4).for_each(|_| view.move_current(Direction::Older));
    assert_eq!(current(&view).as_deref(), Some("5"));
    view.toggle_bookmark();
    view.scroll_to_newest();
    view.jump(Target::Bookmark, Direction::Older);
    assert_eq!(current(&view).as_deref(), Some("5"));
    assert!(view.page().any(|row| row.is_bookmarked));
    view_with(0..0, 10).move_current(Direction::Newer);
}

#[test]
fn matches_can_be_visited_among_all_lines() {
    let mut view = view_with(0..30, 100);
    set_text(&mut view, "5");
    view.change_filter(|spec| spec.others = spec.others.toggled());
    assert_eq!(page(&view), ["27", "28", "29"]);
    view.jump(Target::Match, Direction::Older);
    assert_eq!(current(&view).as_deref(), Some("25"));
}

#[test]
fn a_paused_page_stays_when_the_order_changes() {
    let mut view = view_with(0..0, 100);
    push_texts(&mut view, &["2026-03-04 10:00:02 b", "2026-03-04 10:00:01 a", "2026-03-04 10:00:03 c"]);
    view.toggle_pause();
    view.toggle_order();
    let order: Vec<String> = page(&view).iter().map(|line| line[20..].to_string()).collect();
    assert_eq!(order, ["a", "b", "c"]);
    assert!(view.is_paused());
}

#[test]
fn groups_lead_to_a_filter_for_similar_lines() {
    let mut view = view_with(0..0, 100);
    push_texts(&mut view, &["took 1 ms", "ready", "took 22 ms"]);
    view.open_groups();
    view.accept_page();
    assert_eq!(page(&view), ["took 1 ms", "took 22 ms"]);
    view.change_filter(FilterSpec::clear_content);
    assert_eq!(page(&view).len(), 3);
}

#[test]
fn field_rules_and_columns_are_typed() {
    let mut view = view_with(0..0, 100);
    push_texts(&mut view, &[r#"{"msg":"a","status":500}"#, r#"{"msg":"b","status":200}"#]);
    let submit = |view: &mut View, prompt, text: &str| {
        view.start_editing(prompt);
        while !view.draft().unwrap().text.is_empty() {
            view.erase_character();
        }
        text.chars().for_each(|character| view.type_character(character));
        view.accept_draft();
    };
    submit(&mut view, Prompt::FieldRule, "status=500");
    assert_eq!(page(&view), ["a"]);
    submit(&mut view, Prompt::FieldRule, "status");
    assert!(view.error().unwrap().contains("NAME=VALUE") && view.draft().is_some());
    submit(&mut view, Prompt::Columns, "status, ms");
    assert_eq!(view.columns, ["status", "ms"]);
}

#[test]
fn the_shown_lines_are_written_to_a_new_file() {
    let mut view = view_with(0..3, 100);
    let path = std::env::temp_dir().join(format!("river-logs-view-{}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    set_text(&mut view, "1");
    view.start_editing(Prompt::Export);
    assert!(view.draft().unwrap().text.starts_with("river-logs-"));
    while !view.draft().unwrap().text.is_empty() {
        view.erase_character();
    }
    path.to_str().unwrap().chars().for_each(|character| view.type_character(character));
    view.accept_draft();
    let written = std::fs::read_to_string(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(written, "app | 1\n");
    assert!(view.message().unwrap().starts_with("1 records written"));
}
