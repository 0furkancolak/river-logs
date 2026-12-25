//! Opening files while the window is shown. It starts with this when no source was given.

use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{Context, FontWeight, PathPromptOptions, Window, div, px, svg};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::Input;
use gpui_component::{IconName, Sizable};

use super::main_view::{KEY_CONTEXT, MainView};
use super::theme::{BODY_SIZE, Palette, SECTION_SIZE};
use super::{OpenFiles, icons};
use crate::config::{self, Config};
use crate::rules::{AlertWatch, Highlighter};

const PAGE_WIDTH: f32 = 420.0;
const LOGO_SIZE: f32 = 72.0;
const PATH_WIDTH: f32 = 360.0;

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
    pub fn render_start(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let choose = Button::new("choose-files")
            .primary()
            .icon(IconName::FileText)
            .label("Choose files")
            .tooltip_with_action("Open log files or a TOML file", &OpenFiles, Some(KEY_CONTEXT))
            .on_click(cx.listener(|this, _, window, cx| this.choose_files(window, cx)));
        let text = "Choose log files, or a TOML file that defines sources such as an ssh command.";
        div()
            .id("start")
            .track_focus(&self.list_focus)
            .flex_1()
            .min_h_0()
            .p_4()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .text_size(BODY_SIZE)
            .child(svg().path(icons::LOGO).size(px(LOGO_SIZE)).text_color(palette.accent))
            .child(div().text_size(SECTION_SIZE).font_weight(FontWeight::SEMIBOLD).child("Open a log"))
            .child(div().max_w(px(PAGE_WIDTH)).text_center().text_color(palette.muted).child(text))
            .child(choose)
            .child(self.render_path_input(cx))
    }

    /// A row for a path, for systems without a file dialog.
    pub fn render_path_row(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let palette = Palette::of(cx);
        self.asks_for_path.then(|| {
            div()
                .flex_none()
                .px_3()
                .py_2()
                .bg(palette.surface)
                .border_b_1()
                .border_color(palette.border)
                .child(self.render_path_input(cx))
        })
    }

    fn render_path_input(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let open = Button::new("open-path")
            .label("Open")
            .small()
            .outline()
            .on_click(cx.listener(|this, _, window, cx| this.open_typed_path(window, cx)));
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().w(px(PATH_WIDTH)).child(Input::new(&self.path_input).small()))
            .child(open)
    }
}

/// Shells replace a leading `~/`, here nobody else does.
fn expand_home(typed: &str) -> PathBuf {
    match (typed.strip_prefix("~/"), std::env::home_dir()) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => typed.into(),
    }
}
