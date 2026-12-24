use super::*;
use crate::filter::Syntax;

fn no_filter() -> Filter {
    Filter::compile(FilterSpec::default()).unwrap()
}

fn set_text(view: &mut View, text: &str) {
    view.change_filter(|spec| spec.include = text.into());
}

fn view_with(lines: std::ops::Range<usize>, max_lines: usize) -> View {
    let mut view = View::new(&["app".into()], no_filter(), max_lines);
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
    view.page().map(|entry| entry.to_string()).collect()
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
    view.start_editing(PatternKind::Include);
    "77".chars().for_each(|character| view.type_character(character));
    view.erase_character();
    assert_eq!(page(&view), ["7", "8", "9"]);
    view.accept_draft();
    assert_eq!(page(&view), ["7"]);
    view.start_editing(PatternKind::Include);
    (0..1000).for_each(|_| view.type_character('x'));
    assert_eq!(view.draft().unwrap().text.len(), MAX_PATTERN_CHARS);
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
    view.start_editing(PatternKind::Exclude);
    view.type_character('(');
    view.accept_draft();
    assert!(view.error().unwrap().contains("unclosed group"));
    assert_eq!(view.draft().unwrap().text, "(");
    assert_eq!(view.spec().exclude, "");
    assert_eq!(page(&view), ["7"]);

    view.clear_error();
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
