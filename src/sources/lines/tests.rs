use super::*;

#[test]
fn joins_lines_split_across_chunks() {
    let mut splitter = LineSplitter::default();
    assert!(splitter.push(b"fir").is_empty());
    assert_eq!(splitter.push(b"st\nsecond\r\n\nthi"), [&b"first"[..], b"second", b""]);
    assert_eq!(splitter.finish().as_deref(), Some(&b"thi"[..]));
    assert_eq!(splitter.finish(), None);
}

#[test]
fn cuts_long_lines_and_recovers_on_the_next_one() {
    let mut splitter = LineSplitter::default();
    for _ in 0..10 {
        assert!(splitter.push(&[b'x'; MAX_LINE_BYTES]).is_empty());
        assert!(splitter.pending.len() <= MAX_LINE_BYTES);
    }
    let lines = splitter.push(b"tail\nnext\n");
    assert_eq!(lines[0].len(), MAX_LINE_BYTES + CUT_MARK.len());
    assert!(lines[0].ends_with(CUT_MARK.as_bytes()));
    assert_eq!(lines[1], b"next");
}

#[test]
fn skips_a_gap_of_nul_bytes_before_a_line() {
    let mut splitter = LineSplitter::default();
    for _ in 0..3 {
        assert!(splitter.push(&[0; MAX_LINE_BYTES]).is_empty());
    }
    assert_eq!(splitter.push(b"\0\0first\na\0b\n"), [&b"first"[..], b"a\0b"]);
}
