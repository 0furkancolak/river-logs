//! What stands in the place of the log while there is nothing to show.

use gpui::prelude::*;
use gpui::{AnyElement, Context};
use gpui_component::button::ButtonVariants;
use gpui_component::spinner::Spinner;
use gpui_component::{IconName, Sizable};

use super::main_view::MainView;
use super::theme::Palette;
use super::widgets::{empty_icon, empty_state, text_button};
use crate::sources::SourceState;

impl MainView {
    pub fn render_empty_log(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        if self.state.store.end_sequence() > 0 {
            let clear = text_button("clear-filters", "Clear filters")
                .primary()
                .on_click(cx.listener(|this, _, window, cx| this.clear_filter(window, cx)));
            let text = "Every line is hidden by the search, the level, the chosen time or the sources.";
            let icon = empty_icon(IconName::Search, &palette);
            return empty_state(icon, "No matching lines", text, Some(clear), cx).into_any_element();
        }
        if self.state.source_states.iter().all(|state| *state == SourceState::Ended) {
            let text = "The sources ended without a single line.";
            let icon = empty_icon(IconName::Inbox, &palette);
            return empty_state(icon, "Nothing arrived", text, None, cx).into_any_element();
        }
        let spinner = Spinner::new().large().color(palette.muted).into_any_element();
        let text = "The sources are being followed. Lines appear here as soon as they are written.";
        empty_state(spinner, "Waiting for the first line", text, None, cx).into_any_element()
    }
}
