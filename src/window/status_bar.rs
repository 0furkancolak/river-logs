//! The bottom row: whether the log is live, how much is shown, and messages.

use gpui::prelude::*;
use gpui::{Context, div};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme, Sizable};

use super::main_view::MainView;

impl MainView {
    pub fn render_status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, danger) = (theme.muted_foreground, theme.red);
        let counts = match self.state.selected_count() {
            0 | 1 => format!("Lines shown: {}", self.state.store.shown_len()),
            selected => format!("Lines shown: {}, selected: {selected}", self.state.store.shown_len()),
        };
        let message = match &self.filter_error {
            Some(error) => {
                div().text_color(danger).child(format!("{error} (the last valid filter is in use)"))
            }
            None => div().text_color(muted).children(self.feedback.clone()),
        };
        div()
            .flex_none()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_3()
            .px_2()
            .py_1()
            .border_t_1()
            .border_color(theme.border)
            .child(self.render_pause_button(cx))
            .child(div().text_color(muted).child(counts))
            .child(message.min_w_0())
    }

    fn render_pause_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let label = if self.state.is_paused() {
            format!("Paused, {} new: go to end", self.state.store.new_lines())
        } else {
            "Live: pause".into()
        };
        Button::new("pause")
            .label(label)
            .xsmall()
            .on_click(cx.listener(|this, _, _, cx| this.toggle_pause(cx)))
    }
}
