use super::*;
use crate::filter::FilterSpec;

fn including(text: &str) -> Filter {
    Filter::compile(FilterSpec { include: text.into(), ..FilterSpec::default() }).unwrap()
}

fn store_with(lines: std::ops::Range<usize>, max_lines: usize) -> LogStore {
    let mut store = LogStore::new(including(""), max_lines);
    push_lines(&mut store, lines);
    store
}

fn push_lines(store: &mut LogStore, lines: std::ops::Range<usize>) {
    lines.for_each(|number| {
        store.push(LogEntry::from_line(0, number.to_string().as_bytes()));
    });
}

fn shown(store: &LogStore) -> Vec<String> {
    (0..store.shown_len()).map(|index| store.shown_entry(index).unwrap().to_string()).collect()
}

#[test]
fn keeps_a_bounded_number_of_lines() {
    let store = store_with(0..100, 3);
    assert_eq!(shown(&store), ["97", "98", "99"]);
    assert_eq!(store.entries.len(), 3);
    assert!(store.has_dropped_lines());
    assert!(store.get(96).is_none());
    assert_eq!(store.get(97).unwrap().to_string(), "97");
}

#[test]
fn shown_lines_follow_the_filter_and_the_dropped_ones() {
    let mut store = store_with(0..30, 100);
    store.set_filter(including("5"));
    assert_eq!(shown(&store), ["5", "15", "25"]);
    assert_eq!(store.shown_before(15), 1);
    store.max_lines = store.entries.len();
    push_lines(&mut store, 30..36);
    assert_eq!(shown(&store), ["15", "25", "35"]);
}

#[test]
fn a_late_result_is_corrected_for_lines_that_came_and_went() {
    let mut store = store_with(0..10, 10);
    let refilter = store.prepare(including("5"));
    push_lines(&mut store, 10..17);
    store.apply(refilter.run());
    assert_eq!(shown(&store), ["15"]);

    let refilter = store.prepare(including("5"));
    push_lines(&mut store, 17..56);
    store.apply(refilter.run());
    assert_eq!(shown(&store), ["50", "51", "52", "53", "54", "55"]);
}

#[test]
fn new_lines_are_counted_through_the_filter_even_after_they_were_dropped() {
    let mut store = store_with(0..10, 10);
    store.count_new_lines();
    push_lines(&mut store, 10..100);
    store.count_new_lines();
    assert_eq!(store.new_lines(), 90);
    store.set_filter(including("95"));
    assert_eq!(store.new_lines(), 1);
    store.stop_counting();
    assert_eq!(store.new_lines(), 0);
}
