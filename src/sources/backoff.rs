//! Delays between restarts of a command.

use std::time::Duration;

#[cfg(test)]
mod tests;

const FIRST_DELAY: Duration = Duration::from_secs(1);
const LONGEST_DELAY: Duration = Duration::from_secs(60);
/// A command that ran this long counts as healthy, so its next restart is quick again.
const HEALTHY_RUN: Duration = Duration::from_secs(30);

pub struct Backoff {
    next: Duration,
}

impl Backoff {
    pub fn new() -> Self {
        Self { next: FIRST_DELAY }
    }

    pub fn delay_after(&mut self, run_time: Duration) -> Duration {
        if run_time >= HEALTHY_RUN {
            self.next = FIRST_DELAY;
        }
        let delay = self.next;
        self.next = (delay * 2).min(LONGEST_DELAY);
        delay
    }
}
