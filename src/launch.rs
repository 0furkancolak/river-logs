//! What differs when the program is opened by a double click instead of from a terminal.

use std::env;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

/// Where users install commands. Programs opened from the desktop get a PATH without them. On Windows
/// they get the same PATH as a console.
const USUAL_COMMAND_DIRECTORIES: &[&str] =
    if cfg!(windows) { &[] } else { &["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"] };

/// The arguments of the program. A double click gives none and no terminal to answer in, so it
/// shows the window.
pub fn arguments() -> Vec<OsString> {
    let given: Vec<OsString> = env::args_os().skip(1).collect();
    if !given.is_empty() || !is_opened_by_double_click() {
        return given;
    }
    leave_root_directory();
    vec!["--gui".into()]
}

#[cfg(unix)]
fn is_opened_by_double_click() -> bool {
    env::current_exe().is_ok_and(|program| is_in_bundle(&program))
}

/// Windows then opens a new console, while a shell shares its own.
#[cfg(windows)]
fn is_opened_by_double_click() -> bool {
    crate::own_console::exists()
}

#[cfg(unix)]
fn is_in_bundle(program: &Path) -> bool {
    let Some(directory) = program.parent() else {
        return false;
    };
    let bundle = directory.parent().and_then(Path::parent);
    directory.ends_with("Contents/MacOS") && bundle.and_then(Path::extension) == Some(OsStr::new("app"))
}

/// macOS starts applications in `/`, where nothing can be written.
fn leave_root_directory() {
    let is_in_root = env::current_dir().is_ok_and(|directory| directory == Path::new("/"));
    if is_in_root && let Some(home) = env::home_dir() {
        // Staying in `/` is only less convenient.
        let _ = env::set_current_dir(home);
    }
}

/// The PATH for the commands of the sources.
pub fn command_path() -> OsString {
    with_usual_directories(&env::var_os("PATH").unwrap_or_default())
}

fn with_usual_directories(path: &OsStr) -> OsString {
    let mut directories: Vec<PathBuf> =
        if path.is_empty() { Vec::new() } else { env::split_paths(path).collect() };
    for usual in USUAL_COMMAND_DIRECTORIES.iter().map(PathBuf::from) {
        if !directories.contains(&usual) {
            directories.push(usual);
        }
    }
    // Only a directory with a separator in its name cannot be joined, and splitting makes none.
    env::join_paths(directories).unwrap_or_else(|_| path.into())
}
