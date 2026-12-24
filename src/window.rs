//! The window. Everything that needs a display is in this module.

use std::io::Write;
use std::sync::mpsc::Receiver;

use gpui::{
    App, AppContext, Bounds, KeyBinding, Menu, MenuItem, TitlebarOptions, WindowBounds, WindowOptions,
};
use gpui::{actions, px, size};
use gpui_component::Root;

use crate::entry::LogEntry;
use crate::filter::Filter;
use crate::sources::{Sources, StopFlag};

/// Names a key together with Cmd on macOS and Ctrl elsewhere.
macro_rules! command_key {
    ($key:literal) => {
        if cfg!(target_os = "macos") { concat!("cmd-", $key) } else { concat!("ctrl-", $key) }
    };
}

mod details;
mod empty;
mod filter_bar;
mod log_list;
mod log_row;
mod main_view;
mod sidebar;
mod state;
mod status_bar;
mod text;
mod theme;
mod toolbar;

use main_view::MainView;
use state::WindowState;

const TITLE: &str = "river-logs";
const WINDOW_WIDTH: f32 = 1200.0;
const WINDOW_HEIGHT: f32 = 760.0;
const MIN_WIDTH: f32 = 600.0;
const MIN_HEIGHT: f32 = 400.0;

actions!(river_logs, [Quit, FocusFilter, FocusExclusion, Dismiss, TogglePause, ToggleSources]);

pub struct Setup {
    pub sources: Sources,
    pub entries: Receiver<LogEntry>,
    pub names: Vec<String>,
    pub filter: Filter,
    pub max_lines: usize,
    pub stop: StopFlag,
}

/// Explains a missing display before anything is started.
pub fn check_display() -> Result<(), String> {
    let is_set = |name| std::env::var_os(name).is_some_and(|value| !value.is_empty());
    if cfg!(target_os = "linux") && !is_set("WAYLAND_DISPLAY") && !is_set("DISPLAY") {
        return Err("--gui needs a display, neither WAYLAND_DISPLAY nor DISPLAY is set".into());
    }
    Ok(())
}

/// Shows the window until it is closed. On macOS the program may end inside this call.
pub fn run(setup: Setup) {
    gpui_platform::application().with_assets(gpui_kit_assets::Assets).run(move |cx| {
        gpui_component::init(cx);
        bind_keys(cx);
        cx.set_menus([Menu::new(TITLE).items([MenuItem::action("Quit", Quit)])]);
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.on_window_closed(|cx, _| cx.quit()).detach();

        let source_states = setup.sources.states();
        // Dropping the sources waits until their commands are gone. Nothing after `run` is certain
        // to happen, so this is the place for it.
        let mut sources = Some(setup.sources);
        cx.on_app_quit(move |_| {
            drop(sources.take());
            async {}
        })
        .detach();

        let state = WindowState::new(setup.names, setup.filter, setup.max_lines);
        let (entries, stop) = (setup.entries, setup.stop);
        let opened = cx.open_window(window_options(cx), move |window, cx| {
            let view = cx.new(|cx| MainView::new(state, entries, source_states, stop, window, cx));
            cx.new(|cx| Root::new(view, window, cx))
        });
        cx.spawn(async move |cx| {
            if let Err(error) = opened.await {
                // Unlike eprintln, this does not panic when the terminal is gone.
                let _ = writeln!(std::io::stderr(), "river-logs: cannot open a window: {error}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.activate(true);
    });
}

fn window_options(cx: &App) -> WindowOptions {
    let bounds = Bounds::centered(None, size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)), cx);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(MIN_WIDTH), px(MIN_HEIGHT))),
        titlebar: Some(TitlebarOptions { title: Some(TITLE.into()), ..TitlebarOptions::default() }),
        ..WindowOptions::default()
    }
}

fn bind_keys(cx: &mut App) {
    let view = Some(main_view::KEY_CONTEXT);
    cx.bind_keys([
        KeyBinding::new(command_key!("q"), Quit, None),
        KeyBinding::new(command_key!("w"), Quit, None),
        KeyBinding::new(command_key!("f"), FocusFilter, view),
        KeyBinding::new(command_key!("shift-f"), FocusExclusion, view),
        KeyBinding::new(command_key!("p"), TogglePause, view),
        KeyBinding::new(command_key!("b"), ToggleSources, view),
        KeyBinding::new("escape", Dismiss, view),
    ]);
    log_list::bind_keys(cx);
}
