use super::*;

fn view_with(lines: std::ops::Range<usize>, max_lines: usize) -> View {
    let mut view = View::new(&["app".into()], Filter::new("", None), max_lines);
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
    view.page().iter().map(|entry| entry.to_string()).collect()
}

#[test]
fn keeps_a_bounded_number_of_lines() {
    let view = view_with(0..100, 10);
    assert_eq!(view.entries.len(), 10);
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
    view.filter.set_text("5");
    assert_eq!(page(&view), ["25", "35", "45"]);
    view.scroll_up(1);
    assert_eq!(page(&view), ["15", "25", "35"]);
    view.clear_filter_text();
    assert_eq!(page(&view), ["33", "34", "35"]);
}

#[test]
fn the_filter_draft_is_bounded_and_applied_only_when_accepted() {
    let mut view = view_with(0..10, 100);
    view.start_editing();
    "77".chars().for_each(|character| view.type_character(character));
    view.erase_character();
    assert_eq!(page(&view), ["7", "8", "9"]);
    view.accept_draft();
    assert_eq!(page(&view), ["7"]);
    view.start_editing();
    (0..1000).for_each(|_| view.type_character('x'));
    assert_eq!(view.draft().unwrap().len(), MAX_FILTER_CHARS);
    view.cancel_draft();
    assert_eq!(view.filter().text(), "7");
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
    view.filter.set_text("5");
    view.toggle_pause();
    push_lines(&mut view, 10..30);
    assert_eq!(view.new_lines(), 2);
    view.clear_filter_text();
    assert_eq!(view.new_lines(), 20);
    view.cycle_level();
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
