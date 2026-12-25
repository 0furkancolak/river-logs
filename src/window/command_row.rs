//! The search, the exclusion and the ways to look at the log.

use gpui::prelude::*;
use gpui::{Context, Window, div, px};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::Input;
use gpui_component::kbd::Kbd;
use gpui_component::{Icon, IconName, IconNamed, Selectable, Sizable};
use gpui_kit_assets::IconName as ExtraIcon;

use super::main_view::{KEY_CONTEXT, ListLayout, MainView, WindowWidth};
use super::theme::{Palette, tint};
use super::{Export, FocusFilter, ToggleGroups, ToggleLanes, ToggleSaved};
use crate::filter::{Others, Scope, Syntax};
use crate::store::Order;

const SEARCH_MIN_WIDTH: f32 = 240.0;
const EXCLUSION_WIDTH: f32 = 180.0;

impl MainView {
    pub fn render_command_row(
        &self,
        width: WindowWidth,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let shortcut = Kbd::binding_for_action(&FocusFilter, Some(KEY_CONTEXT), window);
        let search = Input::new(&self.include_input)
            .small()
            .prefix(Icon::new(IconName::Search).small().text_color(palette.muted))
            .when_some(shortcut.filter(|_| width == WindowWidth::Wide), Input::suffix)
            .cleanable(true);
        let exclusion = Input::new(&self.exclude_input)
            .small()
            .prefix(Icon::new(IconName::EyeOff).xsmall().text_color(palette.muted))
            .cleanable(true);
        div()
            .flex_none()
            .px_3()
            .pb_2()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .bg(palette.surface)
            .border_b_1()
            .border_color(palette.border)
            .child(div().flex_1().min_w(px(SEARCH_MIN_WIDTH)).child(search))
            .child(self.render_pattern_switches(cx))
            .child(div().flex_none().w(px(EXCLUSION_WIDTH)).child(exclusion))
            .child(self.render_view_switches(cx))
    }

    fn render_pattern_switches(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let spec = &self.state.wanted_filter;
        let regex = switch("regex", ExtraIcon::Regex, spec.syntax == Syntax::Regex, cx)
            .tooltip("Read both patterns as regular expressions")
            .on_click(cx.listener(|this, _, _, cx| {
                this.change_filter(
                    |state| state.wanted_filter.syntax = state.wanted_filter.syntax.toggled(),
                    cx,
                );
            }));
        let fields = switch("fields", ExtraIcon::Braces, spec.scope == Scope::AllFields, cx)
            .tooltip("Search every field too, as in status=500")
            .on_click(cx.listener(|this, _, _, cx| {
                this.change_filter(
                    |state| state.wanted_filter.scope = state.wanted_filter.scope.toggled(),
                    cx,
                );
            }));
        let mark_only = switch("mark-only", ExtraIcon::Highlighter, spec.others == Others::Keep, cx)
            .tooltip("Keep the other lines and only mark matches (n: next, Shift-N: previous)")
            .on_click(cx.listener(|this, _, _, cx| {
                this.change_filter(
                    |state| state.wanted_filter.others = state.wanted_filter.others.toggled(),
                    cx,
                );
            }));
        div().flex_none().flex().gap_1().children([regex, fields, mark_only])
    }

    fn render_view_switches(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let is_by_time = self.state.store.order() == Order::Time;
        let is_in_lanes = self.layout == ListLayout::Lanes;
        div()
            .flex_none()
            .flex()
            .gap_1()
            .child(
                switch("groups", ExtraIcon::Layers, self.groups.is_some(), cx)
                    .tooltip_with_action("Group similar lines", &ToggleGroups, Some(KEY_CONTEXT))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_groups(cx))),
            )
            .child(
                switch("lanes", ExtraIcon::Columns3, is_in_lanes, cx)
                    .tooltip_with_action("One lane for each source", &ToggleLanes, Some(KEY_CONTEXT))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_layout(cx))),
            )
            .child(
                switch("by-time", ExtraIcon::Clock, is_by_time, cx)
                    .tooltip("Sort by time stamp instead of arrival")
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_order(cx))),
            )
            .child(
                switch("saved", IconName::Star, self.shelf.is_some(), cx)
                    .tooltip_with_action("Saved filters", &ToggleSaved, Some(KEY_CONTEXT))
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_shelf(window, cx))),
            )
            .child(
                switch("export", ExtraIcon::Download, false, cx)
                    .tooltip_with_action("Write the shown lines to a file", &Export, Some(KEY_CONTEXT))
                    .on_click(cx.listener(|this, _, _, cx| this.export(cx))),
            )
    }
}

/// An icon button that stays marked while its setting is on.
fn switch(id: &'static str, icon: impl IconNamed, is_on: bool, cx: &Context<MainView>) -> Button {
    let accent = Palette::of(cx).accent;
    let icon = Icon::new(icon);
    Button::new(id)
        .icon(if is_on { icon.text_color(accent) } else { icon })
        .small()
        .ghost()
        .accessibility_label(id.replace('-', " "))
        .selected(is_on)
        .toggled(is_on)
        .when(is_on, |button| button.bg(tint(accent)).border_1().border_color(accent.opacity(0.6)))
}
