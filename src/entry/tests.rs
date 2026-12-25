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
    let entry_fields = entry.fields();
    let fields: Vec<(&str, &str)> =
        entry_fields.iter().map(|field| (field.name.as_str(), field.value.as_str())).collect();
    let mut expected =
        [("code", "7"), ("http", r#"{"status":503}"#), ("msg", "m"), ("stack", "a\n    b"), ("x", "null")];
    let mut sorted = fields.clone();
    sorted.sort();
    expected.sort();
    assert_eq!(sorted, expected);
    assert!(LogEntry::from_line(0, b"plain").fields().is_empty());
    assert_eq!(LogEntry::from_line(0, br#"{"a":1}"#).fields().len(), 1);
}

#[test]
fn finds_lower_case_levels_that_are_set_apart() {
    let cases = [
        ("warn: disk almost full", Some(Level::Warn)),
        ("2026-01-02 03:04:05 error: failed", Some(Level::Error)),
        ("2026-01-02T03:04:05Z warning: failed", Some(Level::Warn)),
        ("Jan  2 03:04:05 host app[7]: err: failed", Some(Level::Error)),
        ("2026/01/02 03:04:05 [error] 31#31: open() failed", Some(Level::Error)),
        ("connection error: refused", None),
        ("see the info: page", None),
    ];
    for (line, level) in cases {
        assert_eq!(level_of(line), level, "line {line:?}");
    }
}

fn stamp_of(line: &str) -> Option<String> {
    LogEntry::from_line(0, line.as_bytes()).stamp.map(timestamp::format_millis)
}

#[test]
fn reads_the_time_stamps_of_common_formats() {
    let cases = [
        ("2026-03-04T12:00:01.5Z x", "2026-03-04T12:00:01.500Z"),
        ("[2026-03-04 12:00:01,123456] x", "2026-03-04T12:00:01.123Z"),
        ("2026-03-04 02:00:01 +03:00 x", "2026-03-03T23:00:01.000Z"),
        ("2026-03-04T12:00:01-0130", "2026-03-04T13:30:01.000Z"),
        ("2026-03-04 12:00:01 -5 items", "2026-03-04T12:00:01.000Z"),
        ("2026/03/04 12:00:01 [error] x", "2026-03-04T12:00:01.000Z"),
        ("level=info time=\"2026-03-04T12:00:01Z\" msg=x", "2026-03-04T12:00:01.000Z"),
        ("10.0.0.1 - - [04/Mar/2026:12:00:01 +0100] \"GET /\"", "2026-03-04T11:00:01.000Z"),
        (r#"{"ts":1709210096.5,"msg":"x"}"#, "2024-02-29T12:34:56.500Z"),
        (r#"{"time":"2026-03-04T12:00:01Z","user":"no message"}"#, "2026-03-04T12:00:01.000Z"),
    ];
    for (line, expected) in cases {
        assert_eq!(stamp_of(line).as_deref(), Some(expected), "line {line:?}");
    }
    for line in
        ["", "plain", "2026-02-30 12:00:01", "2026-03-04", "2026-03-04 25:00:00", "20é6-03-04 12:00:01"]
    {
        assert_eq!(stamp_of(line), None, "line {line:?}");
    }
}

#[test]
fn a_stamp_without_a_year_is_the_latest_one_that_is_past() {
    let now = timestamp::parse("2026-03-04T12:00:00Z").unwrap();
    let read = |line| timestamp::find_in_line(line, now).map(timestamp::format_millis);
    assert_eq!(read("Mar  4 11:59:00 host x").as_deref(), Some("2026-03-04T11:59:00.000Z"));
    assert_eq!(read("Dec 31 23:59:59 host x").as_deref(), Some("2025-12-31T23:59:59.000Z"));
    assert_eq!(read("May be 12"), None);
}

/// Joins the lines like the outputs do and returns the number of lines of each record.
fn record_sizes(text: &str) -> Vec<usize> {
    let mut records: Vec<LogEntry> = Vec::new();
    for line in text.lines() {
        let line = LogEntry::from_line(0, line.as_bytes());
        match records.last_mut().filter(|record| line.continues(record)) {
            Some(record) => record.join(line),
            None => records.push(line),
        }
    }
    records.iter().map(|record| 1 + record.more.len()).collect()
}

#[test]
fn stack_traces_belong_to_their_record() {
    let java = "ERROR request failed\njava.lang.IllegalStateException: closed\n\tat app.Main.run(Main.java:7)\n\
                Caused by: java.io.IOException: reset\n\t... 12 more\nINFO next";
    assert_eq!(record_sizes(java), [5, 1]);
    let python = "ERROR request failed\nTraceback (most recent call last):\n  File \"a.py\", line 1\n    run()\n\
                  KeyboardInterrupt\nnext";
    assert_eq!(record_sizes(python), [5, 1]);
    let json = "config is {\n  \"a\": 1\n}\nnext";
    assert_eq!(record_sizes(json), [3, 1]);
}

#[test]
fn independent_lines_are_not_joined() {
    assert_eq!(record_sizes("INFO a\nValueError: b\nc"), [1, 1, 1]);
    assert_eq!(record_sizes("a\n  2026-03-04 12:00:01 b\n  {\"msg\":\"c\"}\n\nd"), [1, 1, 1, 1, 1]);
    let notice = LogEntry::notice(0, "command ended");
    assert!(!LogEntry::from_line(0, b"  indented").continues(&notice));
}

#[test]
fn a_record_is_bounded() {
    let endless = format!("start\n{}", "  more\n".repeat(700));
    assert_eq!(record_sizes(&endless), [501, 200]);
}

#[test]
fn leaves_the_leading_time_out_of_a_line() {
    let cases = [
        ("2026-03-04T12:00:01.5Z INFO x", "INFO x"),
        ("[2026-03-04 12:00:01,123] x", "x"),
        ("2026-03-04 12:00:01 UTC [31] LOG", "[31] LOG"),
        ("Mar  4 12:00:01 host x", "host x"),
        ("Marble", "Marble"),
        ("plain", "plain"),
        ("2026-03-04 12:00:01", "2026-03-04 12:00:01"),
    ];
    for (line, rest) in cases {
        assert_eq!(timestamp::without_stamp(line), rest, "line {line:?}");
    }
}

fn fields_of(line: &str) -> Vec<(String, String)> {
    let entry = LogEntry::from_line(0, line.as_bytes());
    entry.fields().iter().map(|field| (field.name.clone(), field.value.clone())).collect()
}

fn pairs(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    expected.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect()
}

#[test]
fn reads_the_fields_of_key_value_lines() {
    let line = r#"level=info route=/a?b=c empty= err="bağlantı \"koptu\"\nsonra" ok=true"#;
    let expected = [
        ("level", "info"),
        ("route", "/a?b=c"),
        ("empty", ""),
        ("err", "bağlantı \"koptu\"\nsonra"),
        ("ok", "true"),
    ];
    assert_eq!(fields_of(line), pairs(&expected));
    assert_eq!(LogEntry::from_line(0, line.as_bytes()).to_string(), line, "the look stays");
}

#[test]
fn key_value_pairs_follow_a_time_an_origin_and_a_level() {
    for line in [
        "status=200",
        "2026-03-04T12:00:01.5Z status=200",
        "2026-03-04 12:00:01 INFO  status=200",
        "[2026-03-04 12:00:01] [warn] status=200",
        "error: status=200",
        "Mar  4 12:00:01 web-1 nginx[12]: status=200",
        "Mar  4 12:00:01 web-1 nginx[12]: ERROR status=200 ",
    ] {
        assert_eq!(fields_of(line), pairs(&[("status", "200")]), "line {line:?}");
    }
}

#[test]
fn other_lines_have_no_key_value_fields() {
    for line in [
        "set a=b and go",
        "a=b then stop",
        "INFO request handled status=200",
        "  status=200",
        "a = b",
        "a==\"b",
        "a=\"open",
        "a=\"b\"c",
        "=b",
        "if(a)=b",
        "INFO",
        "",
    ] {
        assert_eq!(fields_of(line), pairs(&[]), "line {line:?}");
    }
}

#[test]
fn quoted_values_are_cleaned_and_unknown_escapes_stay() {
    assert_eq!(fields_of(r#"a="\u001b[31mred" b="\x41""#), pairs(&[("a", "red"), ("b", r"\x41")]));
}
