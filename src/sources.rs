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
mod state;

pub use state::{SharedState, SourceState};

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
    initial_lines: usize,
    stop: StopFlag,
    /// While it is kept, the receiver waits for more, even when every source has ended.
    sender: Option<SyncSender<LogEntry>>,
    command_threads: Vec<JoinHandle<()>>,
    states: Vec<SharedState>,
}

impl Sources {
    pub fn start(
        specs: Vec<SourceSpec>,
        initial_lines: usize,
        stop: StopFlag,
    ) -> io::Result<(Self, Receiver<LogEntry>)> {
        let (sender, receiver) = sync_channel(CHANNEL_CAPACITY);
        let sender = Some(sender);
        let mut sources =
            Self { initial_lines, stop, sender, command_threads: Vec::new(), states: Vec::new() };
        for spec in specs {
            sources.add(spec.kind)?;
        }
        Ok((sources, receiver))
    }

    /// Starts one more source. Its number is the count of those before it.
    pub fn add(&mut self, kind: SourceKind) -> io::Result<()> {
        let Some(sender) = self.sender.clone() else {
            return Err(io::Error::other("no more sources are accepted"));
        };
        let state = SharedState::default();
        let sink = Sink { source: self.states.len(), sender, stop: self.stop.clone(), state: state.clone() };
        self.start_one(kind, self.initial_lines, sink)?;
        self.states.push(state);
        Ok(())
    }

    /// Lets the receiver see the end when all sources have ended.
    pub fn accept_no_more(&mut self) {
        self.sender = None;
    }

    #[cfg(feature = "gui")]
    pub fn states(&self) -> Vec<SharedState> {
        self.states.clone()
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
    sink.set_state(SourceState::Running);
    pipe::deliver_lines(io::stdin(), sink)?;
    sink.set_state(SourceState::Ended);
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
    state: SharedState,
}

impl Sink {
    fn set_state(&self, state: SourceState) {
        self.state.set(state);
    }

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
    (Sink { source: 0, sender, stop: StopFlag::default(), state: SharedState::default() }, receiver)
}
