use super::*;

fn filter(spec: FilterSpec) -> Filter {
    Filter::compile(spec).unwrap()
}

fn including(text: &str) -> Filter {
    filter(FilterSpec { include: text.into(), ..FilterSpec::default() })
}

fn accepts(filter: &Filter, line: &str) -> bool {
    filter.accepts(&LogEntry::from_line(0, line.as_bytes()))
}

#[test]
fn text_is_matched_without_case() {
    let filter = including("TimeOut");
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
        assert!(accepts(&including(text), line), "{text} in {line}");
    }
}

#[test]
fn level_hides_lower_and_unknown_levels() {
    let filter = filter(FilterSpec { min_level: Some(Level::Warn), ..FilterSpec::default() });
    assert!(accepts(&filter, "WARN a"));
    assert!(accepts(&filter, r#"{"level":"fatal","msg":"b"}"#));
    assert!(!accepts(&filter, "INFO c"));
    assert!(!accepts(&filter, "no level"));
}

#[test]
fn every_condition_must_hold_except_for_notices() {
    let filter = filter(FilterSpec {
        include: "disk".into(),
        exclude: "test".into(),
        min_level: Some(Level::Error),
        ..FilterSpec::default()
    });
    assert!(accepts(&filter, "ERROR disk full"));
    assert!(!accepts(&filter, "ERROR network"));
    assert!(!accepts(&filter, "INFO disk ok"));
    assert!(!accepts(&filter, "ERROR disk full in TEST"));
    assert!(filter.accepts(&LogEntry::notice(0, "command ended")));
}

#[test]
fn a_hidden_source_shows_nothing_at_all() {
    let filter = filter(FilterSpec { hidden_sources: [1].into(), ..FilterSpec::default() });
    assert!(filter.accepts(&LogEntry::from_line(0, b"x")));
    assert!(!filter.accepts(&LogEntry::from_line(1, b"x")));
    assert!(!filter.accepts(&LogEntry::notice(1, "command ended")));
}

#[test]
fn regular_expressions_apply_to_both_patterns() {
    let filter = filter(FilterSpec {
        include: r"took \d{3,} ms$".into(),
        exclude: "^(health|metrics)".into(),
        syntax: Syntax::Regex,
        ..FilterSpec::default()
    });
    assert!(accepts(&filter, "query TOOK 1200 ms"));
    assert!(!accepts(&filter, "query took 12 ms"));
    assert!(!accepts(&filter, "health took 1200 ms"));
}

#[test]
fn special_characters_are_plain_in_text_patterns() {
    assert!(accepts(&including("a.c("), "xa.c(y"));
    assert!(!accepts(&including("a.c"), "abc"));
}

#[test]
fn broken_and_oversized_expressions_are_rejected_in_one_line() {
    for (text, reason) in [("(open", "unclosed group"), (r"(\w{1000}){1000}", "size limit")] {
        for (include, exclude) in [(text, ""), ("", text)] {
            let spec = FilterSpec {
                include: include.into(),
                exclude: exclude.into(),
                syntax: Syntax::Regex,
                ..FilterSpec::default()
            };
            let error = Filter::compile(spec).err().unwrap();
            assert!(error.contains(reason) && !error.contains('\n'), "{error}");
        }
    }
}

#[test]
fn fields_are_searched_only_on_request() {
    let line = r#"{"level":"info","msg":"done","status":503,"user":"Ayşe"}"#;
    let with_scope =
        |include: &str, scope| filter(FilterSpec { include: include.into(), scope, ..FilterSpec::default() });
    assert!(!accepts(&with_scope("ayşe", Scope::Line), line));
    for include in ["ayşe", "status=503", "done"] {
        assert!(accepts(&with_scope(include, Scope::AllFields), line), "{include}");
    }
    let excluding =
        FilterSpec { exclude: "status=5".into(), scope: Scope::AllFields, ..FilterSpec::default() };
    assert!(!accepts(&filter(excluding), line));
}

#[test]
fn cycling_visits_every_level_and_returns_to_all() {
    let mut spec = FilterSpec::default();
    let mut visited = Vec::new();
    for _ in 0..=Level::ALL.len() {
        spec.cycle_level();
        visited.push(spec.min_level);
    }
    let expected: Vec<_> = Level::ALL.into_iter().map(Some).chain([None]).collect();
    assert_eq!(visited, expected);
}

#[cfg(feature = "gui")]
#[test]
fn finds_the_places_to_mark_in_the_original_text() {
    let marked = |include: &str, syntax, text: &'static str| -> Vec<&str> {
        let spec = FilterSpec { include: include.into(), syntax, ..FilterSpec::default() };
        let ranges = Filter::compile(spec).unwrap().matches_in(text);
        ranges.into_iter().map(|range| &text[range]).collect()
    };
    assert_eq!(marked("error", Syntax::Text, "Error, then ERROR"), ["Error", "ERROR"]);
    assert_eq!(marked("istek", Syntax::Text, "İİ İSTEK ıstek ok"), ["İSTEK", "ıstek"]);
    assert_eq!(marked(r"\d+", Syntax::Regex, "ç 12 34"), ["12", "34"]);
    assert!(marked("x*", Syntax::Regex, "abc").is_empty());
    assert!(marked("", Syntax::Text, "abc").is_empty());
}
