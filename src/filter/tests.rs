use super::*;

fn accepts(filter: &Filter, line: &str) -> bool {
    filter.accepts(&LogEntry::from_line(0, line.as_bytes()))
}

#[test]
fn text_is_matched_without_case() {
    let filter = Filter::new("TimeOut", None);
    assert!(accepts(&filter, "request TIMEOUT"));
    assert!(accepts(&filter, r#"{"msg":"timeout"}"#));
    assert!(!accepts(&filter, "request done"));
}

#[test]
fn turkish_forms_of_i_match_each_other() {
    for (text, line) in [
        ("istanbul", "İSTANBUL"),
        ("ısparta", "ISPARTA"),
        ("ISPARTA", "ısparta"),
        ("İzmir", "izmir"),
        ("ŞİŞLİ", "şişli"),
    ] {
        assert!(accepts(&Filter::new(text, None), line), "{text} in {line}");
    }
}

#[test]
fn level_hides_lower_and_unknown_levels() {
    let filter = Filter::new("", Some(Level::Warn));
    assert!(accepts(&filter, "WARN a"));
    assert!(accepts(&filter, r#"{"level":"fatal","msg":"b"}"#));
    assert!(!accepts(&filter, "INFO c"));
    assert!(!accepts(&filter, "no level"));
}

#[test]
fn both_conditions_must_hold_except_for_notices() {
    let filter = Filter::new("disk", Some(Level::Error));
    assert!(accepts(&filter, "ERROR disk full"));
    assert!(!accepts(&filter, "ERROR network"));
    assert!(!accepts(&filter, "INFO disk ok"));
    assert!(filter.accepts(&LogEntry::notice(0, "command ended")));
}

#[test]
fn cycling_visits_every_level_and_returns_to_all() {
    let mut filter = Filter::new("", None);
    let mut visited = Vec::new();
    for _ in 0..=Level::ALL.len() {
        filter.cycle_level();
        visited.push(filter.min_level);
    }
    let expected: Vec<_> = Level::ALL.into_iter().map(Some).chain([None]).collect();
    assert_eq!(visited, expected);
}
