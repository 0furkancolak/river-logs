use super::*;

const SHORT_RUN: Duration = Duration::from_millis(10);

#[test]
fn delays_grow_up_to_the_limit() {
    let mut backoff = Backoff::new();
    let delays: Vec<u64> = (0..8).map(|_| backoff.delay_after(SHORT_RUN).as_secs()).collect();
    assert_eq!(delays, [1, 2, 4, 8, 16, 32, 60, 60]);
}

#[test]
fn a_healthy_run_starts_over() {
    let mut backoff = Backoff::new();
    backoff.delay_after(SHORT_RUN);
    backoff.delay_after(SHORT_RUN);
    assert_eq!(backoff.delay_after(HEALTHY_RUN), FIRST_DELAY);
    assert_eq!(backoff.delay_after(SHORT_RUN), FIRST_DELAY * 2);
}
