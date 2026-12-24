mod app;
mod cli;
mod config;
mod entry;
mod filter;
mod labels;
mod plain;
mod sanitize;
mod screen;
mod sources;

use std::process::ExitCode;

use cli::Command;

const FAILURE: u8 = 2;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("river-logs: {message}");
            ExitCode::from(FAILURE)
        }
    }
}

fn run() -> Result<(), String> {
    match cli::parse(std::env::args_os().skip(1))? {
        Command::Help => print!("{}", cli::HELP),
        Command::Version => println!("river-logs {}", env!("CARGO_PKG_VERSION")),
        Command::Follow(options) => app::follow(options)?,
    }
    Ok(())
}
