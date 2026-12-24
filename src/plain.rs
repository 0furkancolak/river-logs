//! Prints lines without a screen: log lines to stdout, notices to stderr.

use std::io::{self, BufWriter, ErrorKind, Write};
use std::sync::mpsc::Receiver;

use crate::entry::LogEntry;
use crate::filter::Filter;
use crate::labels;

/// Prints until the sources end. A reader that closed the output is a normal end.
pub fn run(entries: &Receiver<LogEntry>, names: &[String], filter: &Filter) -> io::Result<()> {
    match print_all(entries, &labels::align(names), filter) {
        Err(error) if error.kind() == ErrorKind::BrokenPipe => Ok(()),
        result => result,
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
