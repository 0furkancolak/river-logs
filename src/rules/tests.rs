use super::*;
use crate::filter::FilterSpec;

fn rule(pattern: &str, syntax: Syntax, color: Option<MarkColor>) -> RuleSpec {
    RuleSpec { pattern: pattern.into(), syntax, color }
}

#[test]
fn marks_do_not_overlap_and_the_search_wins() {
    let filter = Filter::compile(FilterSpec { include: "time".into(), ..FilterSpec::default() }).unwrap();
    let rules = [
        rule("timeout", Syntax::Text, Some(MarkColor::Red)),
        rule(r"\d+ ms", Syntax::Regex, None),
        rule("12", Syntax::Text, None),
    ];
    let marks = Highlighter::compile(&rules).unwrap().marks_in(&filter, "Timeout after 12 ms, 12 tries");
    let expected =
        [(0..4, Mark::Search), (14..19, Mark::Rule(MarkColor::Cyan)), (21..23, Mark::Rule(MarkColor::Green))];
    assert_eq!(marks, expected);
}

#[test]
fn broken_rules_are_explained() {
    assert!(Highlighter::compile(&[rule("(", Syntax::Regex, None)]).err().unwrap().contains("unclosed"));
    assert!(AlertWatch::compile(&[rule("", Syntax::Text, None)]).err().unwrap().contains("empty pattern"));
}

#[test]
fn alerts_wait_for_the_start_and_do_not_repeat_at_once() {
    let mut watch = AlertWatch::compile(&[rule("panic", Syntax::Text, None)]).unwrap();
    let line = LogEntry::from_line(0, b"kernel PANIC");
    let other = LogEntry::from_line(0, b"fine");
    let start = watch.started;
    let mut check = |entry: &LogEntry, seconds| watch.check_at(entry, start + Duration::from_secs(seconds));
    assert_eq!(check(&line, 1), None);
    assert_eq!(check(&other, 3), None);
    assert_eq!(check(&line, 3), Some(Alert::Signal));
    assert_eq!(check(&line, 5), Some(Alert::Count));
    assert_eq!(check(&LogEntry::notice(0, "panic"), 20), None);
    assert_eq!(check(&line, 20), Some(Alert::Signal));
}
