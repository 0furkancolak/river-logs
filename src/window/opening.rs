//! Opening files while the window is shown. It starts with this when no source was given.

use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{App, Context, Div, FontWeight, PathPromptOptions, Pixels, Window, div, px};
use gpui_component::button::ButtonVariants;
use gpui_component::input::Input;
use gpui_component::{ActiveTheme, IconName};

use super::OpenFiles;
use super::main_view::{KEY_CONTEXT, MainView};
use super::theme::{CONTROL_HEIGHT, Palette};
use super::widgets::{text_button, title};
use crate::config::{self, Config};
use crate::rules::{AlertWatch, Highlighter};

const PAGE_WIDTH: Pixels = px(520.0);
const COMMAND_WIDTH: Pixels = px(296.0);
/// Lower windows would cut off the title of the page.
const MIN_HEIGHT_WITH_EXAMPLES: Pixels = px(480.0);
const PURPOSE: &str = "river-logs follows several log files and commands at once and shows their lines in one \
    table. You can filter them by text, level, source and time. The files are only read. A TOML file can \
    define commands as sources, such as journalctl on another computer.";
const EXAMPLES: [(&str, &str); 3] = [
    ("river-logs --gui app.log api.log", "Open files in this window"),
    ("docker logs -f db | river-logs --gui -", "Read what a command prints"),
    ("river-logs app.log", "Follow a file inside the terminal"),
];

impl MainView {
    /// Asks for files. Without the dialog of the system, which Linux may lack, a path is typed.
    pub fn choose_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let options = PathPromptOptions { files: true, directories: false, multiple: true, prompt: None };
        let answer = cx.prompt_for_paths(options);
        cx.spawn_in(window, async move |this, cx| {
            let answer = answer.await;
            // The window can be closed by now, then there is nothing to open.
            let _ = this.update_in(cx, |this, window, cx| match answer {
                Ok(Ok(Some(paths))) => this.open(&paths, window, cx),
                Ok(Ok(None)) => {}
                Ok(Err(_)) | Err(_) => this.ask_for_path(window, cx),
            });
        })
        .detach();
    }

    fn ask_for_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.asks_for_path = true;
        self.feedback = Some("This system offers no file dialog, a path can be typed instead".into());
        self.path_input.update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    pub fn open_typed_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.path_input.read(cx).value().trim().to_string();
        if !typed.is_empty() {
            self.open(&[expand_home(&typed)], window, cx);
        }
    }

    fn open(&mut self, paths: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        match self.start_sources(paths) {
            Ok(count) => {
                self.feedback = Some(format!("Opened sources: {count}").into());
                self.asks_for_path = false;
                self.path_input.update(cx, |input, cx| input.set_value("", window, cx));
                self.list_focus.focus(window, cx);
            }
            Err(reason) => self.feedback = Some(reason.into()),
        }
        cx.notify();
    }

    fn start_sources(&mut self, paths: &[PathBuf]) -> Result<usize, String> {
        let Config { sources, highlights, alerts } = config::open_more(&self.state.names, paths)?;
        let highlighter = Highlighter::compile(&highlights)?;
        let alerts = AlertWatch::compile(&alerts)?;
        self.state.add_rules(highlighter, alerts);
        let count = sources.len();
        for source in sources {
            // Before its thread starts, so that no line arrives from an unknown source.
            self.state.add_source(source.name);
            self.feed.start(source.kind).map_err(|error| format!("cannot start the source: {error}"))?;
        }
        Ok(count)
    }

    /// Fills the window while there is no source at all.
    pub fn render_start(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let choose = text_button("choose-files", "Choose files")
            .primary()
            .icon(IconName::FolderOpen)
            .tooltip_with_action("Open log files or a TOML file", &OpenFiles, Some(KEY_CONTEXT))
            .on_click(cx.listener(|this, _, window, cx| this.choose_files(window, cx)));
        let column = div()
            .w_full()
            .max_w(PAGE_WIDTH)
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(title("Which logs do you want to follow?"))
            .child(div().text_color(palette.muted).child(PURPOSE))
            .children(self.feedback.clone().map(|problem| div().text_color(palette.error).child(problem)))
            .child(div().flex().child(choose))
            .child(self.render_path_input(cx))
            .when(window.viewport_size().height >= MIN_HEIGHT_WITH_EXAMPLES, |column| {
                column.child(render_examples(cx))
            });
        div()
            .id("start")
            .track_focus(&self.list_focus)
            .flex_1()
            .min_h_0()
            .p(px(16.0))
            .flex()
            .items_center()
            .justify_center()
            .bg(palette.panel)
            .child(column)
    }

    /// A row for a path, for systems without a file dialog.
    pub fn render_path_row(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let palette = Palette::of(cx);
        self.asks_for_path.then(|| {
            div()
                .flex_none()
                .px(px(12.0))
                .py(px(8.0))
                .border_b_1()
                .border_color(palette.border)
                .child(self.render_path_input(cx))
        })
    }

    fn render_path_input(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let open = text_button("open-path", "Open")
            .on_click(cx.listener(|this, _, window, cx| this.open_typed_path(window, cx)));
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(div().flex_1().min_w_0().child(Input::new(&self.path_input).h(CONTROL_HEIGHT)))
            .child(open)
    }
}

/// What the terminal offers in addition, each with its command.
fn render_examples(cx: &App) -> Div {
    let palette = Palette::of(cx);
    let rows = EXAMPLES.map(|(command, purpose)| {
        let command = div()
            .flex_none()
            .w(COMMAND_WIDTH)
            .truncate()
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(cx.theme().mono_font_size)
            .child(command);
        div()
            .h(px(32.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .border_t_1()
            .border_color(palette.border)
            .child(command)
            .child(div().min_w_0().truncate().text_color(palette.muted).child(purpose))
    });
    div()
        .flex()
        .flex_col()
        .child(div().pb(px(8.0)).font_weight(FontWeight::SEMIBOLD).child("From a terminal you can also use"))
        .children(rows)
}

/// Shells replace a leading `~/`, here nobody else does. Windows also writes it as `~\`.
fn expand_home(typed: &str) -> PathBuf {
    let below_home = typed.strip_prefix('~').and_then(|rest| rest.strip_prefix(std::path::is_separator));
    match (below_home, std::env::home_dir()) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => typed.into(),
    }
}
