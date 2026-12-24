//! Runs one thread per source and merges their entries into one bounded channel.

use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::entry::{LogEntry, SourceId};

mod backoff;
mod command;
mod file;
mod lines;
mod pipe;
mod process;

/// A full channel slows the sources down instead of using more memory.
const CHANNEL_CAPACITY: usize = 1024;
const FULL_CHANNEL_RETRY: Duration = Duration::from_millis(5);
const STOP_CHECK_INTERVAL: Duration = Duration::from_millis(50);

pub type StopFlag = Arc<AtomicBool>;

#[derive(Debug, PartialEq)]
pub struct SourceSpec {
    pub name: String,
    pub kind: SourceKind,
}

#[derive(Debug, PartialEq)]
pub enum SourceKind {
    File(PathBuf),
    Command(Vec<String>),
    StandardInput,
}

/// The running sources. Dropping it stops them and waits until no child process is left.
pub struct Sources {
    stop: StopFlag,
    command_threads: Vec<JoinHandle<()>>,
}

impl Sources {
    pub fn start(
        specs: Vec<SourceSpec>,
        initial_lines: usize,
        stop: StopFlag,
    ) -> io::Result<(Self, Receiver<LogEntry>)> {
        let (sender, receiver) = sync_channel(CHANNEL_CAPACITY);
        let mut sources = Self { stop: stop.clone(), command_threads: Vec::new() };
        for (source, spec) in specs.into_iter().enumerate() {
            let sink = Sink { source, sender: sender.clone(), stop: stop.clone() };
            sources.start_one(spec.kind, initial_lines, sink)?;
        }
        Ok((sources, receiver))
    }

    fn start_one(&mut self, kind: SourceKind, initial_lines: usize, sink: Sink) -> io::Result<()> {
        let thread = thread::Builder::new();
        match kind {
            // These threads own nothing that outlives the program, so nobody waits for them.
            SourceKind::File(path) => {
                thread.spawn(move || file::follow(path, initial_lines, &sink))?;
            }
            SourceKind::StandardInput => {
                thread.spawn(move || follow_standard_input(&sink))?;
            }
            SourceKind::Command(command) => {
                self.command_threads.push(thread.spawn(move || command::keep_running(&command, &sink))?);
            }
        }
        Ok(())
    }
}

impl Drop for Sources {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        for thread in self.command_threads.drain(..) {
            // A panic was already printed by the thread, there is nothing left to report.
            let _ = thread.join();
        }
    }
}

fn follow_standard_input(sink: &Sink) -> Result<(), Stopped> {
    pipe::deliver_lines(io::stdin(), sink)?;
    sink.notice("the input ended")
}

/// The program is stopping, so the source must end.
#[derive(Debug, PartialEq)]
struct Stopped;

/// Where one source delivers its entries.
#[derive(Clone)]
struct Sink {
    source: SourceId,
    sender: SyncSender<LogEntry>,
    stop: StopFlag,
}

impl Sink {
    fn line(&self, raw: &[u8]) -> Result<(), Stopped> {
        self.send(LogEntry::from_line(self.source, raw))
    }

    fn notice(&self, text: &str) -> Result<(), Stopped> {
        self.send(LogEntry::notice(self.source, text))
    }

    /// Waits while the channel is full, but gives up as soon as the program stops.
    fn send(&self, mut entry: LogEntry) -> Result<(), Stopped> {
        loop {
            self.check_running()?;
            match self.sender.try_send(entry) {
                Ok(()) => return Ok(()),
                Err(TrySendError::Disconnected(_)) => return Err(Stopped),
                Err(TrySendError::Full(returned)) => entry = returned,
            }
            thread::sleep(FULL_CHANNEL_RETRY);
        }
    }

    fn sleep(&self, duration: Duration) -> Result<(), Stopped> {
        let deadline = Instant::now() + duration;
        loop {
            self.check_running()?;
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(());
            }
            thread::sleep(left.min(STOP_CHECK_INTERVAL));
        }
    }

    fn check_running(&self) -> Result<(), Stopped> {
        if self.stop.load(Ordering::Relaxed) { Err(Stopped) } else { Ok(()) }
    }
}

#[cfg(test)]
fn test_sink() -> (Sink, Receiver<LogEntry>) {
    let (sender, receiver) = sync_channel(CHANNEL_CAPACITY);
    (Sink { source: 0, sender, stop: StopFlag::default() }, receiver)
}
