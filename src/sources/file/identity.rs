//! Finds out whether a path still leads to a file that is open.

use std::fs::{File, Metadata};
use std::io;
use std::path::Path;

#[cfg(unix)]
pub fn is_same_file(open: &File, _path: &Path, at_path: &Metadata) -> io::Result<bool> {
    use std::os::unix::fs::MetadataExt;

    let own = open.metadata()?;
    Ok((own.dev(), own.ino()) == (at_path.dev(), at_path.ino()))
}

/// The metadata of Windows does not tell which file it belongs to, so the path is opened.
#[cfg(windows)]
pub fn is_same_file(open: &File, path: &Path, _at_path: &Metadata) -> io::Result<bool> {
    use same_file::Handle;

    Ok(Handle::from_file(open.try_clone()?)? == Handle::from_path(path)?)
}
