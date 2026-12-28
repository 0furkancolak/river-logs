//! The bar at the top: what is followed, the search and the most common actions.

use gpui::prelude::*;
use gpui::{Anchor, Context, Pixels, Window, div, px};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::Input;
use gpui_component::kbd::Kbd;
use gpui_component::menu::{DropdownMenu, PopupMenu};
use gpui_component::{Icon, IconName, Sizable};

use super::keys::{self, MenuEntry};
use super::main_view::{KEY_CONTEXT, MainView, WindowWidth};
use super::text;
use super::theme::{BAR_HEIGHT, CONTROL_HEIGHT, Palette};
use super::widgets::{icon_button, text_button, title, window_handle};
use super::{FocusFilter, OpenFiles, TITLE, TogglePause, ToggleSidePanel};

/// For the buttons that macOS draws into the transparent title bar.
const WINDOW_BUTTONS_WIDTH: Pixels = px(76.0);
const SEARCH_WIDTH: Pixels = px(280.0);
const NARROW_SEARCH_WIDTH: Pixels = px(160.0);
const MENU_WIDTH: Pixels = px(280.0);

impl MainView {
    pub fn render_toolbar(
        &self,
        width: WindowWidth,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let has_window_buttons = cfg!(target_os = "macos") && !window.is_fullscreen();
        let has_sources = !self.state.names.is_empty();
        let bar = div()
            .flex_none()
            .h(BAR_HEIGHT)
            .pl(if has_window_buttons { WINDOW_BUTTONS_WIDTH } else { px(8.0) })
            .pr(px(8.0))
            .flex()
            .items_center()
            .gap(px(4.0))
            .bg(palette.window)
            .border_b_1()
            .border_color(palette.border)
            .when(has_sources, |bar| bar.child(self.render_panel_button(cx)))
            .child(title(self.describe_sources()).min_w_0().px(px(4.0)))
            .when(has_sources && width == WindowWidth::Wide, |bar| {
                bar.child(div().flex_none().text_color(palette.muted).child(self.describe_activity()))
            })
            .child(window_handle());
        let bar = if has_sources {
            bar.child(self.render_search(width, window, cx))
                .child(self.render_pause_button(width, cx))
                .child(self.render_open_button(width, cx))
        } else {
            bar
        };
        bar.child(self.render_menu_button())
    }

    fn describe_sources(&self) -> String {
        match self.state.names.as_slice() {
            [] => TITLE.into(),
            [only] => only.clone(),
            several => format!("{} sources", several.len()),
        }
    }

    fn describe_activity(&self) -> String {
        match (self.state.is_paused(), self.state.store.new_lines()) {
            (false, _) => "Live".into(),
            (true, 0) => "Paused".into(),
            (true, new_lines) => format!("Paused, {} new", text::count(new_lines)),
        }
    }

    fn render_panel_button(&self, cx: &mut Context<Self>) -> Button {
        icon_button("side-panel", IconName::PanelLeft, "Show or hide the side panel")
            .tooltip_with_action("Show or hide the side panel", &ToggleSidePanel, Some(KEY_CONTEXT))
            .on_click(cx.listener(|this, _, window, cx| this.toggle_side_panel(window, cx)))
    }

    fn render_search(
        &self,
        width: WindowWidth,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let shortcut = Kbd::binding_for_action(&FocusFilter, Some(KEY_CONTEXT), window)
            .filter(|_| width == WindowWidth::Wide && self.state.wanted_filter.include.is_empty());
        let search = Input::new(&self.include_input)
            .h(CONTROL_HEIGHT)
            .prefix(Icon::new(IconName::Search).small().text_color(palette.muted))
            .when_some(shortcut, |input, shortcut| input.suffix(shortcut.appearance(false)))
            .cleanable(true);
        let search_width = if width == WindowWidth::Wide { SEARCH_WIDTH } else { NARROW_SEARCH_WIDTH };
        div().flex_none().w(search_width).child(search)
    }

    /// Going back to the end is the main action while paused, pausing is not while live.
    fn render_pause_button(&self, width: WindowWidth, cx: &mut Context<Self>) -> Button {
        let (icon, label, hint) = if self.state.is_paused() {
            (IconName::Play, "Go live", "Follow the newest lines again")
        } else {
            (IconName::Pause, "Pause", "Stop scrolling, new lines are still collected")
        };
        labeled("pause", icon, label, width)
            .when(self.state.is_paused(), ButtonVariants::primary)
            .tooltip_with_action(hint, &TogglePause, Some(KEY_CONTEXT))
            .on_click(cx.listener(|this, _, _, cx| this.toggle_pause(cx)))
    }

    fn render_open_button(&self, width: WindowWidth, cx: &mut Context<Self>) -> Button {
        labeled("open-files", IconName::FolderOpen, "Open files", width)
            .tooltip_with_action("Follow more log files", &OpenFiles, Some(KEY_CONTEXT))
            .on_click(cx.listener(|this, _, window, cx| this.choose_files(window, cx)))
    }

    /// Everything that is not needed often.
    fn render_menu_button(&self) -> impl IntoElement + use<> {
        let focus = self.list_focus.clone();
        icon_button("menu", IconName::Ellipsis, "More actions")
            .tooltip("More actions")
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                let menu = menu.min_w(MENU_WIDTH).action_context(focus.clone());
                let menu = keys::file_menu().into_iter().fold(menu, add_entry).separator();
                let menu = keys::view_menu().into_iter().fold(menu, add_entry).separator();
                keys::update_menu().into_iter().fold(menu, add_entry)
            })
    }
}

fn add_entry(menu: PopupMenu, MenuEntry { label, action }: MenuEntry) -> PopupMenu {
    menu.menu(label, action)
}

/// Narrow windows have room for the icon only.
fn labeled(id: &'static str, icon: IconName, label: &'static str, width: WindowWidth) -> Button {
    match width {
        WindowWidth::Wide => text_button(id, label).icon(icon),
        WindowWidth::Narrow => icon_button(id, icon, label),
    }
}
