//! Reads the TOML file and gives every source a distinct name.

use std::collections::HashSet;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::sanitize::strip_controls;
use crate::sources::{SourceKind, SourceSpec};

#[cfg(test)]
mod tests;

const MAX_CONFIG_BYTES: u64 = 1024 * 1024;
const MAX_SOURCES: usize = 64;
/// Stands for the standard input in place of a file name.
const STANDARD_INPUT_ARG: &str = "-";
const STANDARD_INPUT_NAME: &str = "stdin";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    #[serde(default, rename = "source")]
    sources: Vec<SourceTable>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceTable {
    name: String,
    file: Option<PathBuf>,
    command: Option<Vec<String>>,
}

/// Joins the sources of the config file with the files named on the command line.
pub fn collect_sources(config: Option<&Path>, files: &[PathBuf]) -> Result<Vec<SourceSpec>, String> {
    let mut specs = match config {
        Some(path) => load(path)?,
        None => Vec::new(),
    };
    let names = file_source_names(files, &specs);
    specs.extend(files.iter().zip(names).map(|(path, name)| SourceSpec { name, kind: kind_of(path) }));
    check(&specs)?;
    Ok(specs)
}

fn kind_of(path: &Path) -> SourceKind {
    if is_standard_input(path) { SourceKind::StandardInput } else { SourceKind::File(path.into()) }
}

fn is_standard_input(path: &Path) -> bool {
    path == Path::new(STANDARD_INPUT_ARG)
}

fn load(path: &Path) -> Result<Vec<SourceSpec>, String> {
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
fn parse(text: &str, base: &Path) -> Result<Vec<SourceSpec>, String> {
    let config: Config = toml::from_str(text).map_err(|error| error.to_string())?;
    config.sources.into_iter().map(|table| to_spec(table, base)).collect()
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
fn file_source_names(files: &[PathBuf], configured: &[SourceSpec]) -> Vec<String> {
    let short_names: Vec<String> = files.iter().map(|path| short_name(path)).collect();
    let is_unique = |name: &String| {
        let uses = short_names.iter().filter(|other| *other == name).count();
        uses == 1 && configured.iter().all(|spec| spec.name != *name)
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

fn check(specs: &[SourceSpec]) -> Result<(), String> {
    if specs.is_empty() {
        return Err("the config file defines no [[source]]".into());
    }
    if specs.len() > MAX_SOURCES {
        return Err(format!("{} sources given, at most {MAX_SOURCES} are supported", specs.len()));
    }
    let mut seen = HashSet::new();
    match specs.iter().find(|spec| !seen.insert(&spec.name)) {
        Some(repeated) => Err(format!("source {:?} is given twice", repeated.name)),
        None => Ok(()),
    }
}
