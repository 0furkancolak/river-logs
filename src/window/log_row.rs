//! One record of the log in one row, and the heading above the rows.

use gpui::prelude::*;
use gpui::{Context, FontStyle, FontWeight, HighlightStyle, Hsla, Pixels, StyledText, Window, div, px};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::{Icon, IconName, Sizable};
use gpui_kit_assets::IconName as ExtraIcon;

use super::main_view::{ListLayout, MainView, WindowWidth};
use super::text::{clock, clock_of, shorten, skip_chars};
use super::theme::{Palette, SMALL_SIZE, tint};
use crate::entry::timestamp;
use crate::entry::{Body, Level, LogEntry, SourceId};
use crate::filter::Scope;
use crate::rules::Mark;
use crate::store::Position;

pub const ROW_HEIGHT: Pixels = px(24.0);
/// More does not fit on a screen. The details show the whole line.
const MAX_ROW_CHARS: usize = 600;
const LEVEL_BAR_WIDTH: f32 = 3.0;
const BOOKMARK_WIDTH: f32 = 14.0;
const TIME_WIDTH: f32 = 90.0;
const LEVEL_WIDTH: f32 = 40.0;
const SOURCE_WIDTH: f32 = 96.0;
const NARROW_SOURCE_WIDTH: f32 = 64.0;
const COLUMN_WIDTH: f32 = 112.0;
const MIN_LANE_WIDTH: f32 = 180.0;

impl MainView {
    /// The sources with a lane of their own. Those that do not fit share the last one.
    pub fn lanes(&self, window: &Window) -> Vec<SourceId> {
        if self.layout == ListLayout::Merged {
            return Vec::new();
        }
        let taken = LEVEL_BAR_WIDTH + BOOKMARK_WIDTH + TIME_WIDTH + LEVEL_WIDTH;
        let room = (f32::from(window.viewport_size().width) - taken) / MIN_LANE_WIDTH;
        let mut lanes = self.state.visible_sources();
        lanes.truncate((room as usize).max(1));
        lanes
    }

    /// The look of a row. The list adds what happens on a click.
    pub fn render_row(
        &self,
        number: usize,
        position: Position,
        entry: &LogEntry,
        width: WindowWidth,
        lanes: &[SourceId],
        cx: &Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let palette = Palette::of(cx);
        let is_selected = self.state.is_selected(position);
        let is_bookmarked = self.state.store.is_bookmarked(position.sequence);
        let level_color = entry.level.map_or(gpui::transparent_black(), |level| palette.level(level));
        let is_error = entry.level.is_some_and(|level| level >= Level::Error);
        let bookmark = is_bookmarked.then(|| Icon::new(ExtraIcon::Bookmark).xsmall().text_color(palette.own));
        let row = div()
            .id(number)
            .h(ROW_HEIGHT)
            .w_full()
            .pr_3()
            .flex()
            .items_center()
            .gap_2()
            .whitespace_nowrap()
            .when(is_error, |row| row.bg(palette.error.opacity(0.07)))
            .when(is_selected, |row| row.bg(palette.accent.opacity(0.16)))
            .when(!is_selected, |row| row.hover(|row| row.bg(palette.muted.opacity(0.10))))
            .child(div().flex_none().w(px(LEVEL_BAR_WIDTH)).h_full().bg(level_color))
            .child(div().flex_none().w(px(BOOKMARK_WIDTH)).children(bookmark))
            .child(div().flex_none().w(px(TIME_WIDTH)).text_color(palette.muted).children(time_text(entry)))
            .child(render_level(entry, &palette));
        if lanes.is_empty() {
            return row
                .child(self.render_source(entry, width, &palette))
                .children(self.state.columns.iter().map(|name| render_column(entry, name, &palette)))
                .child(self.render_message(entry, &palette));
        }
        let own_lane = lanes.iter().position(|source| *source == entry.source).unwrap_or(lanes.len() - 1);
        row.children((0..lanes.len()).map(|lane| {
            let color = palette.source(entry.source);
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .pl_2()
                .flex()
                .items_center()
                .border_l_1()
                .border_color(palette.border)
                .when(lane == own_lane, |cell| {
                    cell.bg(color.opacity(0.08))
                        .border_color(color)
                        .child(self.render_message(entry, &palette))
                })
        }))
    }

