//! Writes records as text, for files and the clipboard.

use std::fs::OpenOptions;
use std::io::{BufWriter, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use crate::entry::LogEntry;
use crate::entry::timestamp;

#[cfg(test)]
mod tests;

/// Logs can contain private data, so only the user may read the file.
const FILE_MODE: u32 = 0o600;

/// All lines of a record, each with the name of the source, as the plain output prints them.
pub fn record_text(entry: &LogEntry, name: &str) -> String {
    let further = entry.more.iter().map(|line| format!("\n{name} | {line}"));
    std::iter::once(format!("{name} | {entry}")).chain(further).collect()
}

/// What to do when the file is already there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Existing {
    Refuse,
    /// The file dialog of the system has already asked.
    #[cfg(feature = "gui")]
    Replace,
}

pub fn write_file(
    path: &Path,
    records: impl Iterator<Item = String>,
    existing: Existing,
) -> Result<usize, String> {
    let explain = |error: std::io::Error| format!("cannot write {}: {error}", path.display());
    let mut options = OpenOptions::new();
    match existing {
        Existing::Refuse => options.create_new(true),
        #[cfg(feature = "gui")]
        Existing::Replace => options.create(true).truncate(true),
    };
    let file = options.write(true).mode(FILE_MODE).open(path).map_err(explain)?;
    let mut out = BufWriter::new(file);
    let mut count = 0;
    for record in records {
        writeln!(out, "{record}").map_err(explain)?;
        count += 1;
    }
    out.flush().map_err(explain)?;
    Ok(count)
}

/// A name that says when the file was written: `river-logs-20260304-120001.log`.
pub fn suggested_name() -> String {
    let now = timestamp::format_millis(timestamp::now());
    let digits: String = now.chars().filter(char::is_ascii_digit).collect();
    let (date, clock) = digits.split_at_checked(8).unwrap_or((&digits, ""));
    format!("river-logs-{date}-{}.log", clock.get(..6).unwrap_or(clock))
}
