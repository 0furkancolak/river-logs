use super::*;

#[test]
fn returns_the_result_of_finished_work() {
    assert!(run(|| false, || Ok(())).is_ok());
    let failed = run(|| false, || Err(io::Error::other("broken")));
    assert_eq!(failed.unwrap_err().to_string(), "broken");
}

#[test]
fn lets_the_work_finish_shortly_after_the_end() {
    let work = || {
        thread::sleep(CHECK_INTERVAL * 2);
        Err(io::Error::other("still reported"))
    };
    assert!(run(|| true, work).is_err());
}

#[test]
fn abandons_work_that_hangs() {
    let started = Instant::now();
    let hang = || {
        loop {
            thread::park();
        }
    };
    assert!(run(|| true, hang).is_ok());
    assert!(started.elapsed() < GRACE * 5);
}
