//! Runs an output so that it cannot keep the program alive.

use std::io;
use std::thread;
use std::time::{Duration, Instant};

#[cfg(test)]
mod tests;

const CHECK_INTERVAL: Duration = Duration::from_millis(50);
/// Time for the output to end by itself, for example to restore the terminal.
const GRACE: Duration = Duration::from_secs(1);

/// Runs `work` in its own thread. Once `must_end` is true the thread is abandoned after a short
/// wait, because writing to a pipe or reading from a closed terminal can block it forever.
pub fn run(
    must_end: impl Fn() -> bool,
    work: impl FnOnce() -> io::Result<()> + Send + 'static,
) -> io::Result<()> {
    let worker = thread::Builder::new().spawn(work)?;
    while !worker.is_finished() && !must_end() {
        thread::sleep(CHECK_INTERVAL);
    }
    let deadline = Instant::now() + GRACE;
    while !worker.is_finished() {
        if Instant::now() >= deadline {
            return Ok(());
        }
        thread::sleep(CHECK_INTERVAL);
    }
    worker.join().unwrap_or_else(|_| Err(io::Error::other("the output thread failed")))
}
