//! What stands in the place of the log while there is nothing to show.

use gpui::prelude::*;
use gpui::{AnyElement, App, Context, FontWeight, div, px};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::spinner::Spinner;
use gpui_component::{ActiveTheme, Icon, IconName, Sizable};

use super::main_view::MainView;
use super::theme::{BODY_SIZE, Palette, SECTION_SIZE};
use crate::sources::SourceState;

const TEXT_WIDTH: f32 = 320.0;
const ICON_SIZE: f32 = 32.0;

impl MainView {
    pub fn render_empty_log(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let icon = |name| Icon::new(name).size(px(ICON_SIZE)).text_color(palette.muted).into_any_element();
        if self.state.store.end_sequence() > 0 {
            let action = Button::new("clear-filters")
                .primary()
                .label("Clear filters")
                .on_click(cx.listener(|this, _, window, cx| this.clear_filter(window, cx)));
            return page(
                icon(IconName::Search),
                "No matching lines",
                "Every line is hidden by the search, the level or the switches of the sources.",
                cx,
            )
            .child(action)
            .into_any_element();
        }
        if self.state.source_states.iter().all(|state| *state == SourceState::Ended) {
            let text = "The sources ended without a single line.";
            return page(icon(IconName::Inbox), "Nothing arrived", text, cx).into_any_element();
        }
        let spinner = Spinner::new().large().color(palette.accent).into_any_element();
        let text = "The sources are being followed. Lines appear here as soon as they are written.";
        page(spinner, "Waiting for the first line", text, cx).into_any_element()
    }
}

fn page(icon: AnyElement, title: &'static str, text: &'static str, cx: &App) -> gpui::Div {
    div()
        .font_family(cx.theme().font_family.clone())
        .text_size(BODY_SIZE)
        .absolute()
        .inset_0()
        .p_4()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_3()
        .child(icon)
        .child(div().text_size(SECTION_SIZE).font_weight(FontWeight::SEMIBOLD).child(title))
        .child(div().max_w(px(TEXT_WIDTH)).text_center().text_color(Palette::of(cx).muted).child(text))
}
