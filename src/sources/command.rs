//! Keeps a command running and delivers its output.

use std::io::Read;
use std::process::ExitStatus;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::backoff::Backoff;
use super::pipe::deliver_lines;
use super::process::ProcessGroup;
use super::{Sink, SourceState, Stopped};

#[cfg(test)]
mod tests;

const EXIT_CHECK_INTERVAL: Duration = Duration::from_millis(50);
/// A descendant that left the process group can keep the output open, so waiting is limited.
const LAST_OUTPUT_LIMIT: Duration = Duration::from_secs(1);

/// Restarts the command each time it ends, until the program stops.
pub fn keep_running(command: &[String], sink: &Sink) {
    let mut backoff = Backoff::new();
    while run_and_wait(command, &mut backoff, sink).is_ok() {}
}

fn run_and_wait(command: &[String], backoff: &mut Backoff, sink: &Sink) -> Result<(), Stopped> {
    let started = Instant::now();
    let outcome = run_once(command, sink)?;
    sink.set_state(SourceState::Interrupted);
    let delay = backoff.delay_after(started.elapsed());
    sink.notice(&format!("{outcome}, restarting in {} s", delay.as_secs()))?;
    sink.sleep(delay)
}

/// Runs the command to its end and describes how it ended. The arguments are left out of the
/// description because they can hold secrets.
fn run_once(command: &[String], sink: &Sink) -> Result<String, Stopped> {
    let Some((program, args)) = command.split_first() else {
        return Ok("the command is empty".into());
    };
    let mut process = match ProcessGroup::spawn(program, args) {
        Ok(process) => process,
        Err(error) => return Ok(format!("cannot start {program}: {error}")),
    };
    sink.set_state(SourceState::Running);
    let (stdout, stderr) = process.take_output();
    let readers = [stdout.map(|pipe| read_lines(pipe, sink)), stderr.map(|pipe| read_lines(pipe, sink))];
    let outcome = wait_for_exit(&mut process, sink)?;
    drop(process);
    wait_for_readers(readers.into_iter().flatten(), sink)?;
    Ok(outcome)
}

fn read_lines(pipe: impl Read + Send + 'static, sink: &Sink) -> JoinHandle<Result<(), Stopped>> {
    let sink = sink.clone();
    thread::spawn(move || deliver_lines(pipe, &sink))
}

fn wait_for_exit(process: &mut ProcessGroup, sink: &Sink) -> Result<String, Stopped> {
    loop {
        match process.try_wait() {
            Ok(Some(status)) => return Ok(describe(status)),
            Ok(None) => sink.sleep(EXIT_CHECK_INTERVAL)?,
            Err(error) => return Ok(format!("cannot watch the command: {error}")),
        }
    }
}

fn describe(status: ExitStatus) -> String {
    format!("command ended ({status})")
}

fn wait_for_readers(
    readers: impl Iterator<Item = JoinHandle<Result<(), Stopped>>>,
    sink: &Sink,
) -> Result<(), Stopped> {
    let deadline = Instant::now() + LAST_OUTPUT_LIMIT;
    for reader in readers {
        while !reader.is_finished() && Instant::now() < deadline {
            sink.sleep(EXIT_CHECK_INTERVAL)?;
        }
    }
    Ok(())
}
