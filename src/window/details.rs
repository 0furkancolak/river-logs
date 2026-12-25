//! The panel below the log about the line that was chosen last: all of its text and every field.

use gpui::prelude::*;
use gpui::{Context, Div, FontWeight, Pixels, SharedString, Window, div, px};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme, IconName};
use gpui_kit_assets::IconName as ExtraIcon;

use super::log_list;
use super::log_row::level_label;
use super::main_view::{MainView, WindowWidth};
use super::text::shorten;
use super::theme::{BAR_HEIGHT, Palette};
use super::widgets::{icon_button, small_icon_button, swatch, text_button};
use crate::entry::{Field, LogEntry, timestamp};
use crate::filter::{Comparison, FieldRule};
use crate::similar;

#[cfg(test)]
mod tests;

const HEIGHT: Pixels = px(224.0);
/// What the bars, the histogram and the heading take. In low windows the lines and the details share
/// the rest equally.
const HEIGHT_OF_OTHER_PARTS: Pixels = px(240.0);
const NAME_WIDTH: Pixels = px(128.0);
const TEXT_LINE_HEIGHT: Pixels = px(20.0);
/// These bound what is laid out. All of it can still be copied.
const MAX_LINES: usize = 200;
const MAX_CHARS: usize = 8000;
const MAX_FIELDS: usize = 100;
const CUT_MARK: &str = "… (copy to see the rest)";

