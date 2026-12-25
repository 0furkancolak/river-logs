//! Prints lines without a screen: log lines to stdout, notices to stderr.

use std::collections::BTreeMap;
use std::io::{self, BufWriter, ErrorKind, Write};
use std::sync::mpsc::Receiver;

use crate::entry::{Joining, LogEntry, SourceId};
use crate::filter::Filter;
use crate::labels;
use crate::rules::{Alert, AlertWatch};

pub struct PlainOptions {
    pub filter: Filter,
    pub joining: Joining,
    pub alerts: AlertWatch,
}

/// Prints until the sources end. A reader that closed the output is a normal end.
pub fn run(entries: &Receiver<LogEntry>, names: &[String], options: PlainOptions) -> io::Result<()> {
    let labels = labels::align(names);
    match print_all(entries, &labels, Printing { options, records: BTreeMap::new() }) {
        Err(error) if error.kind() == ErrorKind::BrokenPipe => Ok(()),
        result => result,
    }
}

fn print_all(entries: &Receiver<LogEntry>, labels: &[String], mut printing: Printing) -> io::Result<()> {
    let mut out = BufWriter::new(io::stdout().lock());
    for first in entries {
        for entry in std::iter::once(first).chain(entries.try_iter()) {
            let label = &labels[entry.source];
            if printing.options.alerts.check(&entry) == Some(Alert::Signal) {
                print_notice(label, &format!("-- alert: {entry}"));
            }
            if entry.is_notice() {
                if printing.options.filter.accepts(&entry) {
                    print_notice(label, &entry.to_string());
                }
            } else if printing.is_shown(&entry) {
                writeln!(out, "{label} | {entry}")?;
            }
        }
        out.flush()?;
    }
    Ok(())
}

/// Log lines matter more than notices, so a closed stderr does not end the program.
fn print_notice(label: &str, text: &str) {
    let _ = writeln!(io::stderr(), "{label} | {text}");
}

struct Printing {
    options: PlainOptions,
    /// The latest record of each source and whether it was printed.
    records: BTreeMap<SourceId, (LogEntry, bool)>,
}

impl Printing {
    /// Further lines of a printed record are printed too, unless they are excluded themselves.
    /// They cannot bring back a record that was already left out.
    fn is_shown(&mut self, line: &LogEntry) -> bool {
        let filter = &self.options.filter;
        if self.options.joining == Joining::Records
            && let Some((record, was_shown)) = self.records.get_mut(&line.source)
            && line.continues(record)
        {
            record.join(line.clone());
            return *was_shown && !filter.is_excluded(line) || filter.accepts(line);
        }
        let is_shown = filter.accepts(line);
        self.records.insert(line.source, (line.clone(), is_shown));
        is_shown
    }
}
