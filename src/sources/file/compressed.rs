//! Reads a log that was compressed with gzip after its rotation.

use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, BufReader, ErrorKind, Read};
use std::path::Path;

use flate2::read::MultiGzDecoder;

use super::open_log::Interruption;
use crate::sources::Sink;
use crate::sources::lines::LineSplitter;

const MAGIC: [u8; 2] = [0x1f, 0x8b];
const READ_BUFFER_BYTES: usize = 64 * 1024;
/// Bounds the lines that wait for the end of the file, however well it was compressed.
const MAX_WAITING_BYTES: usize = 64 * 1024 * 1024;

pub fn is_compressed(path: &Path) -> bool {
    // Opening a pipe would block, so the type is checked first.
    let is_file = path.metadata().is_ok_and(|metadata| metadata.is_file());
    let mut start = [0; MAGIC.len()];
    is_file && File::open(path).and_then(|mut file| file.read_exact(&mut start)).is_ok() && start == MAGIC
}

/// Delivers the last `count` lines. What came before a damaged part is delivered as well.
pub fn deliver_last_lines(path: &Path, count: usize, sink: &Sink) -> Result<(), Interruption> {
    let mut last_lines = LastLines { lines: VecDeque::new(), bytes: 0, max_lines: count };
    let result = read_lines(path, &mut last_lines, sink);
    if let Err(Interruption::Stopped) = result {
        return result;
    }
    last_lines.lines.iter().try_for_each(|line| sink.line(line))?;
    result
}

fn read_lines(path: &Path, last_lines: &mut LastLines, sink: &Sink) -> Result<(), Interruption> {
    let mut content = MultiGzDecoder::new(BufReader::new(File::open(path)?));
    let mut splitter = LineSplitter::default();
    let mut buffer = vec![0; READ_BUFFER_BYTES];
    loop {
        sink.check_running()?;
        match content.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => splitter.push(&buffer[..count]).into_iter().for_each(|line| last_lines.push(line)),
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) => {
                return Err(io::Error::new(error.kind(), format!("damaged gzip file: {error}")).into());
            }
        }
    }
    splitter.finish().into_iter().for_each(|line| last_lines.push(line));
    Ok(())
}

struct LastLines {
    lines: VecDeque<Vec<u8>>,
    bytes: usize,
    max_lines: usize,
}

impl LastLines {
    fn push(&mut self, line: Vec<u8>) {
        self.bytes += line.len();
        self.lines.push_back(line);
        while self.lines.len() > self.max_lines || self.bytes > MAX_WAITING_BYTES {
            let Some(oldest) = self.lines.pop_front() else {
                return;
            };
            self.bytes -= oldest.len();
        }
    }
}
