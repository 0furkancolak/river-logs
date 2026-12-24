//! Command line arguments.

use std::ffi::OsString;
use std::ops::RangeInclusive;
use std::path::PathBuf;

use crate::entry::Level;

#[cfg(test)]
mod tests;

pub const HELP: &str = "\
Follows several log files and commands at once.

Usage: river-logs [OPTIONS] [FILE]...

Options:
  -c, --config <FILE>    TOML file that defines sources
  -f, --filter <TEXT>    Show only lines that contain TEXT (case is ignored)
  -l, --level <LEVEL>    Lowest level to show: trace, debug, info, warn, error, fatal
  -n, --lines <COUNT>    Existing lines to show from each file at start [default: 100]
      --max-lines <COUNT>  Lines kept in memory by the screen [default: 10000]
      --plain            Print lines instead of opening the screen
  -h, --help             Show this help
  -V, --version          Show the version

Keys:
  q quit   Space pause or resume   / edit filter   Esc clear filter   l next level
  Up Down PageUp PageDown Home End scroll   Left Right scroll sideways
";

const DEFAULT_INITIAL_LINES: usize = 100;
const DEFAULT_MAX_LINES: usize = 10_000;
const LINE_COUNT_LIMIT: usize = 100_000;

#[derive(Debug, PartialEq)]
pub enum Command {
    Help,
    Version,
    Follow(Options),
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum OutputMode {
    Automatic,
    Plain,
}

#[derive(Debug, PartialEq)]
pub struct Options {
    pub files: Vec<PathBuf>,
    pub config: Option<PathBuf>,
    pub filter: String,
    pub min_level: Option<Level>,
    pub initial_lines: usize,
    pub max_lines: usize,
    pub output: OutputMode,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            files: Vec::new(),
            config: None,
            filter: String::new(),
            min_level: None,
            initial_lines: DEFAULT_INITIAL_LINES,
            max_lines: DEFAULT_MAX_LINES,
            output: OutputMode::Automatic,
        }
    }
}

pub fn parse(args: impl Iterator<Item = OsString>) -> Result<Command, String> {
    let mut options = Options::default();
    let mut reader = Reader { args, option: String::new(), inline_value: None };
    while let Some(arg) = reader.next_arg() {
        match arg.to_str() {
            Some("-h" | "--help") => return Ok(Command::Help),
            Some("-V" | "--version") => return Ok(Command::Version),
            Some("--plain") => options.output = OutputMode::Plain,
            Some("-c" | "--config") => options.config = Some(reader.value()?.into()),
            Some("-f" | "--filter") => options.filter = reader.text()?,
            Some("-l" | "--level") => options.min_level = Some(reader.level()?),
            Some("-n" | "--lines") => options.initial_lines = reader.count(0..=LINE_COUNT_LIMIT)?,
            Some("--max-lines") => options.max_lines = reader.count(1..=LINE_COUNT_LIMIT)?,
            Some("--") => options.files.extend(reader.args.by_ref().map(PathBuf::from)),
            Some(unknown) if unknown.starts_with('-') => {
                return Err(format!("unknown option {unknown:?}, see --help"));
            }
            _ => options.files.push(arg.into()),
        }
        reader.reject_unused_value()?;
    }
    if options.files.is_empty() && options.config.is_none() {
        return Err("no sources given, pass files or --config, see --help".into());
    }
    Ok(Command::Follow(options))
}

/// Reads arguments one by one. The value of a long option may follow it after a space or `=`.
struct Reader<I> {
    args: I,
    /// The last argument, for error messages.
    option: String,
    /// The part after `=`, until it is used.
    inline_value: Option<OsString>,
}

impl<I: Iterator<Item = OsString>> Reader<I> {
    fn next_arg(&mut self) -> Option<OsString> {
        let mut arg = self.args.next()?;
        let long_option = arg.to_str().filter(|text| text.starts_with("--"));
        if let Some((name, value)) = long_option.and_then(|text| text.split_once('=')) {
            self.inline_value = Some(value.into());
            arg = name.into();
        }
        self.option = arg.to_string_lossy().into_owned();
        Some(arg)
    }

    fn value(&mut self) -> Result<OsString, String> {
        let value = self.inline_value.take().or_else(|| self.args.next());
        value.ok_or_else(|| format!("{} needs a value", self.option))
    }

    fn text(&mut self) -> Result<String, String> {
        self.value()?.into_string().map_err(|_| format!("{} needs valid UTF-8", self.option))
    }

    fn level(&mut self) -> Result<Level, String> {
        let name = self.text()?;
        Level::from_name(&name).ok_or_else(|| format!("unknown level {name:?}, see --help"))
    }

    fn count(&mut self, allowed: RangeInclusive<usize>) -> Result<usize, String> {
        let text = self.text()?;
        text.parse().ok().filter(|count| allowed.contains(count)).ok_or_else(|| {
            let (lowest, highest) = (allowed.start(), allowed.end());
            format!("{} must be between {lowest} and {highest}, got {text:?}", self.option)
        })
    }

    fn reject_unused_value(&self) -> Result<(), String> {
        match self.inline_value {
            Some(_) => Err(format!("{} takes no value, see --help", self.option)),
            None => Ok(()),
        }
    }
}
