//! What differs when the program is opened by a double click instead of from a terminal.

use std::env;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

/// Where users install commands. Programs opened from the desktop get a PATH without them.
const USUAL_COMMAND_DIRECTORIES: [&str; 3] = ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"];

/// The arguments of the program. An application bundle is opened without any and has no terminal,
/// so it shows the window.
pub fn arguments() -> Vec<OsString> {
    let given: Vec<OsString> = env::args_os().skip(1).collect();
    let is_bundle = env::current_exe().is_ok_and(|program| is_in_bundle(&program));
    if !given.is_empty() || !is_bundle {
        return given;
    }
    leave_root_directory();
    vec!["--gui".into()]
}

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
    for usual in USUAL_COMMAND_DIRECTORIES.map(PathBuf::from) {
        if !directories.contains(&usual) {
            directories.push(usual);
        }
    }
    // Only a directory with a colon in its name cannot be joined, and splitting makes none.
    env::join_paths(directories).unwrap_or_else(|_| path.into())
}
