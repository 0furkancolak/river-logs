use super::*;

#[test]
fn clocks_and_skipped_characters() {
    assert_eq!(clock_of(3_723_004), "01:02:03.004");
    assert_eq!(minute_clock(3_723_004), "01:02:03");
    assert_eq!((skip_chars("çay", 1), skip_chars("çay", 0), skip_chars("çay", 9)), ("ay", "çay", ""));
}

#[test]
fn keeps_only_the_clock_of_a_timestamp() {
    assert_eq!(clock("2026-03-04T23:34:03.120Z"), "23:34:03.120");
    assert_eq!(clock("2026-03-04 23:34:03.120456789"), "23:34:03.120");
    assert_eq!(clock("2026-03-04T23:34:03+03:00"), "23:34:03");
    assert_eq!(clock("10:00"), "10:00");
    assert_eq!(clock("2026-03-04"), "2026-03-04");
    assert_eq!(clock("yarın öğleden sonra"), "yarın öğlede");
    assert_eq!(clock(""), "");
}

#[test]
fn separates_thousands() {
    assert_eq!([0, 999, 1000, 1234567].map(count), ["0", "999", "1,000", "1,234,567"]);
}