impl MainView {
    pub fn render_details(
        &self,
        width: WindowWidth,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let entry = self.state.detailed_entry()?.clone();
        let palette = Palette::of(cx);
        let text = std::iter::once(entry.message()).chain(entry.more.iter().map(String::as_str));
        let content = div()
            .id("details-text")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(12.0))
            .py(px(8.0))
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(cx.theme().mono_font_size)
            .line_height(TEXT_LINE_HEIGHT)
            .child(div().w_full().child(bounded(text)))
            .child(self.render_fields(&entry, width, cx));
        let room = window.viewport_size().height - HEIGHT_OF_OTHER_PARTS;
        Some(
            div()
                .id("details")
                .flex_none()
                .h(HEIGHT.min(room / 2.0))
                .flex()
                .flex_col()
                .bg(palette.panel)
                .border_t_1()
                .border_color(palette.border)
                .child(self.render_details_bar(&entry, width, cx))
                .child(content),
        )
    }

    fn render_details_bar(&self, entry: &LogEntry, width: WindowWidth, cx: &mut Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let origin = if entry.stamp.is_some() { "" } else { " (when it arrived)" };
        let time = format!("{}{origin}", timestamp::format_millis(entry.moment));
        let level = level_label(entry).map(|label| {
            let color = entry.level.map_or(palette.muted, |level| palette.level(level));
            div().flex_none().font_weight(FontWeight::SEMIBOLD).text_color(color).child(label)
        });
        div()
            .flex_none()
            .h(BAR_HEIGHT)
            .pl(px(12.0))
            .pr(px(8.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .whitespace_nowrap()
            .bg(palette.window)
            .border_b_1()
            .border_color(palette.border)
            .children(level)
            .child(swatch(palette.source(entry.source)))
            .child(div().min_w_0().truncate().child(self.state.names[entry.source].clone()))
            .child(div().min_w_0().truncate().text_color(palette.muted).child(time))
            .child(div().flex_1())
            .children(self.render_actions(entry, width, cx))
    }

    fn render_actions(&self, entry: &LogEntry, width: WindowWidth, cx: &mut Context<Self>) -> Vec<Button> {
        let list = Some(log_list::KEY_CONTEXT);
        let template = similar::template_of(entry.message());
        let copy = action("copy-record", IconName::Copy, "Copy", width)
            .tooltip_with_action("Copy the selected lines", &log_list::Copy, list)
            .on_click(cx.listener(|this, _, _, cx| this.copy_selection(cx)));
        let bookmark = action("bookmark", ExtraIcon::Bookmark, "Bookmark", width)
            .tooltip_with_action("Set or remove a bookmark", &log_list::ToggleBookmark, list)
            .on_click(cx.listener(|this, _, _, cx| this.toggle_bookmark(cx)));
        let similar = action("similar", IconName::Search, "Similar lines", width)
            .tooltip("Show only lines that differ in their numbers")
            .on_click(cx.listener(move |this, _, _, cx| {
                let template = Some(template.clone());
                this.change_filter(|state| state.wanted_filter.template = template, cx);
            }));
        let close = icon_button("close-details", IconName::Close, "Close the details")
            .tooltip_with_action("Close the details", &log_list::ToggleDetails, list)
            .on_click(cx.listener(|this, _, _, cx| {
                this.state.shows_details = false;
                cx.notify();
            }));
        let mut actions = vec![copy, bookmark];
        // The lines that river-logs writes itself are no part of any log.
        if !entry.is_notice() {
            actions.push(similar);
        }
        actions.push(close);
        actions
    }

    /// The message is shown above the fields already.
    fn render_fields(&self, entry: &LogEntry, width: WindowWidth, cx: &mut Context<Self>) -> Div {
        let fields = entry.fields();
        let shown = fields.iter().filter(|field| field.value != entry.message());
        let mut cells = Vec::new();
        for (number, field) in shown.take(MAX_FIELDS).enumerate() {
            cells.push(self.render_field(number, field, cx));
        }
        let columns = if width == WindowWidth::Wide { 2 } else { 1 };
        div()
            .when(!cells.is_empty(), |grid| grid.pt(px(8.0)))
            .grid()
            .grid_cols(columns)
            .gap_x(px(24.0))
            .children(cells)
    }

    fn render_field(&self, number: usize, field: &Field, cx: &mut Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let group = SharedString::from(format!("field-{number}"));
        let actions = div()
            .absolute()
            .top_0()
            .right_0()
            .flex()
            .bg(palette.panel)
            .invisible()
            .group_hover(group.clone(), |actions| actions.visible())
            .child(rule_button(number, field, Comparison::Equal, cx))
            .child(rule_button(number, field, Comparison::NotEqual, cx))
            .child(self.column_button(number, field, cx))
            .child(copy_button(number, field.clone(), cx));
        div()
            .group(group)
            .relative()
            .min_w_0()
            .py(px(2.0))
            .flex()
            .items_start()
            .gap(px(8.0))
            .child(
                div()
                    .flex_none()
                    .w(NAME_WIDTH)
                    .truncate()
                    .text_color(palette.muted)
                    .child(field.name.clone()),
            )
            .child(div().flex_1().min_w_0().child(bounded(std::iter::once(field.value.as_str()))))
            .child(actions)
    }

    fn column_button(&self, number: usize, field: &Field, cx: &mut Context<Self>) -> Button {
        let is_column = self.state.columns.contains(&field.name);
        let hint = if is_column { "Remove the column" } else { "Show this field as a column" };
        let name = field.name.clone();
        small_icon_button(("column", number), ExtraIcon::Columns3, hint).on_click(cx.listener(
            move |this, _, _, cx| {
                this.state.toggle_column(&name);
                cx.notify();
            },
        ))
    }
}

/// Narrow windows have room for the icon only.
fn action(
    id: &'static str,
    icon: impl gpui_component::IconNamed,
    label: &'static str,
    width: WindowWidth,
) -> Button {
    match width {
        WindowWidth::Wide => text_button(id, label).icon(gpui_component::Icon::new(icon)),
        WindowWidth::Narrow => icon_button(id, icon, label),
    }
}

fn rule_button(number: usize, field: &Field, comparison: Comparison, cx: &mut Context<MainView>) -> Button {
    let button = match comparison {
        Comparison::Equal => small_icon_button(("equal", number), ExtraIcon::Equal, "Show only this value"),
        Comparison::NotEqual => {
            small_icon_button(("not-equal", number), ExtraIcon::EqualNot, "Hide this value")
        }
    };
    let rule = FieldRule { name: field.name.clone(), comparison, value: field.value.clone() };
    button.on_click(cx.listener(move |this, _, _, cx| {
        this.change_filter(|state| state.wanted_filter.toggle_field(rule.clone()), cx);
    }))
}

fn copy_button(number: usize, field: Field, cx: &mut Context<MainView>) -> Button {
    small_icon_button(("copy-field", number), IconName::Copy, "Copy the value").on_click(cx.listener(
        move |this, _, _, cx| {
            this.copy(field.value.clone(), format!("Copied the value of {}", field.name), cx);
        },
    ))
}

/// Joins the texts as lines and cuts what is too much for the panel.
fn bounded<'a>(texts: impl Iterator<Item = &'a str>) -> String {
    let mut lines = texts.flat_map(|text| text.split('\n'));
    let shown: Vec<&str> = lines.by_ref().take(MAX_LINES).collect();
    let shown = shown.join("\n");
    let cut = shorten(&shown, MAX_CHARS);
    if cut.len() == shown.len() && lines.next().is_none() { shown } else { format!("{cut}\n{CUT_MARK}") }
}
