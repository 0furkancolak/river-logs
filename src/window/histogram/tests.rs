use super::*;

#[test]
fn lengths_are_written_in_their_largest_unit() {
    let lengths = [250, 1000, 30_000, 60_000, 300_000, 10_800_000, 172_800_000].map(describe_length);
    assert_eq!(lengths, ["250 ms", "second", "30 s", "minute", "5 min", "3 h", "2 d"]);
}
