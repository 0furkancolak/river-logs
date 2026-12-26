//! Files and directories that only the user may read.

use std::fs::{DirBuilder, File, OpenOptions};
use std::io;
use std::path::Path;

/// Opens or creates a file with the given options.
#[cfg(unix)]
pub fn open(options: &mut OpenOptions, path: &Path) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;

    const OWNER_ONLY: u32 = 0o600;
    options.mode(OWNER_ONLY).open(path)
}

/// On Windows a file gets the access rules of its directory. A profile is closed to other users.
#[cfg(windows)]
pub fn open(options: &mut OpenOptions, path: &Path) -> io::Result<File> {
    options.open(path)
}

/// Creates the directory and those above it that are missing.
#[cfg(unix)]
pub fn create_directories(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;

    const OWNER_ONLY: u32 = 0o700;
    DirBuilder::new().recursive(true).mode(OWNER_ONLY).create(path)
}

#[cfg(windows)]
pub fn create_directories(path: &Path) -> io::Result<()> {
    DirBuilder::new().recursive(true).create(path)
}
