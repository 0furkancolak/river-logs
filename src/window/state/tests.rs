use super::*;

fn state_with(lines: std::ops::Range<usize>, max_lines: usize) -> WindowState {
    let filter = Filter::compile(FilterSpec::default()).unwrap();
    let mut state = WindowState::new(vec!["api".into(), "web".into()], filter, max_lines);
    push_lines(&mut state, lines);
    state
}

fn push_lines(state: &mut WindowState, lines: std::ops::Range<usize>) {
    lines.for_each(|number| state.store.push(LogEntry::from_line(number % 2, number.to_string().as_bytes())));
}

fn apply_wanted_filter(state: &mut WindowState) {
    state.store.set_filter(Filter::compile(state.wanted_filter.clone()).unwrap());
}

#[test]
fn copies_the_selected_lines_with_their_sources() {
    let mut state = state_with(0..10, 100);
    assert_eq!(state.selected_text(), "");
    state.select(4, Select::Replace);
    assert_eq!(state.selected_text(), "api | 4");
    state.select(2, Select::Extend);
    assert_eq!(state.selected_text(), "api | 2\nweb | 3\napi | 4");
    state.select(5, Select::Extend);
    assert_eq!(state.selected_text(), "api | 4\nweb | 5");
    state.select_all();
    assert_eq!(state.selected_count(), 10);
}

#[test]
fn selecting_pauses_and_counts_new_lines() {
    let mut state = state_with(0..3, 100);
    state.select(0, Select::Replace);
    push_lines(&mut state, 3..5);
    assert!(state.is_paused());
    assert_eq!(state.store.new_lines(), 2);
    state.resume();
    assert_eq!(state.store.new_lines(), 0);
}

#[test]
fn hidden_sources_are_neither_shown_nor_copied() {
    let mut state = state_with(0..6, 100);
    state.select_all();
    state.toggle_source(1);
    apply_wanted_filter(&mut state);
    assert_eq!(state.selected_text(), "api | 0\napi | 2\napi | 4");
    state.toggle_source(1);
    apply_wanted_filter(&mut state);
    assert_eq!(state.selected_count(), 6);
}

#[test]
fn keys_move_and_extend_the_selection_within_the_shown_lines() {
    let mut state = state_with(0..10, 100);
    assert_eq!(state.move_selection(Direction::Older, 1, Select::Replace), Some(9));
    assert_eq!(state.move_selection(Direction::Older, 1, Select::Replace), Some(8));
    assert_eq!(state.move_selection(Direction::Newer, 50, Select::Replace), Some(9));
    assert_eq!(state.move_selection(Direction::Older, 2, Select::Extend), Some(7));
    assert_eq!(state.selected_count(), 3);
    assert_eq!(state.move_selection(Direction::Older, 50, Select::Replace), Some(0));
    assert_eq!(state_with(0..0, 10).move_selection(Direction::Older, 1, Select::Replace), None);
}

#[test]
fn a_selection_survives_dropped_and_filtered_lines() {
    let mut state = state_with(0..10, 10);
    state.shows_details = true;
    state.select(0, Select::Replace);
    state.select(3, Select::Extend);
    push_lines(&mut state, 10..12);
    assert_eq!(state.selected_text(), "api | 2\nweb | 3");
    assert_eq!(state.detailed_entry().unwrap().to_string(), "3");
    push_lines(&mut state, 12..40);
    assert_eq!(state.selected_text(), "");
    assert!(state.detailed_entry().is_none());
    assert_eq!(state.move_selection(Direction::Newer, 1, Select::Replace), Some(1));
}

#[test]
fn details_belong_to_the_line_chosen_last() {
    let mut state = state_with(0..5, 10);
    state.select(1, Select::Replace);
    assert!(state.detailed_entry().is_none());
    state.shows_details = true;
    state.select(3, Select::Extend);
    assert_eq!(state.detailed_entry().unwrap().to_string(), "3");
    state.clear_selection();
    assert!(state.detailed_entry().is_none());
}
