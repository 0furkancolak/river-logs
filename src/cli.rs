//! Command line arguments.

use std::ffi::OsString;
use std::ops::RangeInclusive;
use std::path::PathBuf;

use crate::entry::Level;

#[cfg(test)]
mod tests;

pub const HELP: &str = "\
Follows several log files and commands at once.

Usage: log-viewer [OPTIONS] [FILE]...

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

pub fn parse(mut args: impl Iterator<Item = OsString>) -> Result<Command, String> {
    let mut options = Options::default();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("-h" | "--help") => return Ok(Command::Help),
            Some("-V" | "--version") => return Ok(Command::Version),
            Some("--plain") => options.output = OutputMode::Plain,
            Some("-c" | "--config") => options.config = Some(value(&arg, &mut args)?.into()),
            Some("-f" | "--filter") => options.filter = text_value(&arg, &mut args)?,
            Some("-l" | "--level") => options.min_level = Some(level_value(&arg, &mut args)?),
            Some("-n" | "--lines") => {
                options.initial_lines = count_value(&arg, &mut args, 0..=LINE_COUNT_LIMIT)?;
            }
            Some("--max-lines") => {
                options.max_lines = count_value(&arg, &mut args, 1..=LINE_COUNT_LIMIT)?;
            }
            Some("--") => options.files.extend(args.by_ref().map(PathBuf::from)),
            Some(unknown) if unknown.starts_with('-') => {
                return Err(format!("unknown option {unknown:?}, see --help"));
            }
            _ => options.files.push(arg.into()),
        }
    }
    if options.files.is_empty() && options.config.is_none() {
        return Err("no sources given, pass files or --config, see --help".into());
    }
    Ok(Command::Follow(options))
}

fn value(option: &OsString, args: &mut impl Iterator<Item = OsString>) -> Result<OsString, String> {
    args.next().ok_or_else(|| format!("{} needs a value", option.display()))
}

fn text_value(option: &OsString, args: &mut impl Iterator<Item = OsString>) -> Result<String, String> {
    value(option, args)?.into_string().map_err(|_| format!("{} needs valid UTF-8", option.display()))
}

fn level_value(option: &OsString, args: &mut impl Iterator<Item = OsString>) -> Result<Level, String> {
    let name = text_value(option, args)?;
    Level::from_name(&name).ok_or_else(|| format!("unknown level {name:?}, see --help"))
}

fn count_value(
    option: &OsString,
    args: &mut impl Iterator<Item = OsString>,
    allowed: RangeInclusive<usize>,
) -> Result<usize, String> {
    let text = text_value(option, args)?;
    text.parse().ok().filter(|count| allowed.contains(count)).ok_or_else(|| {
        let (lowest, highest) = (allowed.start(), allowed.end());
        format!("{} must be between {lowest} and {highest}, got {text:?}", option.display())
    })
}
