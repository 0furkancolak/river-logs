//! Turns the parsed options into running sources and one of the two outputs.

use std::fs::File;
use std::io::{self, IsTerminal};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};

use crate::cli::{Options, OutputMode};
use crate::config::Config;
use crate::filter::Filter;
use crate::plain::PlainOptions;
use crate::rules::{AlertWatch, Highlighter, RuleSpec};
use crate::settings::SettingsFile;
use crate::sources::{SourceKind, Sources, StopFlag};
use crate::store::Order;
use crate::view_options::ViewOptions;
#[cfg(feature = "gui")]
use crate::window;
use crate::{config, plain, screen, worker};

pub fn follow(options: Options) -> Result<(), String> {
    let Config { sources, mut highlights, mut alerts } =
        options.config.as_deref().map_or_else(|| Ok(Config::default()), config::load)?;
    let has_sources = options.config.is_some() || !options.files.is_empty();
    // Without any, the window asks for them.
    let specs = if has_sources { config::collect_sources(sources, &options.files)? } else { Vec::new() };
    let names: Vec<String> = specs.iter().map(|spec| spec.name.clone()).collect();
    let syntax = options.filter.syntax;
    let to_rule = |pattern: String| RuleSpec { pattern, syntax, color: None };
    highlights.extend(options.highlights.into_iter().map(to_rule));
    alerts.extend(options.alerts.into_iter().map(to_rule));

    let settings = SettingsFile::of_user();
    let filter = match &options.saved_filter {
        Some(name) => options.filter.over(settings.saved_filter(name)?.to_spec(&names)),
        None => options.filter,
    };
    let view = ViewOptions {
        filter: Filter::compile(filter)?,
        max_lines: options.max_lines,
        order: options.order,
        joining: options.joining,
        columns: options.columns,
        highlighter: Highlighter::compile(&highlights)?,
        alerts: AlertWatch::compile(&alerts)?,
        settings,
    };
    let reads_input = specs.iter().any(|spec| spec.kind == SourceKind::StandardInput);
    if reads_input && io::stdin().is_terminal() {
        return Err("- reads the output of another command: command | river-logs -".into());
    }
    let output = choose_output(options.output, reads_input)?;
    if matches!(output, Output::Plain) && (view.order == Order::Time || !view.columns.is_empty()) {
        return Err("--sort and --columns need the screen or the window, not the plain output".into());
    }

    let stop = stop_on_signals().map_err(|error| format!("cannot handle signals: {error}"))?;
    let (mut sources, entries) = Sources::start(specs, options.initial_lines, stop.clone())
        .map_err(|error| format!("cannot start the sources: {error}"))?;

    let is_stopped = || stop.load(Ordering::Relaxed);
    let result = match output {
        #[cfg(feature = "gui")]
        Output::Window => {
            window::run(window::Setup { sources, entries, names, view, stop });
            return Ok(());
        }
        Output::Plain => {
            sources.accept_no_more();
            let options = PlainOptions { filter: view.filter, joining: view.joining, alerts: view.alerts };
            worker::run(is_stopped, move || plain::run(&entries, &names, options))
        }
        Output::Screen => {
            sources.accept_no_more();
            // A closed terminal sends no signal when it is not the controlling one.
            let must_end = || is_stopped() || !io::stdout().is_terminal();
            let stop = stop.clone();
            worker::run(must_end, move || screen::run(&entries, &names, view, &stop))
        }
    };
    drop(sources);
    result.map_err(|error| format!("output failed: {error}"))
}

enum Output {
    Plain,
    Screen,
    #[cfg(feature = "gui")]
    Window,
}

fn choose_output(mode: OutputMode, reads_input: bool) -> Result<Output, String> {
    match mode {
        OutputMode::Plain => Ok(Output::Plain),
        OutputMode::Automatic if has_terminal(reads_input) => Ok(Output::Screen),
        OutputMode::Automatic => Ok(Output::Plain),
        #[cfg(feature = "gui")]
        OutputMode::Window => window::check_display().map(|()| Output::Window),
        #[cfg(not(feature = "gui"))]
        OutputMode::Window => Err("this build has no window, install one with: \
             cargo install --path . --features gui"
            .into()),
    }
}

/// The screen needs a terminal for its output and for the keys. While the standard input is a
/// source, the keys come from the terminal that controls the program.
fn has_terminal(reads_input: bool) -> bool {
    let has_keys = if reads_input { File::open("/dev/tty").is_ok() } else { io::stdin().is_terminal() };
    has_keys && io::stdout().is_terminal()
}

fn stop_on_signals() -> io::Result<StopFlag> {
    let stop = Arc::new(AtomicBool::new(false));
    for signal in [SIGINT, SIGTERM, SIGHUP] {
        signal_hook::flag::register(signal, stop.clone())?;
    }
    Ok(stop)
}
