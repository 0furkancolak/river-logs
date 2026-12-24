//! Turns the parsed options into running sources and one of the two outputs.

use std::io::{self, IsTerminal};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};

use crate::cli::{Options, OutputMode};
use crate::filter::Filter;
use crate::sources::{Sources, StopFlag};
use crate::{config, plain, screen, worker};

pub fn follow(options: Options) -> Result<(), String> {
    let specs = config::collect_sources(options.config.as_deref(), &options.files)?;
    let filter = Filter::new(&options.filter, options.min_level);
    let names: Vec<String> = specs.iter().map(|spec| spec.name.clone()).collect();
    let use_plain = options.output == OutputMode::Plain || !has_terminal();

    let stop = stop_on_signals().map_err(|error| format!("cannot handle signals: {error}"))?;
    let (sources, entries) = Sources::start(specs, options.initial_lines, stop.clone())
        .map_err(|error| format!("cannot start the sources: {error}"))?;

    let is_stopped = || stop.load(Ordering::Relaxed);
    let result = if use_plain {
        worker::run(is_stopped, move || plain::run(&entries, &names, &filter))
    } else {
        // A closed terminal sends no signal when it is not the controlling one.
        let must_end = || is_stopped() || !has_terminal();
        let stop = stop.clone();
        worker::run(must_end, move || screen::run(&entries, &names, filter, options.max_lines, &stop))
    };
    drop(sources);
    result.map_err(|error| format!("output failed: {error}"))
}

fn has_terminal() -> bool {
    io::stdin().is_terminal() && io::stdout().is_terminal()
}

fn stop_on_signals() -> io::Result<StopFlag> {
    let stop = Arc::new(AtomicBool::new(false));
    for signal in [SIGINT, SIGTERM, SIGHUP] {
        signal_hook::flag::register(signal, stop.clone())?;
    }
    Ok(stop)
}
