//! Reads the TOML file and gives every source a distinct name.

use std::collections::HashSet;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::filter::Syntax;
use crate::rules::{MarkColor, RuleSpec};
use crate::sanitize::strip_controls;
use crate::sources::{SourceKind, SourceSpec};

#[cfg(test)]
mod tests;

const MAX_CONFIG_BYTES: u64 = 1024 * 1024;
const MAX_SOURCES: usize = 64;
const MAX_RULES: usize = 64;
/// Stands for the standard input in place of a file name.
const STANDARD_INPUT_ARG: &str = "-";
const STANDARD_INPUT_NAME: &str = "stdin";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tables {
    #[serde(default, rename = "source")]
    sources: Vec<SourceTable>,
    #[serde(default, rename = "highlight")]
    highlights: Vec<RuleTable>,
    #[serde(default, rename = "alert")]
    alerts: Vec<RuleTable>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleTable {
    pattern: String,
    #[serde(default)]
    regex: bool,
    color: Option<MarkColor>,
}

/// The checked content of the config file.
#[derive(Debug, Default)]
pub struct Config {
    pub sources: Vec<SourceSpec>,
    pub highlights: Vec<RuleSpec>,
    pub alerts: Vec<RuleSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceTable {
    name: String,
    file: Option<PathBuf>,
    command: Option<Vec<String>>,
}

/// Joins the sources of the config file with the files named on the command line.
pub fn collect_sources(configured: Vec<SourceSpec>, files: &[PathBuf]) -> Result<Vec<SourceSpec>, String> {
    let mut specs = configured;
    let names = file_source_names(files, &names_of(&specs));
    specs.extend(files.iter().zip(names).map(|(path, name)| SourceSpec { name, kind: kind_of(path) }));
    if specs.is_empty() {
        return Err("the config file defines no [[source]]".into());
    }
    check(&names_of(&specs))?;
    Ok(specs)
}

/// Reads paths that are opened while the sources with the `known` names already run. A TOML file
/// stands for everything that it defines.
#[cfg(any(feature = "gui", test))]
pub fn open_more(known: &[String], paths: &[PathBuf]) -> Result<Config, String> {
    if let Some(path) = paths.iter().find(|path| !path.is_file()) {
        return Err(format!("{} is not a file", path.display()));
    }
    let is_config = |path: &&PathBuf| path.extension().is_some_and(|extension| extension == "toml");
    let (configs, files): (Vec<_>, Vec<_>) = paths.iter().partition(is_config);
    let mut opened = Config::default();
    for path in configs {
        let config = load(path)?;
        opened.sources.extend(config.sources);
        opened.highlights.extend(config.highlights);
        opened.alerts.extend(config.alerts);
    }
    let files: Vec<PathBuf> = files.into_iter().cloned().collect();
    let taken = [known, &names_of(&opened.sources)].concat();
    let names = file_source_names(&files, &taken);
    let to_spec = |(path, name)| SourceSpec { name, kind: SourceKind::File(path) };
    opened.sources.extend(files.into_iter().zip(names).map(to_spec));
    check(&[known, &names_of(&opened.sources)].concat())?;
    Ok(opened)
}

fn names_of(specs: &[SourceSpec]) -> Vec<String> {
    specs.iter().map(|spec| spec.name.clone()).collect()
}

fn kind_of(path: &Path) -> SourceKind {
    if is_standard_input(path) { SourceKind::StandardInput } else { SourceKind::File(path.into()) }
}

fn is_standard_input(path: &Path) -> bool {
    path == Path::new(STANDARD_INPUT_ARG)
}

pub fn load(path: &Path) -> Result<Config, String> {
    let explain = |reason: String| format!("{}: {reason}", path.display());
    let text = read_limited(path).map_err(explain)?;
    let base = path.parent().unwrap_or(Path::new(""));
    parse(&text, base).map_err(explain)
}

fn read_limited(path: &Path) -> Result<String, String> {
    let file = File::open(path).map_err(|error| error.to_string())?;
    let mut text = String::new();
    file.take(MAX_CONFIG_BYTES + 1).read_to_string(&mut text).map_err(|error| error.to_string())?;
    if text.len() as u64 > MAX_CONFIG_BYTES {
        return Err(format!("larger than {MAX_CONFIG_BYTES} bytes"));
    }
    Ok(text)
}

/// Relative file paths are resolved against `base`, the directory of the config file.
fn parse(text: &str, base: &Path) -> Result<Config, String> {
    let tables: Tables = toml::from_str(text).map_err(|error| error.to_string())?;
    if tables.alerts.iter().any(|rule| rule.color.is_some()) {
        return Err("an [[alert]] has no color".into());
    }
    if tables.highlights.len() + tables.alerts.len() > MAX_RULES {
        return Err(format!("at most {MAX_RULES} highlights and alerts are supported"));
    }
    Ok(Config {
        sources: tables.sources.into_iter().map(|table| to_spec(table, base)).collect::<Result<_, _>>()?,
        highlights: tables.highlights.into_iter().map(to_rule).collect(),
        alerts: tables.alerts.into_iter().map(to_rule).collect(),
    })
}

fn to_rule(table: RuleTable) -> RuleSpec {
    let syntax = if table.regex { Syntax::Regex } else { Syntax::Text };
    RuleSpec { pattern: table.pattern, syntax, color: table.color }
}

fn to_spec(table: SourceTable, base: &Path) -> Result<SourceSpec, String> {
    let name = table.name;
    if name.trim().is_empty() || strip_controls(&name) != name {
        return Err(format!("source name {name:?} is empty or has control characters"));
    }
    let kind = match (table.file, table.command) {
        (Some(file), None) => SourceKind::File(base.join(file)),
        (None, Some(command)) if command.first().is_some_and(|program| !program.is_empty()) => {
            SourceKind::Command(command)
        }
        (None, Some(_)) => return Err(format!("source {name:?} has an empty command")),
        (Some(_), Some(_)) => {
            return Err(format!("source {name:?} has both file and command, only one is allowed"));
        }
        (None, None) => return Err(format!("source {name:?} needs either file or command")),
    };
    Ok(SourceSpec { name, kind })
}

/// Uses the short file name where it is unique and the path as typed where it is not.
fn file_source_names(files: &[PathBuf], taken: &[String]) -> Vec<String> {
    let short_names: Vec<String> = files.iter().map(|path| short_name(path)).collect();
    let is_unique = |name: &String| {
        let uses = short_names.iter().filter(|other| *other == name).count();
        uses == 1 && !taken.contains(name)
    };
    let choose = |(path, short): (&PathBuf, &String)| {
        if is_unique(short) { short.clone() } else { strip_controls(&path.to_string_lossy()) }
    };
    files.iter().zip(&short_names).map(choose).collect()
}

fn short_name(path: &Path) -> String {
    if is_standard_input(path) {
        return STANDARD_INPUT_NAME.into();
    }
    strip_controls(&path.file_name().unwrap_or(path.as_os_str()).to_string_lossy())
}

fn check(names: &[String]) -> Result<(), String> {
    if names.len() > MAX_SOURCES {
        return Err(format!("{} sources given, at most {MAX_SOURCES} are supported", names.len()));
    }
    let mut seen = HashSet::new();
    match names.iter().find(|name| !seen.insert(*name)) {
        Some(repeated) => Err(format!("source {repeated:?} is given twice")),
        None => Ok(()),
    }
}
