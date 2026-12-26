//! End-to-end tests that run the real program.

#[cfg(windows)]
mod console;
mod plain;
#[cfg(unix)]
mod screen;
mod support;
#[cfg(feature = "gui")]
mod window;
