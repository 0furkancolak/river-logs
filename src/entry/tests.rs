use super::*;

fn shown(line: &str) -> String {
    LogEntry::from_line(0, line.as_bytes()).to_string()
}

fn level_of(line: &str) -> Option<Level> {
    LogEntry::from_line(0, line.as_bytes()).level
}

#[test]
fn shows_time_level_and_message_of_json_lines() {
    let cases = [
        (
            r#"{"time":"2026-01-02T03:04:05Z","level":"info","msg":"ready","port":80}"#,
            "2026-01-02T03:04:05Z INFO  ready",
        ),
        (r#"{"@timestamp":"now","severity":"WARNING","message":"slow"}"#, "now WARN  slow"),
        (r#"{"level":50,"time":1700000000123,"msg":"pino"}"#, "2023-11-14T22:13:20.123Z ERROR pino"),
        (r#"{"timestamp":"t","level":"DEBUG","fields":{"message":"tracing"}}"#, "t DEBUG tracing"),
        (r#"{"msg":"only a message"}"#, "only a message"),
        (r#"{"level":"odd","msg":"unknown level"}"#, "odd   unknown level"),
        (r#"{"level":3,"msg":"syslog"}"#, "3     syslog"),
        (r#"{"level":null,"msg":"no level"}"#, "no level"),
        (r#"{"level":3,"severity":"alert","msg":"known one wins"}"#, "FATAL known one wins"),
    ];
    for (line, expected) in cases {
        assert_eq!(shown(line), expected);
    }
}

#[test]
fn leaves_other_lines_as_they_are() {
    let lines = [
        "2026-01-02 ERROR plain",
        r#"{"level":"info","msg":"cut"#,
        "[1, 2]",
        "{}",
        r#"{"user":"no message","level":"error"}"#,
        "",
    ];
    for line in lines {
        assert_eq!(shown(line), line);
    }
}

#[test]
fn cleans_control_sequences_hidden_in_json_escapes() {
    let line = r#"{"time":"\u001b]0;x\u0007t","msg":"\u001b[2Jfirst\nsecond"}"#;
    assert_eq!(shown(line), "t first second");
}

#[test]
fn accepts_invalid_utf8() {
    assert_eq!(LogEntry::from_line(0, b"a\xffb").to_string(), "a\u{fffd}b");
}

#[test]
fn deeply_nested_json_is_plain_text() {
    let line = format!("{{\"msg\":{}", "[".repeat(10_000));
    assert_eq!(shown(&line), line);
}

#[test]
fn finds_levels_for_the_filter() {
    let cases = [
        ("2026-01-02T03:04:05.678Z [WARN] disk", Some(Level::Warn)),
        ("ERROR: failed", Some(Level::Error)),
        ("kernel: CRIT disk", Some(Level::Fatal)),
        ("<0> EMERG halt", Some(Level::Fatal)),
        (r#"{"level":"alert","msg":"a"}"#, Some(Level::Fatal)),
        (r#"{"level":"emergency","msg":"a"}"#, Some(Level::Fatal)),
        (r#"{"level":"crit","msg":"a"}"#, Some(Level::Fatal)),
        ("time=2026-01-02T03:04:05Z level=warn msg=\"no ERROR here\"", Some(Level::Warn)),
        ("ts=1 Level: \"error\" x", Some(Level::Error)),
        ("severity=critical", Some(Level::Fatal)),
        (r#"{"level":"debug","msg":"cut"#, Some(Level::Debug)),
        ("sublevel=error", None),
        ("level error", None),
        ("level=3 INFO x", Some(Level::Info)),
        ("an error in prose", None),
        ("ERRORS counted", None),
        (r#"{"level":"error","code":1}"#, Some(Level::Error)),
        (r#"{"level":3,"msg":"syslog scale"}"#, None),
    ];
    for (line, level) in cases {
        assert_eq!(level_of(line), level, "line {line:?}");
    }
    assert_eq!(level_of(&format!("{}ERROR", "word ".repeat(16))), None);
}

#[test]
fn formats_epoch_numbers_in_every_unit() {
    let expected = Some("2024-02-29T12:34:56.500Z".to_string());
    for number in [1709210096.5, 1709210096500.0, 1709210096500000.0, 1709210096500000000.0] {
        assert_eq!(timestamp::format_epoch(number), expected);
    }
    assert_eq!(timestamp::format_epoch(0.0).as_deref(), Some("1970-01-01T00:00:00.000Z"));
    assert_eq!(timestamp::format_epoch(4107542399.0).as_deref(), Some("2100-02-28T23:59:59.000Z"));
    assert_eq!(timestamp::format_epoch(4107542400.0).as_deref(), Some("2100-03-01T00:00:00.000Z"));
    assert_eq!(timestamp::format_epoch(-1.0), None);
    assert_eq!(timestamp::format_epoch(1e30), None);
}

#[test]
fn keeps_every_field_of_json_lines() {
    let line = r#"{"msg":"m","code":7,"http":{"status":503},"stack":"a\n\tb\u001b[2J","x":null}"#;
    let entry = LogEntry::from_line(0, line.as_bytes());
    let fields: Vec<(&str, &str)> =
        entry.fields.iter().map(|field| (field.name.as_str(), field.value.as_str())).collect();
    let mut expected =
        [("code", "7"), ("http", r#"{"status":503}"#), ("msg", "m"), ("stack", "a\n    b"), ("x", "null")];
    let mut sorted = fields.clone();
    sorted.sort();
    expected.sort();
    assert_eq!(sorted, expected);
    assert!(LogEntry::from_line(0, b"plain").fields.is_empty());
    assert_eq!(LogEntry::from_line(0, br#"{"a":1}"#).fields.len(), 1);
}
