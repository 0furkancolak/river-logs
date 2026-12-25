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
    assert_eq!(store.shown_before(store.position_of(15).unwrap()), 1);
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

fn push_text(store: &mut LogStore, source: SourceId, text: &str, received: Millis) {
    store.push_at(LogEntry::from_line(source, text.as_bytes()), received);
}

#[test]
fn a_joined_line_changes_what_the_filter_decides() {
    let mut store = LogStore::new(including("main.java"), 10);
    push_text(&mut store, 0, "ERROR failed", 0);
    push_text(&mut store, 1, "ERROR other", 0);
    assert_eq!(store.shown_len(), 0);
    push_text(&mut store, 0, "  at Main.java:7", 0);
    assert_eq!(shown(&store), ["ERROR failed"]);
    assert_eq!(store.entries.len(), 2);

    // The same while a new filter is still being applied to older records.
    let refilter = store.prepare(including("run"));
    push_text(&mut store, 1, "  at run", 0);
    store.apply(refilter.run());
    assert_eq!(shown(&store), ["ERROR other"]);
}

#[test]
fn lines_stay_apart_on_request() {
    let mut store = store_with(0..0, 10);
    store.set_joining(Joining::SingleLines);
    push_text(&mut store, 0, "ERROR failed", 0);
    push_text(&mut store, 0, "  at Main.java:7", 0);
    assert_eq!(store.shown_len(), 2);
}

#[test]
fn records_can_be_sorted_by_time() {
    let mut store = store_with(0..0, 4);
    for (source, clock) in [(0, "10:00:05"), (1, "10:00:01"), (0, "10:00:07"), (1, "10:00:06")] {
        push_text(&mut store, source, &format!("2026-03-04 {clock} x"), 0);
    }
    let clocks = |store: &LogStore| -> Vec<String> {
        shown(store).iter().map(|line| line[17..19].to_string()).collect()
    };
    assert_eq!(clocks(&store), ["05", "01", "07", "06"]);
    store.set_order(Order::Time);
    assert_eq!(clocks(&store), ["01", "05", "06", "07"]);
    // The oldest arrival is dropped from the middle, and the late line goes to its place.
    push_text(&mut store, 1, "2026-03-04 10:00:03 x", 0);
    assert_eq!(clocks(&store), ["01", "03", "06", "07"]);
    store.set_filter(including(""));
    assert_eq!(clocks(&store), ["01", "03", "06", "07"]);
    store.set_order(Order::Arrival);
    assert_eq!(clocks(&store), ["01", "07", "06", "03"]);
}

#[test]
fn a_filter_result_follows_an_order_that_changed_meanwhile() {
    let mut store = store_with(0..0, 4);
    push_text(&mut store, 0, "2026-03-04 10:00:05 late", 0);
    push_text(&mut store, 1, "2026-03-04 10:00:01 early", 0);
    let refilter = store.prepare(including("a"));
    store.set_order(Order::Time);
    store.apply(refilter.run());
    assert_eq!(shown(&store), ["2026-03-04 10:00:01 early", "2026-03-04 10:00:05 late"]);
}

#[test]
fn lines_without_a_stamp_continue_from_the_last_one() {
    let mut store = store_with(0..0, 10);
    push_text(&mut store, 0, "before any stamp", 900);
    push_text(&mut store, 0, "1970-01-01 00:00:10 stamped", 1_000);
    push_text(&mut store, 0, "after", 1_500);
    push_text(&mut store, 1, "other source", 1_500);
    store.push_at(LogEntry::notice(0, "command ended"), 1_600);
    let moments: Vec<Millis> = store.entries.iter().map(|entry| entry.moment).collect();
    assert_eq!(moments, [900, 10_000, 10_500, 1_500, 1_600]);
}

#[test]
fn the_timeline_also_counts_records_outside_the_range() {
    let mut store = store_with(0..0, 10);
    (0..5).for_each(|number| push_text(&mut store, 0, "x", number));
    let time_range = Some(crate::filter::TimeRange { from: 1, to: 2 });
    store.set_filter(Filter::compile(FilterSpec { time_range, ..FilterSpec::default() }).unwrap());
    push_text(&mut store, 0, "x", 9);
    assert_eq!((store.shown_len(), store.severities().count()), (2, 6));
    store.max_lines = 6;
    push_text(&mut store, 0, "x", 10);
    assert_eq!((store.shown_len(), store.severities().count()), (2, 6));
}

#[test]
fn jumps_between_errors_matches_and_bookmarks() {
    let mut store = store_with(0..0, 6);
    for text in ["a", "ERROR b", "c", "FATAL d", "e", "f"] {
        push_text(&mut store, 0, text, 0);
    }
    let at = |store: &LogStore, index| store.shown_position(index);
    let find = |store: &LogStore, target, from, direction| store.find_shown(target, from, direction);
    assert_eq!(find(&store, Target::Error, None, Direction::Older), Some(3));
    assert_eq!(find(&store, Target::Error, at(&store, 3), Direction::Older), Some(1));
    assert_eq!(find(&store, Target::Error, at(&store, 1), Direction::Older), None);
    assert_eq!(find(&store, Target::Error, at(&store, 1), Direction::Newer), Some(3));
    assert_eq!(find(&store, Target::Match, None, Direction::Newer), None);

    store.toggle_bookmark(0);
    store.toggle_bookmark(4);
    store.toggle_bookmark(99);
    assert_eq!(store.bookmark_count(), 2);
    assert_eq!(find(&store, Target::Bookmark, at(&store, 4), Direction::Older), Some(0));
    push_text(&mut store, 0, "g", 0);
    assert_eq!(store.bookmark_count(), 1);
    store.toggle_bookmark(4);
    assert_eq!(store.bookmark_count(), 0);
}
