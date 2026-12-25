use super::*;

fn build(moments: &[Millis], max_bars: usize, span: Option<Millis>) -> Timeline {
    Timeline::build(moments.iter().map(|moment| (*moment, Severity::Info)), max_bars, span).unwrap()
}

fn totals(timeline: &Timeline) -> Vec<usize> {
    timeline.bars.iter().map(|bar| bar.total()).collect()
}

#[test]
fn counts_records_in_even_bars() {
    let timeline = build(&[1_200, 1_900, 3_100, 5_999], 10, None);
    assert_eq!((timeline.start, timeline.step), (1_000, SECOND));
    assert_eq!(totals(&timeline), [2, 0, 1, 0, 1]);
    assert_eq!(timeline.end(), 6_000);
}

#[test]
fn never_uses_more_bars_than_allowed() {
    for length in [0, 1, 999, 60_001, 86_400_000, 400 * DAY, 100_000 * DAY] {
        for max_bars in [1, 2, 7, 120] {
            let timeline = build(&[77, 77 + length], max_bars, None);
            assert!(
                timeline.bars.len() <= max_bars.max(2),
                "{length} in {max_bars}: {}",
                timeline.bars.len()
            );
            assert_eq!(totals(&timeline).iter().sum::<usize>(), 2);
        }
    }
}

#[test]
fn a_span_keeps_only_the_newest_part() {
    let timeline = build(&[0, 50_000, 59_000, 60_000], 100, Some(10_000));
    assert_eq!(timeline.start, 50_000);
    assert_eq!(totals(&timeline).iter().sum::<usize>(), 3);
}

#[test]
fn shares_and_moments_match() {
    let timeline = build(&[0, 9_500], 12, None);
    assert_eq!(timeline.moment_at(0.5), 5_000);
    assert_eq!(timeline.share_of(5_000), 0.5);
    assert_eq!(timeline.moment_at(7.0), timeline.end());
    assert_eq!(timeline.bar_at(1.0).unwrap(), (9_000, timeline.bars[9]));
    assert_eq!(timeline.bar_at(0.0).unwrap().1.total(), 1);
}

#[test]
fn nothing_has_no_timeline() {
    assert_eq!(Timeline::build(std::iter::empty(), 10, None), None);
}

#[test]
fn every_level_has_a_severity() {
    let severities = [Some(Level::Fatal), Some(Level::Warn), Some(Level::Info), Some(Level::Trace), None];
    let expected = [Severity::Error, Severity::Warning, Severity::Info, Severity::Other, Severity::Other];
    assert_eq!(severities.map(Severity::of), expected);
}
