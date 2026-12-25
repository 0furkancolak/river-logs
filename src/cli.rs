//! Command line arguments.

use std::ffi::OsString;
use std::ops::RangeInclusive;
use std::path::PathBuf;

use crate::entry::{Joining, Level};
use crate::filter::{FieldRule, FilterSpec, Scope, Syntax};
use crate::store::Order;

#[cfg(test)]
mod tests;

pub const HELP: &str = "\
Follows several log files and commands at once.

Usage: river-logs [OPTIONS] [FILE]...

A FILE named - stands for the standard input: command | river-logs -

Options:
  -c, --config <FILE>    TOML file that defines sources
  -f, --filter <TEXT>    Show only lines that contain TEXT (case is ignored)
  -x, --exclude <TEXT>   Hide lines that contain TEXT
  -r, --regex            Read both patterns as regular expressions
      --fields           Search both patterns in every field too, as in status=500
  -w, --where <RULE>     Show only lines with a field value: status=500 or status!=200
                         Can be repeated, values of the same field are alternatives
      --saved <NAME>     Start with a filter that was saved on the screen or in the window
  -l, --level <LEVEL>    Lowest level to show: trace, debug, info, warn, error, fatal
  -n, --lines <COUNT>    Existing lines to show from each file at start [default: 100]
      --max-lines <COUNT>  Lines kept in memory by the screen [default: 10000]
      --split-lines      Keep each line of a stack trace on its own
      --sort             Sort by time stamp instead of arrival (screen and window)
      --columns <NAMES>  Show fields as columns, separated by commas (screen and window)
      --highlight <TEXT> Mark TEXT, can be repeated (screen and window)
      --alert <TEXT>     Tell when a new line contains TEXT, can be repeated
      --plain            Print lines instead of opening the screen
      --gui              Open a window, also without a FILE (needs a build with: --features gui)
  -h, --help             Show this help
  -V, --version          Show the version

Fields are read from JSON lines and from lines of key=value pairs.
A FILE that was compressed with gzip is read once, from its last lines.

Keys of the screen:
  q quit   Space pause or resume   / edit filter   Esc clear the filter   l next level
  x edit exclusion   r regular expressions   f search all fields   ? all keys
  Up Down PageUp PageDown Home End scroll   Left Right scroll sideways
";

const DEFAULT_INITIAL_LINES: usize = 100;
const DEFAULT_MAX_LINES: usize = 10_000;
const LINE_COUNT_LIMIT: usize = 100_000;

#[derive(Debug, PartialEq)]
pub enum Command {
    Help,
    Version,
    Follow(Box<Options>),
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum OutputMode {
    Automatic,
    Plain,
    Window,
}

#[derive(Debug, PartialEq)]
pub struct Options {
    pub files: Vec<PathBuf>,
    pub config: Option<PathBuf>,
    pub filter: FilterSpec,
    pub initial_lines: usize,
    pub max_lines: usize,
    pub output: OutputMode,
    pub saved_filter: Option<String>,
    pub joining: Joining,
    pub order: Order,
    pub columns: Vec<String>,
    pub highlights: Vec<String>,
    pub alerts: Vec<String>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            files: Vec::new(),
            config: None,
            filter: FilterSpec::default(),
            initial_lines: DEFAULT_INITIAL_LINES,
            max_lines: DEFAULT_MAX_LINES,
            output: OutputMode::Automatic,
            saved_filter: None,
            joining: Joining::Records,
            order: Order::Arrival,
            columns: Vec::new(),
            highlights: Vec::new(),
            alerts: Vec::new(),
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
            Some("--gui") => options.output = OutputMode::Window,
            Some("-c" | "--config") => options.config = Some(reader.value()?.into()),
            Some("-f" | "--filter") => options.filter.include = reader.text()?,
            Some("-x" | "--exclude") => options.filter.exclude = reader.text()?,
            Some("-r" | "--regex") => options.filter.syntax = Syntax::Regex,
            Some("--fields") => options.filter.scope = Scope::AllFields,
            Some("-w" | "--where") => options.filter.fields.push(FieldRule::parse(&reader.text()?)?),
            Some("--saved") => options.saved_filter = Some(reader.text()?),
            Some("--split-lines") => options.joining = Joining::SingleLines,
            Some("--sort") => options.order = Order::Time,
            Some("--columns") => options.columns = split_columns(&reader.text()?),
            Some("--highlight") => options.highlights.push(reader.text()?),
            Some("--alert") => options.alerts.push(reader.text()?),
            Some("-l" | "--level") => options.filter.min_level = Some(reader.level()?),
            Some("-n" | "--lines") => options.initial_lines = reader.count(0..=LINE_COUNT_LIMIT)?,
            Some("--max-lines") => options.max_lines = reader.count(1..=LINE_COUNT_LIMIT)?,
            Some("--") => options.files.extend(reader.args.by_ref().map(PathBuf::from)),
            Some(unknown) if unknown.starts_with('-') && unknown != "-" => {
                return Err(format!("unknown option {unknown:?}, see --help"));
            }
            _ => options.files.push(arg.into()),
        }
        reader.reject_unused_value()?;
    }
    let can_ask_for_sources = options.output == OutputMode::Window;
    if options.files.is_empty() && options.config.is_none() && !can_ask_for_sources {
        return Err("no sources given, pass files or --config, see --help".into());
    }
    Ok(Command::Follow(Box::new(options)))
}

/// The names between commas, without repetitions.
pub fn split_columns(text: &str) -> Vec<String> {
    let mut columns: Vec<String> = Vec::new();
    for name in text.split(',').map(str::trim).filter(|name| !name.is_empty()) {
        if !columns.iter().any(|known| known == name) {
            columns.push(name.into());
        }
    }
    columns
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