    fn render_source(
        &self,
        entry: &LogEntry,
        width: WindowWidth,
        palette: &Palette,
    ) -> impl IntoElement + use<> {
        let width = if width == WindowWidth::Wide { SOURCE_WIDTH } else { NARROW_SOURCE_WIDTH };
        div()
            .flex_none()
            .w(px(width))
            .truncate()
            .text_color(palette.source(entry.source))
            .child(self.state.names[entry.source].clone())
    }

    /// The message, how many lines follow it, and the other fields of a JSON line.
    fn render_message(&self, entry: &LogEntry, palette: &Palette) -> impl IntoElement + use<> {
        let message = match &entry.body {
            Body::Text(text) if entry.stamp.is_some() => timestamp::without_stamp(text),
            _ => entry.message(),
        };
        let fields = self.summarize_fields(entry);
        let skipped_fields = self.sideways.saturating_sub(message.chars().count());
        let is_notice = entry.is_notice();
        let search = self.state.store.filter();
        let searches_fields = search.spec().scope == Scope::AllFields;
        let message = self.render_marked(skip_chars(message, self.sideways), !is_notice, palette);
        let fields = self.render_marked(skip_chars(&fields, skipped_fields), searches_fields, palette);
        let further = (!entry.more.is_empty()).then(|| {
            div()
                .flex_none()
                .px(px(6.0))
                .rounded_full()
                .bg(tint(palette.own))
                .text_color(palette.own)
                .text_size(px(11.0))
                .child(format!("+{} lines", entry.more.len()))
        });
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap_3()
            .child(
                message
                    .flex_none()
                    .max_w_full()
                    .when(is_notice, |line| line.italic().text_color(palette.muted)),
            )
            .children(further)
            .child(fields.flex_1().min_w_0().text_color(palette.muted))
    }

    fn render_marked(&self, text: &str, has_marks: bool, palette: &Palette) -> gpui::Div {
        let text = shorten(text, MAX_ROW_CHARS).to_string();
        let mut marks = Vec::new();
        if has_marks {
            marks = self.state.highlighter.marks_in(self.state.store.filter(), &text);
        }
        let marks: Vec<_> =
            marks.into_iter().map(|(range, mark)| (range, mark_style(mark, palette))).collect();
        div().overflow_hidden().text_ellipsis().child(StyledText::new(text).with_highlights(marks))
    }

    /// `status=502 duration_ms=940`, without the fields that have a column.
    fn summarize_fields(&self, entry: &LogEntry) -> String {
        let fields = entry.further_fields().filter(|field| !self.state.columns.contains(&field.name));
        let mut summary = String::new();
        for field in fields {
            if summary.len() > MAX_ROW_CHARS {
                break;
            }
            let value = shorten(&field.value, MAX_ROW_CHARS).replace('\n', " ");
            summary.push_str(&format!("{}={value}  ", field.name));
        }
        summary
    }

