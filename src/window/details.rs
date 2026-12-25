//! The rows that open below a record: actions, the whole text, and every field.

use gpui::prelude::*;
use gpui::{AnyElement, Context, Pixels, SharedString, div, px};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::{Icon, IconName, IconNamed, Sizable};
use gpui_kit_assets::IconName as ExtraIcon;

use super::detail_lines::DetailLine;
use super::log_list;
use super::log_row::ROW_HEIGHT;
use super::main_view::MainView;
use super::theme::Palette;
use crate::entry::{Field, LogEntry, timestamp};
use crate::filter::{Comparison, FieldRule};
use crate::similar;

/// Room at the left and right of the details.
pub const INDENT: Pixels = px(64.0);
const LEFT: f32 = 25.0;
const NAME_WIDTH: f32 = 140.0;

impl MainView {
    pub fn render_detail(&self, row: usize, line: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        let entry = self.state.detailed_entry()?.clone();
        let palette = Palette::of(cx);
        let content = match self.state.detail_line(line)? {
            DetailLine::Actions => self.render_actions(&entry, cx).into_any_element(),
            DetailLine::Text(text) => div().whitespace_nowrap().child(text.clone()).into_any_element(),
            DetailLine::Field { number, text, is_first } => {
                let field = entry.fields().get(*number)?.clone();
                let name = is_first.then_some(field);
                self.render_field(*number, name, text.clone(), cx).into_any_element()
            }
        };
        let detail =
            div().id(("detail", row)).h(ROW_HEIGHT).w_full().pl(px(LEFT)).pr_3().bg(palette.surface).child(
                div()
                    .size_full()
                    .pl_3()
                    .flex()
                    .items_center()
                    .overflow_hidden()
                    .border_l_2()
                    .border_color(palette.accent)
                    .child(content),
            );
        Some(detail.into_any_element())
    }

    fn render_actions(&self, entry: &LogEntry, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let template = similar::template_of(entry.message());
        let origin = if entry.stamp.is_some() { "" } else { " (estimated)" };
        let button = |id: &'static str, icon: Icon, label: &'static str| {
            Button::new(id).icon(icon).label(label).xsmall().ghost()
        };
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                button("copy-record", Icon::new(IconName::Copy), "Copy")
                    .tooltip_with_action(
                        "Copy the selected records",
                        &log_list::Copy,
                        Some(log_list::KEY_CONTEXT),
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.copy_selection(cx))),
            )
            .child(
                button("bookmark", Icon::new(ExtraIcon::Bookmark), "Bookmark")
                    .tooltip_with_action(
                        "Set or remove a bookmark",
                        &log_list::ToggleBookmark,
                        Some(log_list::KEY_CONTEXT),
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_bookmark(cx))),
            )
            .when(!entry.is_notice(), |actions| {
                actions.child(
                    button("similar", Icon::new(ExtraIcon::Layers), "Similar lines")
                        .tooltip("Show only lines that differ in their numbers")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let template = Some(template.clone());
                            this.change_filter(|state| state.wanted_filter.template = template, cx);
                        })),
                )
            })
            .child(
                div()
                    .text_color(palette.muted)
                    .child(format!("{}{origin}", timestamp::format_millis(entry.moment))),
            )
    }

    /// One row of a field. The first one has the name and the actions.
    fn render_field(
        &self,
        number: usize,
        field: Option<Field>,
        text: String,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let group = SharedString::from(format!("field-{number}"));
        let name = field.as_ref().map(|field| field.name.clone());
        let actions = field.map(|field| {
            div()
                .flex_none()
                .flex()
                .invisible()
                .group_hover(group.clone(), |actions| actions.visible())
                .child(rule_button(number, &field, Comparison::Equal, cx))
                .child(rule_button(number, &field, Comparison::NotEqual, cx))
                .child(self.column_button(number, &field, cx))
                .child(copy_button(number, field, cx))
        });
        div()
            .group(group)
            .w_full()
            .flex()
            .items_center()
            .gap_2()
            .whitespace_nowrap()
            .child(div().flex_none().w(px(NAME_WIDTH)).truncate().text_color(palette.accent).children(name))
            .child(div().min_w_0().overflow_hidden().child(text))
            .children(actions)
    }

    fn column_button(&self, number: usize, field: &Field, cx: &mut Context<Self>) -> Button {
        let is_column = self.state.columns.contains(&field.name);
        let hint = if is_column { "Remove the column" } else { "Show this field as a column" };
        let name = field.name.clone();
        field_button(("column", number), ExtraIcon::Columns3, hint).on_click(cx.listener(
            move |this, _, _, cx| {
                this.state.toggle_column(&name);
                cx.notify();
            },
        ))
    }
}

fn field_button(id: (&'static str, usize), icon: impl IconNamed, hint: &'static str) -> Button {
    Button::new(id).icon(Icon::new(icon)).xsmall().ghost().accessibility_label(hint).tooltip(hint)
}

fn rule_button(number: usize, field: &Field, comparison: Comparison, cx: &mut Context<MainView>) -> Button {
    let button = match comparison {
        Comparison::Equal => field_button(("equal", number), ExtraIcon::Equal, "Show only this value"),
        Comparison::NotEqual => field_button(("not-equal", number), ExtraIcon::EqualNot, "Hide this value"),
    };
    let rule = FieldRule { name: field.name.clone(), comparison, value: field.value.clone() };
    button.on_click(cx.listener(move |this, _, _, cx| {
        this.change_filter(|state| state.wanted_filter.toggle_field(rule.clone()), cx);
    }))
}

fn copy_button(number: usize, field: Field, cx: &mut Context<MainView>) -> Button {
    field_button(("copy-field", number), IconName::Copy, "Copy the value").on_click(cx.listener(
        move |this, _, _, cx| {
            this.copy(field.value.clone(), format!("Copied the value of {}", field.name), cx);
        },
    ))
}
