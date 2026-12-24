//! Prints lines without a screen: log lines to stdout, notices to stderr.

use std::io::{self, BufWriter, ErrorKind, Write};
use std::sync::atomic::Ordering;
use std::sync::mpsc::Receiver;
use std::thread;
use std::time::Duration;

use crate::entry::LogEntry;
use crate::filter::Filter;
use crate::labels;
use crate::sources::StopFlag;

const STOP_CHECK_INTERVAL: Duration = Duration::from_millis(50);

/// Prints in a separate thread, so that a reader that stopped reading cannot block the exit.
pub fn run(
    entries: Receiver<LogEntry>,
    names: Vec<String>,
    filter: Filter,
    stop: &StopFlag,
) -> io::Result<()> {
    let printer = thread::spawn(move || print_all(&entries, &labels::align(&names), &filter));
    while !printer.is_finished() {
        if stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        thread::sleep(STOP_CHECK_INTERVAL);
    }
    match printer.join() {
        Ok(Err(error)) if error.kind() == ErrorKind::BrokenPipe => Ok(()),
        Ok(result) => result,
        Err(_) => Err(io::Error::other("the printer thread failed")),
    }
}

fn print_all(entries: &Receiver<LogEntry>, labels: &[String], filter: &Filter) -> io::Result<()> {
    let mut out = BufWriter::new(io::stdout().lock());
    for first in entries {
        for entry in std::iter::once(first).chain(entries.try_iter()) {
            if filter.accepts(&entry) {
                print(&mut out, &labels[entry.source], &entry)?;
            }
        }
        out.flush()?;
    }
    Ok(())
}

fn print(out: &mut impl Write, label: &str, entry: &LogEntry) -> io::Result<()> {
    if entry.is_notice() {
        // Log lines matter more than notices, so a closed stderr does not end the program.
        let _ = writeln!(io::stderr(), "{label} | {entry}");
        return Ok(());
    }
    writeln!(out, "{label} | {entry}")
}
