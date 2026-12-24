//! Follows a file by its path, through rotation and truncation.

use std::fs::{self, File, Metadata};
use std::io::{self, ErrorKind, Read, Seek, SeekFrom};
use std::os::unix::fs::{FileExt, MetadataExt};
use std::path::PathBuf;
use std::time::Duration;

use super::lines::LineSplitter;
use super::{Sink, Stopped};

#[cfg(test)]
mod tests;

const POLL_INTERVAL: Duration = Duration::from_millis(200);
const READ_BUFFER_BYTES: usize = 64 * 1024;

pub fn follow(path: PathBuf, initial_lines: usize, sink: &Sink) {
    let mut follower = Follower::new(path, initial_lines, sink);
    while follower.poll().is_ok() && sink.sleep(POLL_INTERVAL).is_ok() {}
}

/// Where reading starts in a newly opened file.
#[derive(Clone, Copy)]
enum Start {
    LastLines(usize),
    Beginning,
}

struct Follower<'a> {
    path: PathBuf,
    sink: &'a Sink,
    start: Start,
    current: Option<File>,
    position: u64,
    splitter: LineSplitter,
    /// The last reported problem, so that each one is reported once.
    problem: Option<String>,
}

/// Why reading was interrupted.
enum Interruption {
    Stopped,
    Failed(io::Error),
}

impl From<Stopped> for Interruption {
    fn from(_: Stopped) -> Self {
        Self::Stopped
    }
}

impl From<io::Error> for Interruption {
    fn from(error: io::Error) -> Self {
        Self::Failed(error)
    }
}

impl<'a> Follower<'a> {
    fn new(path: PathBuf, initial_lines: usize, sink: &'a Sink) -> Self {
        Self {
            path,
            sink,
            start: Start::LastLines(initial_lines),
            current: None,
            position: 0,
            splitter: LineSplitter::default(),
            problem: None,
        }
    }

    fn poll(&mut self) -> Result<(), Stopped> {
        match self.read_news() {
            Ok(()) => {
                self.problem = None;
                Ok(())
            }
            Err(Interruption::Stopped) => Err(Stopped),
            Err(Interruption::Failed(error)) => {
                if error.kind() == ErrorKind::NotFound {
                    // A file that appears later is new, so it is read in full.
                    self.start = Start::Beginning;
                }
                self.report(error.to_string())
            }
        }
    }

    fn read_news(&mut self) -> Result<(), Interruption> {
        if self.current.is_none() {
            self.open()?;
        }
        self.read_to_end()?;
        if self.was_replaced()? {
            self.switch_to_replacement()?;
        }
        Ok(())
    }

    fn open(&mut self) -> io::Result<()> {
        // Opening a pipe would block, so the type is checked first.
        if !fs::metadata(&self.path)?.is_file() {
            return Err(io::Error::new(ErrorKind::InvalidInput, "not a regular file"));
        }
        let mut file = File::open(&self.path)?;
        self.position = match self.start {
            Start::LastLines(count) => last_lines_offset(&file, count)?,
            Start::Beginning => 0,
        };
        file.seek(SeekFrom::Start(self.position))?;
        self.start = Start::Beginning;
        self.current = Some(file);
        Ok(())
    }

    fn read_to_end(&mut self) -> Result<(), Interruption> {
        self.rewind_if_truncated()?;
        let mut buffer = vec![0; READ_BUFFER_BYTES];
        while let Some(file) = &mut self.current {
            let count = match file.read(&mut buffer) {
                Ok(0) => break,
                Ok(count) => count,
                Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                Err(error) => return Err(error.into()),
            };
            self.position += count as u64;
            for line in self.splitter.push(&buffer[..count]) {
                self.sink.line(&line)?;
            }
        }
        Ok(())
    }

    fn rewind_if_truncated(&mut self) -> Result<(), Interruption> {
        if let Some(file) = &mut self.current
            && file.metadata()?.len() < self.position
        {
            file.seek(SeekFrom::Start(0))?;
            self.position = 0;
            self.deliver_unfinished_line()?;
        }
        Ok(())
    }

    /// An empty replacement does not count yet: until the writer reopens its log, it still
    /// writes to the renamed file.
    fn was_replaced(&self) -> io::Result<bool> {
        let Some(current) = &self.current else {
            return Ok(false);
        };
        let at_path = fs::metadata(&self.path)?;
        Ok(!is_same_file(&current.metadata()?, &at_path) && at_path.len() > 0)
    }

    fn switch_to_replacement(&mut self) -> Result<(), Interruption> {
        // The writer may have added lines between the last read and the switch.
        self.read_to_end()?;
        self.deliver_unfinished_line()?;
        self.current = None;
        self.open()?;
        self.read_to_end()
    }

    fn deliver_unfinished_line(&mut self) -> Result<(), Stopped> {
        self.splitter.finish().map_or(Ok(()), |line| self.sink.line(&line))
    }

    fn report(&mut self, problem: String) -> Result<(), Stopped> {
        if self.problem.as_ref() == Some(&problem) {
            return Ok(());
        }
        self.sink.notice(&format!("{problem}, waiting for the file"))?;
        self.problem = Some(problem);
        Ok(())
    }
}

fn is_same_file(one: &Metadata, other: &Metadata) -> bool {
    (one.dev(), one.ino()) == (other.dev(), other.ino())
}

/// Finds where the last `count` lines start by reading blocks from the end.
fn last_lines_offset(file: &File, count: usize) -> io::Result<u64> {
    let length = file.metadata()?.len();
    if count == 0 {
        return Ok(length);
    }
    let mut block = vec![0; READ_BUFFER_BYTES];
    let mut line_breaks = 0;
    // The final line break ends the last line instead of starting another one.
    let mut end = length.saturating_sub(1);
    while end > 0 {
        let start = end.saturating_sub(READ_BUFFER_BYTES as u64);
        let part = &mut block[..(end - start) as usize];
        file.read_exact_at(part, start)?;
        for index in (0..part.len()).rev().filter(|index| part[*index] == b'\n') {
            line_breaks += 1;
            if line_breaks == count {
                return Ok(start + index as u64 + 1);
            }
        }
        end = start;
    }
    Ok(0)
}
