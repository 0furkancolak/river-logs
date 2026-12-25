//! Similar lines as one row each, with the number of lines and when the last one came.

use gpui::prelude::*;
use gpui::{AnyElement, Context, Task, Window, div, px, relative, uniform_list};
use gpui_component::ActiveTheme;

use super::log_row::ROW_HEIGHT;
use super::main_view::MainView;
use super::text;
use super::theme::{Palette, SMALL_SIZE};
use crate::similar::{self, Group};
use crate::timeline::Severity;

const COUNT_WIDTH: f32 = 160.0;
const LEVEL_WIDTH: f32 = 48.0;
const TIME_WIDTH: f32 = 96.0;

pub struct GroupsPanel {
    groups: Vec<Group>,
    /// The groups are counted in the background, one round after the other.
    counting: Option<Task<()>>,
}

impl MainView {
    pub fn toggle_groups(&mut self, cx: &mut Context<Self>) {
        self.groups = match self.groups {
            Some(_) => None,
            None => Some(GroupsPanel { groups: Vec::new(), counting: None }),
        };
        self.outdate_overview(cx);
    }

    /// Counts again, unless the last round is still running.
    pub fn refresh_groups(&mut self, cx: &mut Context<Self>) {
        let Some(panel) = self.groups.as_mut().filter(|panel| panel.counting.is_none()) else {
            return;
        };
        let entries: Vec<_> = self.state.store.shown_entries().cloned().collect();
        let work = cx.background_spawn(async move { similar::group(entries.iter().map(AsRef::as_ref)) });
        panel.counting = Some(cx.spawn(async move |this, cx| {
            let groups = work.await;
            // The window can be closed by now, then there is nothing left to update.
            let _ = this.update(cx, |this, cx| {
                if let Some(panel) = &mut this.groups {
                    *panel = GroupsPanel { groups, counting: None };
                    cx.notify();
                }
            });
        }));
    }

    pub fn render_groups(&self, panel: &GroupsPanel, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let total: usize = panel.groups.iter().map(|group| group.count).sum();
        let title = match panel.groups.len() {
            0 => "Grouping the shown lines...".into(),
            1 => format!("One kind of line in {} lines", text::count(total)),
            kinds => format!("{} kinds of lines in {} lines", text::count(kinds), text::count(total)),
        };
        let rows = uniform_list("groups", panel.groups.len(), cx.processor(Self::render_group_rows));
        div()
            .id("groups-area")
            // The shortcuts work only while something in the window has the focus.
            .track_focus(&self.list_focus)
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .px_3()
                    .py_2()
                    .flex()
                    .gap_4()
                    .text_size(SMALL_SIZE)
                    .child(title)
                    .child(div().text_color(palette.muted).child("Click one to see only its lines")),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_size(cx.theme().mono_font_size)
                    .child(rows.size_full()),
            )
    }

    fn render_group_rows(
        &mut self,
        rows: std::ops::Range<usize>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(panel) = &self.groups else {
            return Vec::new();
        };
        let largest = panel.groups.first().map_or(1, |group| group.count);
        let groups = panel.groups.iter().enumerate().skip(rows.start).take(rows.len());
        groups.map(|(index, group)| render_group(index, group, largest, cx).into_any_element()).collect()
    }
}

fn render_group(
    index: usize,
    group: &Group,
    largest: usize,
    cx: &Context<MainView>,
) -> impl IntoElement + use<> {
    let palette = Palette::of(cx);
    let color = palette.severity(Severity::of(group.worst_level));
    let template = group.template.clone();
    let share = group.count as f32 / largest as f32;
    let count = div()
        .flex_none()
        .w(px(COUNT_WIDTH))
        .h(px(16.0))
        .relative()
        .child(
            div().absolute().right_0().h_full().w(relative(share)).rounded(px(3.0)).bg(color.opacity(0.28)),
        )
        .child(div().absolute().right_2().line_height(px(16.0)).child(text::count(group.count)));
    div()
        .id(("group", index))
        .h(ROW_HEIGHT)
        .w_full()
        .px_3()
        .flex()
        .items_center()
        .gap_3()
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(|row| row.bg(palette.muted.opacity(0.10)))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.groups = None;
            this.change_filter(|state| state.wanted_filter.template = Some(template.clone()), cx);
        }))
        .child(count)
        .child(
            div()
                .flex_none()
                .w(px(LEVEL_WIDTH))
                .text_size(px(11.0))
                .text_color(color)
                .children(group.worst_level.map(|level| level.label())),
        )
        .child(div().flex_1().min_w_0().truncate().child(similar::title_of(&group.template).to_string()))
        .child(
            div()
                .flex_none()
                .w(px(TIME_WIDTH))
                .text_right()
                .text_color(palette.muted)
                .child(text::minute_clock(group.latest)),
        )
}
