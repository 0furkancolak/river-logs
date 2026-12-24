use super::*;

#[test]
fn keeps_ordinary_text() {
    let text = "ığdır [31m] {\"a\": 1} 日本 🦀";
    assert_eq!(strip_controls(text), text);
}

#[test]
fn removes_escape_sequences() {
    let cases = [
        ("\u{1b}[1;31mred\u{1b}[0m", "red"),
        ("a\u{1b}[2J\u{1b}[Hb", "ab"),
        ("\u{1b}]0;title\u{7}after", "after"),
        ("\u{1b}]8;;http://x\u{1b}\\link\u{1b}]8;;\u{1b}\\", "link"),
        ("\u{1b}Pdevice\u{1b}\\x", "x"),
        ("\u{1b}(Bplain\u{1b}7\u{1b}c", "plain"),
        ("\u{9b}31mred\u{9d}0;title\u{9c}!", "red!"),
        ("cut\u{1b}", "cut"),
        ("cut\u{1b}[12", "cut"),
    ];
    for (raw, clean) in cases {
        assert_eq!(strip_controls(raw), clean, "input {raw:?}");
    }
}

#[test]
fn text_after_an_unterminated_string_stays_visible() {
    let cases = [
        ("\u{1b}]0;unterminated ERROR hidden text", "0;unterminated ERROR hidden text"),
        ("a\u{9d}b\u{9d}c", "abc"),
        ("\u{1b}Pq\u{1b}[2J\u{7}x", "qx"),
    ];
    for (raw, clean) in cases {
        assert_eq!(strip_controls(raw), clean, "input {raw:?}");
    }
}

#[test]
fn a_broken_sequence_does_not_swallow_the_next_one() {
    assert_eq!(strip_controls("\u{1b}\u{1b}[31mx\u{1b}[3\u{1b}[0my"), "xy");
    assert_eq!(strip_controls("\u{1b}]0;t\u{1b}[31mred"), "0;tred");
}

#[test]
fn replaces_tabs_and_line_breaks_and_drops_other_controls() {
    assert_eq!(strip_controls("a\tb\nc\rd\u{8}\u{0}\u{7f}e"), "a    b cde");
}
