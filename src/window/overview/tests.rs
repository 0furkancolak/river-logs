use super::*;
use crate::entry::LogEntry;
use crate::filter::{Filter, FilterSpec};

#[test]
fn the_map_shows_where_errors_and_bookmarks_are() {
    let mut store = LogStore::new(Filter::compile(FilterSpec::default()).unwrap(), 1000);
    for number in 0..480 {
        let text = if number == 100 { "ERROR x".into() } else { format!("INFO {number}") };
        store.push(LogEntry::from_line(0, text.as_bytes()));
    }
    store.toggle_bookmark(479);
    let overview = Overview::build(&store, 50, Span::All);
    let marks: Vec<_> =
        overview.map.iter().enumerate().filter_map(|(place, mark)| Some((place, (*mark)?))).collect();
    assert_eq!(marks, [(50, MapMark::Error), (MAP_PLACES - 1, MapMark::Bookmark)]);
    assert!(overview.timeline.is_some());
}

#[test]
fn nothing_has_an_empty_overview() {
    let store = LogStore::new(Filter::compile(FilterSpec::default()).unwrap(), 10);
    let overview = Overview::build(&store, 50, Span::Hour);
    assert!(overview.timeline.is_none() && overview.map.iter().all(Option::is_none));
}
