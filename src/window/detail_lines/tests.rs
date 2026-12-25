use super::*;

#[test]
fn a_record_becomes_rows_of_its_texts_and_fields() {
    let mut entry = LogEntry::from_line(0, br#"{"msg":"failed","stack":"a\nb"}"#);
    entry.join(LogEntry::from_line(0, b"  at run"));
    let field = |number, text: &str, is_first| DetailLine::Field { number, text: text.into(), is_first };
    let expected = [
        DetailLine::Actions,
        DetailLine::Text("  at run".into()),
        field(0, "failed", true),
        field(1, "a", true),
        field(1, "b", false),
    ];
    assert_eq!(arrange(&entry, 80), expected);
}

#[test]
fn a_message_without_an_own_field_is_shown() {
    for line in ["plain", r#"{"fields":{"message":"plain"}}"#] {
        let entry = LogEntry::from_line(0, line.as_bytes());
        assert_eq!(arrange(&entry, 80)[1], DetailLine::Text("plain".into()), "line {line:?}");
    }
}

#[test]
fn long_texts_are_wrapped_and_bounded() {
    assert_eq!(wrap("abcdef", 4), ["abcd", "ef"]);
    assert_eq!(wrap("", 4), [""]);
    assert_eq!(wrap("日本語", 4), ["日本", "語"]);
    let rows = wrap(&"x".repeat(10_000), 10);
    assert_eq!(rows.len(), MAX_ROWS_PER_TEXT + 1);
    assert_eq!(rows.last().unwrap(), CUT_MARK);
}
