//! Paints the view: log lines and one status row.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::pages;
use super::view::{Row, View};
use crate::entry::{Body, Level, LogEntry, SourceId};
use crate::filter::{Others, Scope, Syntax};
use crate::rules::{Mark, MarkColor};
use crate::similar;
use crate::store::Order;

#[cfg(test)]
mod tests;
mod timeline;

const SOURCE_COLORS: [Color; 6] =
    [Color::Cyan, Color::Green, Color::Magenta, Color::Blue, Color::Yellow, Color::LightCyan];
const DROPPED_LINES_HINT: [&str; 2] =
    ["Older lines were dropped from memory.", "Home: oldest kept lines  End: newest lines"];
const KEY_HINTS: &str =
    "q quit  ? all keys  space pause  / filter  x exclude  l level  e next error  enter details";
const COLUMN_WIDTH: usize = 18;

pub fn draw(frame: &mut Frame, view: &mut View) {
    let timeline_height = u16::from(view.shows_timeline);
    let rows = [Constraint::Length(timeline_height), Constraint::Fill(1), Constraint::Length(1)];
    let [timeline_area, log_area, status_area] = Layout::vertical(rows).areas(frame.area());
    if view.shows_timeline {
        timeline::draw(frame, timeline_area, view.store());
    }
    view.page_height = log_area.height.into();
    if !pages::draw(frame, log_area, view) {
        let max_column = draw_log(frame, log_area, view);
        view.max_column = max_column;
    }
    draw_status(frame, status_area, view);
}

/// Returns how many columns of the widest line do not fit.
fn draw_log(frame: &mut Frame, area: Rect, view: &View) -> u16 {
    let page: Vec<Row> = view.page().collect();
    if page.is_empty() && view.is_paused() && view.has_dropped_lines() {
        frame.render_widget(Paragraph::new(DROPPED_LINES_HINT.map(Line::from).to_vec()).yellow(), area);
        return 0;
    }
    let lines: Vec<Line> = page.into_iter().map(|row| log_line(view, &row)).collect();
    let widest = lines.iter().map(Line::width).max().unwrap_or(0);
    let max_column = u16::try_from(widest).unwrap_or(u16::MAX).saturating_sub(area.width);
    let column = view.column().min(max_column);
    frame.render_widget(Paragraph::new(lines).scroll((0, column)), area);
    max_column
}

fn log_line<'a>(view: &'a View, row: &Row<'a>) -> Line<'a> {
    let entry = row.entry;
    let bookmark = if row.is_bookmarked { "*".yellow().bold() } else { " ".into() };
    let separator = if row.is_current { "▶ ".cyan().bold() } else { "│ ".dark_gray() };
    let mut spans = vec![view.label(entry.source).fg(source_color(entry.source)), bookmark, separator];
    spans.extend(view.columns.iter().map(|column| column_span(entry, column)));
    match &entry.body {
        Body::Json { time, unknown_level, message } => {
            spans.extend(time.as_ref().map(|time| format!("{time} ").dark_gray()));
            spans.extend(entry.level.map(level_span));
            spans.extend(unknown_level.as_ref().map(|name| format!("{name:<5} ").into()));
            spans.extend(marked(view, message));
        }
        Body::Text(text) => spans.extend(marked(view, text)),
        Body::Notice(_) => spans.push(entry.to_string().yellow().italic()),
    }
    if !entry.more.is_empty() {
        spans.push(format!(" (+{} lines)", entry.more.len()).cyan());
    }
    let line = Line::from(spans);
    if row.is_current { line.bold() } else { line }
}

/// A field with a fixed width, so that equal fields are below each other.
fn column_span(entry: &LogEntry, name: &str) -> Span<'static> {
    let cell =
        entry.field(name).map(|value| format!("{name}={value}").replace('\n', " ")).unwrap_or_default();
    let cut: String = cell.chars().take(COLUMN_WIDTH).collect();
    format!("{cut:<COLUMN_WIDTH$} ").blue()
}

/// The text with the matches of the search and of the highlight rules.
fn marked<'a>(view: &View, text: &'a str) -> Vec<Span<'a>> {
    let mut spans = Vec::new();
    let mut end = 0;
    for (range, mark) in view.highlighter.marks_in(view.store().filter(), text) {
        spans.push(Span::raw(&text[end..range.start]));
        end = range.end;
        let style = match mark {
            Mark::Search => Style::new().black().on_yellow(),
            Mark::Rule(color) => Style::new().fg(mark_color(color)).bold().underlined(),
        };
        spans.push(Span::styled(&text[range], style));
    }
    spans.push(Span::raw(&text[end..]));
    spans
}

fn mark_color(color: MarkColor) -> Color {
    match color {
        MarkColor::Magenta => Color::Magenta,
        MarkColor::Cyan => Color::Cyan,
        MarkColor::Green => Color::Green,
        MarkColor::Yellow => Color::Yellow,
        MarkColor::Blue => Color::Blue,
        MarkColor::Red => Color::Red,
    }
}

fn source_color(source: SourceId) -> Color {
    SOURCE_COLORS[source % SOURCE_COLORS.len()]
}

pub fn level_color(level: Level) -> Color {
    match level {
        Level::Trace | Level::Debug => Color::DarkGray,
        Level::Info => Color::Green,
        Level::Warn => Color::Yellow,
        Level::Error | Level::Fatal => Color::Red,
    }
}

fn level_span(level: Level) -> Span<'static> {
    format!("{:<5} ", level.label()).fg(level_color(level))
}

fn draw_status(frame: &mut Frame, area: Rect, view: &View) {
    let paragraph = match (view.error(), view.draft(), view.message()) {
        (Some(reason), ..) => Paragraph::new(reason).red(),
        (None, Some(draft), _) => {
            let name = draft.prompt.label();
            Paragraph::new(format!("{name}: {}▏  (Enter apply, Esc cancel)", draft.text))
        }
        (None, None, Some(message)) => Paragraph::new(message),
        (None, None, None) => Paragraph::new(status_text(view)),
    };
    frame.render_widget(paragraph.reversed(), area);
}

fn status_text(view: &View) -> String {
    let spec = view.spec();
    let state = if view.is_paused() { format!("PAUSED +{} new", view.new_lines()) } else { "LIVE".into() };
    let mut parts = Vec::new();
    parts.extend((view.alert_count > 0).then(|| format!("ALERTS {}", view.alert_count)));
    parts.extend([state, format!("level: {}", spec.min_level.map_or("all", Level::label))]);
    let patterns = [("filter", &spec.include), ("exclude", &spec.exclude)];
    let used_patterns = patterns.iter().filter(|(_, text)| !text.is_empty());
    parts.extend(used_patterns.map(|(name, text)| format!("{name}: {text}")));
    parts.extend((spec.syntax == Syntax::Regex).then(|| "regex".into()));
    parts.extend((spec.scope == Scope::AllFields).then(|| "all fields".into()));
    parts.extend((spec.others == Others::Keep).then(|| "mark only".into()));
    parts.extend(spec.fields.iter().map(ToString::to_string));
    parts.extend(
        spec.template.as_ref().map(|template| format!("similar to: {}", similar::title_of(template))),
    );
    let bookmarks = view.store().bookmark_count();
    parts.extend((bookmarks > 0).then(|| format!("bookmarks: {bookmarks}")));
    parts.extend((view.order() == Order::Time).then(|| "by time".into()));
    parts.push(KEY_HINTS.into());
    parts.join(" │ ")
}