    /// Names the lanes and the columns, when there are any.
    pub fn render_heading(
        &self,
        width: WindowWidth,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let lanes = self.lanes(window);
        let palette = Palette::of(cx);
        let mut cells = Vec::new();
        let shared = self.state.visible_sources().len() - lanes.len().min(self.state.visible_sources().len());
        for (lane, source) in lanes.iter().enumerate() {
            let is_shared = lane + 1 == lanes.len() && shared > 0;
            let name = self.state.names[*source].clone();
            let name = if is_shared { format!("{name} and {shared} more") } else { name };
            let cell =
                div().flex_1().min_w_0().pl_2().truncate().text_color(palette.source(*source)).child(name);
            cells.push(cell.into_any_element());
        }
        if lanes.is_empty() {
            let source_width = if width == WindowWidth::Wide { SOURCE_WIDTH } else { NARROW_SOURCE_WIDTH };
            for (index, name) in self.state.columns.iter().enumerate() {
                cells.push(render_column_title(index, name.clone(), cx).into_any_element());
            }
            if !cells.is_empty() {
                cells.insert(0, div().flex_none().w(px(source_width)).into_any_element());
                cells.push(div().flex_1().child("message").into_any_element());
            }
        }
        (!cells.is_empty()).then(|| {
            // The same widths and gaps as in the rows keep the titles above their columns.
            let left = [LEVEL_BAR_WIDTH, BOOKMARK_WIDTH, TIME_WIDTH, LEVEL_WIDTH];
            let left = left.map(|width| div().flex_none().w(px(width)));
            div()
                .flex_none()
                .h(px(28.0))
                .pr_3()
                // The map is next to the rows, but not next to the heading.
                .mr(px(super::map::WIDTH))
                .flex()
                .items_center()
                .gap_2()
                .border_b_1()
                .border_color(palette.border)
                .text_size(SMALL_SIZE)
                .text_color(palette.muted)
                .children(left)
                .children(cells)
        })
    }
}

fn render_column_title(index: usize, name: String, cx: &mut Context<MainView>) -> impl IntoElement + use<> {
    let removed = name.clone();
    div()
        .flex_none()
        .w(px(COLUMN_WIDTH))
        .flex()
        .items_center()
        .child(div().min_w_0().truncate().child(name))
        .child(
            Button::new(("remove-column", index))
                .icon(IconName::Close)
                .xsmall()
                .ghost()
                .accessibility_label("Remove this column")
                .tooltip("Remove this column")
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.state.toggle_column(&removed);
                    cx.notify();
                })),
        )
}

fn render_column(entry: &LogEntry, name: &str, palette: &Palette) -> impl IntoElement + use<> {
    let value = entry.field(name).unwrap_or_default();
    let is_number = value.parse::<f64>().is_ok();
    div()
        .flex_none()
        .w(px(COLUMN_WIDTH))
        .truncate()
        .when(is_number, |cell| cell.text_right().pr_4())
        .text_color(palette.text)
        .child(shorten(&value, MAX_ROW_CHARS).replace('\n', " "))
}

fn mark_style(mark: Mark, palette: &Palette) -> HighlightStyle {
    match mark {
        Mark::Search => HighlightStyle {
            background_color: Some(palette.warning.opacity(0.32)),
            font_weight: Some(FontWeight::BOLD),
            ..HighlightStyle::default()
        },
        Mark::Rule(color) => HighlightStyle {
            color: Some(palette.mark(color)),
            background_color: Some(tint(palette.mark(color))),
            font_style: Some(FontStyle::Normal),
            ..HighlightStyle::default()
        },
    }
}

/// The time in UTC, or as it was written when it could not be read.
fn time_text(entry: &LogEntry) -> Option<String> {
    match (&entry.body, entry.stamp) {
        (_, Some(stamp)) => Some(clock_of(stamp)),
        (Body::Json { time, .. }, None) => time.as_deref().map(|time| clock(time).to_string()),
        (Body::Text(_) | Body::Notice(_), None) => None,
    }
}

/// The level in a fixed column. River-logs marks its own messages there.
fn render_level(entry: &LogEntry, palette: &Palette) -> impl IntoElement + use<> {
    let unknown_level = match &entry.body {
        Body::Json { unknown_level, .. } => unknown_level.as_deref(),
        Body::Text(_) | Body::Notice(_) => None,
    };
    let (label, color): (Option<&str>, Hsla) = match entry.level {
        Some(level) => (Some(level.label()), palette.level(level)),
        None if entry.is_notice() => (Some("NOTE"), palette.own),
        None => (unknown_level, palette.muted),
    };
    let is_strong = entry.level.is_some_and(|level| level >= Level::Warn);
    div()
        .flex_none()
        .w(px(LEVEL_WIDTH))
        .overflow_hidden()
        .text_size(px(11.0))
        .text_color(color)
        .when(is_strong, |label| label.font_weight(FontWeight::BOLD))
        .children(label.map(ToString::to_string))
}
