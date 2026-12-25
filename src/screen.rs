//! The live screen.

use std::io;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyEventKind};
use ratatui::crossterm::execute;
use ratatui::crossterm::style::Print;

use crate::entry::LogEntry;
use crate::sources::StopFlag;
use crate::view_options::ViewOptions;

mod draw;
mod keys;
mod pages;
mod view;

use keys::Outcome;
use view::View;

/// Upper limit for the delay before a key press is handled.
const FRAME_TIME: Duration = Duration::from_millis(50);

const BELL: char = '\u{7}';

/// Drawing to a closed terminal fails, which is how the screen notices it. On macOS nothing else
/// tells it when no signal arrives.
const REDRAW_INTERVAL: Duration = Duration::from_secs(1);

pub fn run(
    entries: &Receiver<LogEntry>,
    names: &[String],
    options: ViewOptions,
    stop: &StopFlag,
) -> io::Result<()> {
    let mut view = View::new(names, options);
    let mut terminal = ratatui::try_init()?;
    let result = show(&mut terminal, &mut view, entries, stop);
    let cursor_shown = terminal.show_cursor();
    let restored = ratatui::try_restore();
    // Dropping it would print an error if the cursor could not be shown. Without a terminal that
    // print panics, and the crash would leave the commands of the sources running.
    std::mem::forget(terminal);
    result.and(cursor_shown).and(restored)
}

fn show(
    terminal: &mut DefaultTerminal,
    view: &mut View,
    entries: &Receiver<LogEntry>,
    stop: &StopFlag,
) -> io::Result<()> {
    let events = read_events()?;
    let mut is_outdated = true;
    let mut last_drawn = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        if is_outdated || last_drawn.elapsed() >= REDRAW_INTERVAL {
            last_drawn = Instant::now();
            terminal.draw(|frame| draw::draw(frame, view))?;
            if view.take_signal() {
                execute!(io::stdout(), Print(BELL))?;
            }
        }
        let has_new_lines = collect_for_one_frame(view, entries);
        let input = handle_input(view, &events)?;
        if input == Input::Quit {
            break;
        }
        is_outdated = has_new_lines || input == Input::Handled;
    }
    Ok(())
}

/// Takes entries until the frame time is over and tells whether there were any.
fn collect_for_one_frame(view: &mut View, entries: &Receiver<LogEntry>) -> bool {
    let deadline = Instant::now() + FRAME_TIME;
    let mut has_new_lines = false;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return has_new_lines;
        }
        match entries.recv_timeout(left) {
            Ok(entry) => {
                view.push(entry);
                has_new_lines = true;
            }
            Err(RecvTimeoutError::Timeout) => return has_new_lines,
            // Only happens while stopping. Sleeping keeps the last frames from spinning.
            Err(RecvTimeoutError::Disconnected) => thread::sleep(left),
        }
    }
}

#[derive(PartialEq)]
enum Input {
    Nothing,
    Handled,
    Quit,
}

fn handle_input(view: &mut View, events: &Receiver<io::Result<Event>>) -> io::Result<Input> {
    let mut input = Input::Nothing;
    loop {
        let event = match events.try_recv() {
            Ok(event) => event?,
            Err(TryRecvError::Empty) => return Ok(input),
            Err(TryRecvError::Disconnected) => return Err(io::Error::other("reading keys ended")),
        };
        input = Input::Handled;
        if let Event::Key(key) = event
            && key.kind != KeyEventKind::Release
            && keys::handle(key, view) == Outcome::Quit
        {
            return Ok(Input::Quit);
        }
    }
}

/// Reads in a thread of its own, because reading from a closed terminal never returns.
fn read_events() -> io::Result<Receiver<io::Result<Event>>> {
    let (sender, events) = mpsc::channel();
    thread::Builder::new().spawn(move || {
        loop {
            let event = event::read();
            let has_failed = event.is_err();
            if sender.send(event).is_err() || has_failed {
                return;
            }
        }
    })?;
    Ok(events)
}
