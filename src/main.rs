mod app;
mod cli;
mod config;
mod entry;
mod export;
mod filter;
mod labels;
mod launch;
#[cfg(windows)]
mod own_console;
mod pattern;
mod plain;
mod private_file;
mod rules;
mod sanitize;
mod screen;
mod settings;
mod similar;
mod sources;
mod stop_request;
mod store;
mod timeline;
#[cfg(feature = "gui")]
mod update;
mod view_options;
#[cfg(feature = "gui")]
mod window;
mod worker;

use std::io::Write;
use std::process::ExitCode;

use cli::Command;

const FAILURE: u8 = 2;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            // Unlike eprintln, this does not panic when the terminal is gone.
            let _ = writeln!(std::io::stderr(), "river-logs: {message}");
            ExitCode::from(FAILURE)
        }
    }
}

fn run() -> Result<(), String> {
    match cli::parse(launch::arguments().into_iter())? {
        Command::Help => print!("{}", cli::HELP),
        Command::Version => println!("river-logs {}", env!("CARGO_PKG_VERSION")),
        Command::Follow(options) => app::follow(*options)?,
    }
    Ok(())
}
