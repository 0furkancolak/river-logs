use super::*;

#[test]
fn a_record_is_shown_with_all_its_lines() {
    assert_eq!(bounded(["failed", "  at run\n  at main"].into_iter()), "failed\n  at run\n  at main");
    assert_eq!(bounded([""].into_iter()), "");
}

#[test]
fn long_texts_are_bounded_and_say_so() {
    let many_lines = "x\n".repeat(10_000);
    let shown = bounded(std::iter::once(many_lines.as_str()));
    assert_eq!(shown.lines().count(), MAX_LINES + 1);
    assert!(shown.ends_with(CUT_MARK));

    let long_line = "ç".repeat(MAX_CHARS + 1);
    let shown = bounded(std::iter::once(long_line.as_str()));
    assert_eq!(shown.chars().filter(|character| *character == 'ç').count(), MAX_CHARS);
    assert!(shown.ends_with(CUT_MARK));
}
