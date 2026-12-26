//! Follows a file by its path, through rotation and truncation.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::{Sink, SourceState, Stopped};

mod compressed;
mod identity;
mod open_log;
#[cfg(test)]
mod tests;

use open_log::{Interruption, OpenLog, Start};

const POLL_INTERVAL: Duration = Duration::from_millis(200);
/// How long a rotated file is still read after its replacement got content: 5 seconds.
const POLLS_AFTER_ROTATION: u32 = 25;

pub fn follow(path: PathBuf, initial_lines: usize, sink: &Sink) {
    if compressed::is_compressed(&path) {
        let _ = read_once(&path, initial_lines, sink);
        return;
    }
    let mut follower = Follower::new(path, initial_lines, sink);
    while follower.poll().is_ok() && sink.sleep(POLL_INTERVAL).is_ok() {}
}

/// A compressed file does not grow, so it is read to its end only once.
fn read_once(path: &Path, last_lines: usize, sink: &Sink) -> Result<(), Stopped> {
    sink.set_state(SourceState::Running);
    let result = compressed::deliver_last_lines(path, last_lines, sink);
    sink.set_state(SourceState::Ended);
    match result {
        Ok(()) => sink.notice("the compressed file ended"),
        Err(Interruption::Failed(error)) => sink.notice(&format!("{}: {error}", path.display())),
        Err(Interruption::Stopped) => Err(Stopped),
    }
}

struct Follower<'a> {
    path: PathBuf,
    sink: &'a Sink,
    start: Start,
    current: Option<OpenLog>,
    /// The file that was rotated away. Its writer may still have it open.
    rotated: Option<RotatedLog>,
    /// The last reported problem, so that each one is reported once.
    problem: Option<String>,
}

struct RotatedLog {
    log: OpenLog,
    polls_left: u32,
}

impl<'a> Follower<'a> {
    fn new(path: PathBuf, initial_lines: usize, sink: &'a Sink) -> Self {
        Self {
            path,
            sink,
            start: Start::LastLines(initial_lines),
            current: None,
            rotated: None,
            problem: None,
        }
    }

    fn poll(&mut self) -> Result<(), Stopped> {
        self.read_rotated()?;
        match self.read_current() {
            Ok(()) => {
                self.problem = None;
                self.sink.set_state(SourceState::Running);
                Ok(())
            }
            Err(Interruption::Stopped) => Err(Stopped),
            Err(Interruption::Failed(error)) => {
                self.sink.set_state(SourceState::Interrupted);
                if error.kind() == ErrorKind::NotFound {
                    // A file that appears later is new, so it is read in full.
                    self.start = Start::Beginning;
                }
                self.report(error.to_string())
            }
        }
    }

    fn read_current(&mut self) -> Result<(), Interruption> {
        if let Some(log) = &mut self.current {
            log.read_to_end(self.sink)?;
            if !self.was_replaced()? {
                return Ok(());
            }
            self.set_current_aside()?;
        }
        let mut log = OpenLog::open(&self.path, self.start)?;
        self.start = Start::Beginning;
        let result = log.read_to_end(self.sink);
        self.current = Some(log);
        result
    }

    /// An empty replacement does not count yet: until the writer reopens its log, it still
    /// writes to the renamed file.
    fn was_replaced(&self) -> io::Result<bool> {
        let Some(current) = &self.current else {
            return Ok(false);
        };
        let at_path = fs::metadata(&self.path)?;
        Ok(at_path.len() > 0 && !current.is_at(&self.path, &at_path)?)
    }

    fn set_current_aside(&mut self) -> Result<(), Interruption> {
        self.close_rotated()?;
        if let Some(mut log) = self.current.take() {
            // The writer may have added lines between the last read and the check.
            log.read_to_end(self.sink)?;
            self.rotated = Some(RotatedLog { log, polls_left: POLLS_AFTER_ROTATION });
        }
        Ok(())
    }

    fn read_rotated(&mut self) -> Result<(), Stopped> {
        let Some(rotated) = &mut self.rotated else {
            return Ok(());
        };
        rotated.polls_left -= 1;
        match rotated.log.read_to_end(self.sink) {
            Err(Interruption::Stopped) => Err(Stopped),
            Ok(()) if rotated.polls_left > 0 => Ok(()),
            // A file that is on its way out is not worth a notice when reading it fails.
            Ok(()) | Err(Interruption::Failed(_)) => self.close_rotated(),
        }
    }

    fn close_rotated(&mut self) -> Result<(), Stopped> {
        self.rotated.take().map_or(Ok(()), |mut rotated| rotated.log.deliver_unfinished_line(self.sink))
    }

    fn report(&mut self, problem: String) -> Result<(), Stopped> {
        if self.problem.as_ref() == Some(&problem) {
            return Ok(());
        }
        self.sink.notice(&format!("{}: {problem}, waiting for the file", self.path.display()))?;
        self.problem = Some(problem);
        Ok(())
    }
}
