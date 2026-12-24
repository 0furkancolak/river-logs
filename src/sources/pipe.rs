//! Delivers the lines of a stream until it ends.

use std::io::{ErrorKind, Read};

use super::lines::LineSplitter;
use super::{Sink, Stopped};

const READ_BUFFER_BYTES: usize = 8 * 1024;

pub fn deliver_lines(mut pipe: impl Read, sink: &Sink) -> Result<(), Stopped> {
    let mut splitter = LineSplitter::default();
    let mut buffer = [0; READ_BUFFER_BYTES];
    loop {
        match pipe.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => splitter.push(&buffer[..count]).iter().try_for_each(|line| sink.line(line))?,
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
    splitter.finish().map_or(Ok(()), |line| sink.line(&line))
}
