//! The top row: the name, the search and the main actions.

use gpui::prelude::*;
use gpui::{Context, FontWeight, Window, div, px};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::Input;
use gpui_component::kbd::Kbd;
use gpui_component::{ActiveTheme, Icon, IconName, Sizable};

use super::main_view::{KEY_CONTEXT, MainView, WindowWidth};
use super::theme::{self, Palette, TITLE_SIZE};
use super::{FocusFilter, TITLE, TogglePause, ToggleSources, text};

const HEIGHT: f32 = 56.0;
const SEARCH_MAX_WIDTH: f32 = 480.0;

impl MainView {
    pub fn render_toolbar(
        &self,
        width: WindowWidth,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let shows_shortcut = width == WindowWidth::Wide;
        let shortcut = Kbd::binding_for_action(&FocusFilter, Some(KEY_CONTEXT), window);
        let search = Input::new(&self.include_input)
            .prefix(Icon::new(IconName::Search).small().text_color(palette.muted))
            .when_some(shortcut.filter(|_| shows_shortcut), Input::suffix)
            .cleanable(true);
        div()
            .flex_none()
            .h(px(HEIGHT))
            .px_3()
            .flex()
            .items_center()
            .gap_3()
            .bg(palette.surface)
            .child(self.render_sources_button(cx))
            .child(div().flex_none().text_size(TITLE_SIZE).font_weight(FontWeight::SEMIBOLD).child(TITLE))
            .child(div().flex_1().min_w_0().child(div().w_full().max_w(px(SEARCH_MAX_WIDTH)).child(search)))
            .child(render_theme_button(cx))
            .child(self.render_pause_button(cx))
    }

    fn render_sources_button(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        Button::new("toggle-sources")
            .ghost()
            .icon(IconName::PanelLeft)
            .accessibility_label("Show or hide the sources")
            .tooltip_with_action("Show or hide the sources", &ToggleSources, Some(KEY_CONTEXT))
            .on_click(cx.listener(|this, _, window, cx| this.toggle_sources(window, cx)))
    }

    /// Going back to the end is the main action while paused, pausing is not while live.
    fn render_pause_button(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let new_lines = self.state.store.new_lines();
        let button = Button::new("pause").on_click(cx.listener(|this, _, _, cx| this.toggle_pause(cx)));
        if !self.state.is_paused() {
            return button.outline().icon(IconName::Pause).label("Pause").tooltip_with_action(
                "Stop scrolling, new lines are still collected",
                &TogglePause,
                Some(KEY_CONTEXT),
            );
        }
        let label = match new_lines {
            0 => "Go live".into(),
            new_lines => format!("Go live ({} new)", text::count(new_lines)),
        };
        button.primary().icon(IconName::Play).label(label).tooltip_with_action(
            "Follow the newest lines again",
            &TogglePause,
            Some(KEY_CONTEXT),
        )
    }
}

fn render_theme_button(cx: &mut Context<MainView>) -> impl IntoElement + use<> {
    let is_dark = cx.theme().is_dark();
    let (icon, name) =
        if is_dark { (IconName::Sun, "Use light colors") } else { (IconName::Moon, "Use dark colors") };
    Button::new("theme")
        .ghost()
        .icon(icon)
        .accessibility_label(name)
        .tooltip(name)
        .on_click(cx.listener(|_, _, _, cx| theme::toggle_mode(cx)))
}
