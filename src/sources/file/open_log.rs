//! One opened file, read from a position onwards.

use std::fs::{File, Metadata};
use std::io::{self, ErrorKind, Read, Seek, SeekFrom};
use std::path::Path;

use super::identity::is_same_file;
use crate::sources::lines::LineSplitter;
use crate::sources::{Sink, Stopped};

const READ_BUFFER_BYTES: usize = 64 * 1024;

/// Where reading starts in a newly opened file.
#[derive(Clone, Copy)]
pub enum Start {
    LastLines(usize),
    Beginning,
}

/// Why reading was interrupted.
pub enum Interruption {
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

pub struct OpenLog {
    file: File,
    position: u64,
    splitter: LineSplitter,
}

impl OpenLog {
    pub fn open(path: &Path, start: Start) -> io::Result<Self> {
        // Opening a pipe would block, so the type is checked first.
        if !path.metadata()?.is_file() {
            return Err(io::Error::new(ErrorKind::InvalidInput, "not a regular file"));
        }
        let mut file = File::open(path)?;
        let position = match start {
            Start::LastLines(count) => last_lines_offset(&file, count)?,
            Start::Beginning => 0,
        };
        file.seek(SeekFrom::Start(position))?;
        Ok(Self { file, position, splitter: LineSplitter::default() })
    }

    pub fn read_to_end(&mut self, sink: &Sink) -> Result<(), Interruption> {
        self.rewind_if_truncated(sink)?;
        let mut buffer = vec![0; READ_BUFFER_BYTES];
        loop {
            let count = match self.file.read(&mut buffer) {
                Ok(0) => return Ok(()),
                Ok(count) => count,
                Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                Err(error) => return Err(error.into()),
            };
            self.position += count as u64;
            for line in self.splitter.push(&buffer[..count]) {
                sink.line(&line)?;
            }
        }
    }

    pub fn deliver_unfinished_line(&mut self, sink: &Sink) -> Result<(), Stopped> {
        self.splitter.finish().map_or(Ok(()), |line| sink.line(&line))
    }

    pub fn is_at(&self, path: &Path, at_path: &Metadata) -> io::Result<bool> {
        is_same_file(&self.file, path, at_path)
    }

    fn rewind_if_truncated(&mut self, sink: &Sink) -> Result<(), Interruption> {
        if self.file.metadata()?.len() < self.position {
            self.file.seek(SeekFrom::Start(0))?;
            self.position = 0;
            self.deliver_unfinished_line(sink)?;
        }
        Ok(())
    }
}

/// Finds where the last `count` lines start by reading blocks from the end. Moves the position of
/// the file.
pub(super) fn last_lines_offset(mut file: &File, count: usize) -> io::Result<u64> {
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
        file.seek(SeekFrom::Start(start))?;
        file.read_exact(part)?;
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
