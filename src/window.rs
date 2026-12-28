//! The window. Everything that needs a display is in this module.

use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;
use std::sync::mpsc::Receiver;

use gpui::{App, AppContext, Bounds, TitlebarOptions, Window, WindowBounds, WindowOptions};
use gpui::{actions, point, px, size};
use gpui_component::Root;

use crate::entry::LogEntry;
use crate::filter::{Filter, FilterSpec};
use crate::settings::{SettingsFile, WindowSettings};
use crate::sources::{Sources, StopFlag};
use crate::view_options::ViewOptions;

mod conditions;
mod details;
mod display;
mod empty;
mod groups;
mod histogram;
mod icons;
mod keys;
mod log_list;
mod log_row;
mod main_view;
mod map;
mod opening;
mod overview;
mod side_panel;
mod state;
mod status_bar;
mod text;
mod theme;
mod toolbar;
mod update_bar;
mod widgets;

use icons::Icons;
use main_view::{Feed, MainView};
use state::WindowState;

const TITLE: &str = "river-logs";
const WINDOW_WIDTH: f32 = 1200.0;
const WINDOW_HEIGHT: f32 = 760.0;
const MIN_WIDTH: f32 = 600.0;
const MIN_HEIGHT: f32 = 400.0;

actions!(
    river_logs,
    [
        Quit,
        FocusFilter,
        FocusExclusion,
        Dismiss,
        TogglePause,
        ShowSavedFilters,
        ToggleGroups,
        ToggleLanes,
        ToggleOrder,
        ToggleSidePanel,
        ChangeAppearance,
        Export,
        OpenFiles
    ]
);

pub struct Setup {
    pub sources: Sources,
    pub entries: Receiver<LogEntry>,
    pub names: Vec<String>,
    pub view: ViewOptions,
    pub stop: StopFlag,
}

/// Explains a missing display before anything is started.
pub fn check_display() -> Result<(), String> {
    if !display::is_available() {
        return Err("--gui needs a display, neither WAYLAND_DISPLAY nor DISPLAY is set".into());
    }
    Ok(())
}

/// Shows the window until it is closed. On macOS the program may end inside this call.
pub fn run(setup: Setup) {
    display::application().with_assets(Icons).run(move |cx| {
        gpui_component::init(cx);
        keys::bind_keys(cx);
        log_list::bind_keys(cx);
        keys::set_menus(cx);
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.on_window_closed(|cx, _| cx.quit()).detach();

        let source_states = setup.sources.states();
        let settings = setup.view.settings.clone();
        let (view, saved) = restore(setup.view, &setup.names);
        let size = saved.size;
        let current = Rc::new(RefCell::new(saved.clone()));
        let remembered = current.clone();
        // Dropping the sources waits until their commands are gone. Nothing after `run` is certain
        // to happen, so this is the place for it.
        let sources = Rc::new(RefCell::new(Some(setup.sources)));
        let running = sources.clone();
        let started = sources.clone();
        cx.on_app_quit(move |_| {
            drop(running.take());
            remember(&settings, &saved, &remembered.borrow());
            async {}
        })
        .detach();

        let settings = view.settings.clone();
        let state = WindowState::new(setup.names, view);
        let feed = Feed { entries: setup.entries, source_states, sources, stop: setup.stop };
        let connected = display::connect(cx);
        cx.spawn(async move |cx| {
            let result = async {
                connected.await?;
                let options = cx.update(|cx| window_options(size, cx));
                let build = move |window: &mut Window, cx: &mut App| {
                    let view = cx.new(|cx| MainView::new(state, feed, settings, current, window, cx));
                    cx.new(|cx| Root::new(view, window, cx))
                };
                cx.open_window(options, build).await
            };
            if let Err(error) = result.await {
                // Their commands would outlive the program.
                drop(started.take());
                fail(&error);
            }
        })
        .detach();
        cx.activate(true);
    });
}

/// Takes over the filter and the columns of the last time, unless the command line has its own.
fn restore(mut view: ViewOptions, names: &[String]) -> (ViewOptions, WindowSettings) {
    let saved = match view.settings.read() {
        Ok(settings) => settings.window,
        Err(reason) => {
            report(&reason);
            WindowSettings::default()
        }
    };
    if *view.filter.spec() == FilterSpec::default()
        && let Ok(filter) = Filter::compile(saved.filter.to_spec(names))
    {
        view.filter = filter;
    }
    if view.columns.is_empty() {
        view.columns.clone_from(&saved.columns);
    }
    (view, saved)
}

fn remember(settings: &SettingsFile, before: &WindowSettings, now: &WindowSettings) {
    if before == now {
        return;
    }
    if let Err(reason) = settings.change(|settings| settings.window = now.clone()) {
        report(&reason);
    }
}

fn report(message: &str) {
    // Unlike eprintln, this does not panic when the terminal is gone.
    let _ = writeln!(std::io::stderr(), "river-logs: {message}");
}

/// Ends the program at once, because quitting the application would report success.
fn fail(error: &impl std::fmt::Display) -> ! {
    report(&format!("cannot open a window: {error:#}"));
    std::process::exit(i32::from(crate::FAILURE))
}

fn window_options(remembered_size: Option<(f32, f32)>, cx: &App) -> WindowOptions {
    let (width, height) = remembered_size.unwrap_or((WINDOW_WIDTH, WINDOW_HEIGHT));
    let wanted = size(px(width.max(MIN_WIDTH)), px(height.max(MIN_HEIGHT)));
    let bounds = Bounds::centered(None, wanted, cx);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        // The desktop finds the icon of the window by this name.
        app_id: Some(TITLE.into()),
        window_min_size: Some(size(px(MIN_WIDTH), px(MIN_HEIGHT))),
        // On macOS the toolbar takes the place of the title bar.
        titlebar: Some(TitlebarOptions {
            title: Some(TITLE.into()),
            appears_transparent: cfg!(target_os = "macos"),
            traffic_light_position: Some(point(px(13.0), px(13.0))),
        }),
        ..WindowOptions::default()
    }
}
