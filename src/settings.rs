//! What is remembered between two runs: named filters and the look of the window.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

mod saved_filter;
#[cfg(test)]
mod tests;

pub use saved_filter::SavedFilter;

const MAX_BYTES: u64 = 1024 * 1024;
const MAX_FILTERS: usize = 100;
const MAX_NAME_CHARS: usize = 60;
/// Filters can contain private data, so only the user may read them.
const FILE_MODE: u32 = 0o600;
const DIRECTORY_MODE: u32 = 0o700;

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Settings {
    pub filters: BTreeMap<String, SavedFilter>,
    pub window: WindowSettings,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct WindowSettings {
    pub size: Option<(f32, f32)>,
    /// `None` follows the system.
    pub is_dark: Option<bool>,
    pub filter: SavedFilter,
    pub columns: Vec<String>,
}

/// Where the settings are. Without a home directory nothing is remembered.
#[derive(Clone, Debug, Default)]
pub struct SettingsFile {
    path: Option<PathBuf>,
}

impl SettingsFile {
    /// `$XDG_CONFIG_HOME/river-logs/settings.json`, or the same below `~/.config`.
    pub fn of_user() -> Self {
        Self::below(std::env::var_os("XDG_CONFIG_HOME"), std::env::var_os("HOME"))
    }

    fn below(config_home: Option<OsString>, home: Option<OsString>) -> Self {
        let absolute = |path: OsString| Some(PathBuf::from(path)).filter(|path| path.is_absolute());
        let base = config_home
            .and_then(absolute)
            .or_else(|| home.and_then(absolute).map(|home| home.join(".config")));
        Self { path: base.map(|base| base.join("river-logs").join("settings.json")) }
    }

    /// A missing file means that nothing was saved yet.
    pub fn read(&self) -> Result<Settings, String> {
        let Some(path) = &self.path else {
            return Ok(Settings::default());
        };
        let explain = |reason: String| format!("cannot read {}: {reason}", path.display());
        let mut text = String::new();
        match fs::File::open(path) {
            Ok(file) => file.take(MAX_BYTES + 1).read_to_string(&mut text),
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Settings::default()),
            Err(error) => Err(error),
        }
        .map_err(|error| explain(error.to_string()))?;
        if text.len() as u64 > MAX_BYTES {
            return Err(explain(format!("larger than {MAX_BYTES} bytes")));
        }
        serde_json::from_str(&text).map_err(|error| explain(error.to_string()))
    }

    /// Reads the file again before the change, because another river-logs may have written it.
    /// A file that cannot be read is left alone.
    pub fn change(&self, change: impl FnOnce(&mut Settings)) -> Result<(), String> {
        let path = self.path.as_ref().ok_or("there is no home directory for the settings")?;
        let mut settings = self.read()?;
        change(&mut settings);
        let text = serde_json::to_string_pretty(&settings).map_err(|error| error.to_string())?;
        replace_file(path, &text).map_err(|error| format!("cannot write {}: {error}", path.display()))
    }

    pub fn save_filter(&self, name: &str, filter: SavedFilter) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > MAX_NAME_CHARS || name.contains(char::is_control) {
            return Err(format!("a filter needs a name of at most {MAX_NAME_CHARS} characters"));
        }
        let known = self.read()?.filters;
        if known.len() >= MAX_FILTERS && !known.contains_key(name) {
            return Err(format!("at most {MAX_FILTERS} filters can be saved"));
        }
        self.change(|settings| {
            settings.filters.insert(name.into(), filter);
        })
    }

    pub fn saved_filter(&self, name: &str) -> Result<SavedFilter, String> {
        let mut filters = self.read()?.filters;
        filters.remove(name).ok_or_else(|| {
            let names: Vec<String> = filters.into_keys().collect();
            match names.is_empty() {
                true => format!("no filter named {name:?}, none was saved yet"),
                false => format!("no filter named {name:?}, saved are: {}", names.join(", ")),
            }
        })
    }
}

/// Writes a new file next to the old one and swaps them, so that a crash leaves one of the two.
fn replace_file(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(directory) = path.parent() {
        DirBuilder::new().recursive(true).mode(DIRECTORY_MODE).create(directory)?;
    }
    let draft = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = OpenOptions::new().write(true).create(true).truncate(true).mode(FILE_MODE).open(&draft)?;
    let result = file.write_all(text.as_bytes()).and_then(|()| fs::rename(&draft, path));
    if result.is_err() {
        let _ = fs::remove_file(&draft);
    }
    result
}
