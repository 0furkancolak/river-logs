//! Paints the view: log lines and one status row.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::view::{PatternKind, View};
use crate::entry::{Body, Level, LogEntry, SourceId};
use crate::filter::{Scope, Syntax};

#[cfg(test)]
mod tests;

const SOURCE_COLORS: [Color; 6] =
    [Color::Cyan, Color::Green, Color::Magenta, Color::Blue, Color::Yellow, Color::LightCyan];
const DROPPED_LINES_HINT: [&str; 2] =
    ["Older lines were dropped from memory.", "Home: oldest kept lines  End: newest lines"];
const KEY_HINTS: &str = "q quit  space pause  / filter  x exclude  r regex  f fields  l level  arrows scroll";

pub fn draw(frame: &mut Frame, view: &mut View) {
    let [log_area, status_area] =
        Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(frame.area());
    view.page_height = log_area.height.into();
    let max_column = draw_log(frame, log_area, view);
    view.max_column = max_column;
    draw_status(frame, status_area, view);
}

/// Returns how many columns of the widest line do not fit.
fn draw_log(frame: &mut Frame, area: Rect, view: &View) -> u16 {
    let page: Vec<&LogEntry> = view.page().collect();
    if page.is_empty() && view.is_paused() && view.has_dropped_lines() {
        frame.render_widget(Paragraph::new(DROPPED_LINES_HINT.map(Line::from).to_vec()).yellow(), area);
        return 0;
    }
    let lines: Vec<Line> = page.into_iter().map(|entry| log_line(view, entry)).collect();
    let widest = lines.iter().map(Line::width).max().unwrap_or(0);
    let max_column = u16::try_from(widest).unwrap_or(u16::MAX).saturating_sub(area.width);
    let column = view.column().min(max_column);
    frame.render_widget(Paragraph::new(lines).scroll((0, column)), area);
    max_column
}

fn log_line<'a>(view: &'a View, entry: &'a LogEntry) -> Line<'a> {
    let mut spans = vec![view.label(entry.source).fg(source_color(entry.source)), " │ ".dark_gray()];
    match &entry.body {
        Body::Json { time, unknown_level, message } => {
            spans.extend(time.as_ref().map(|time| format!("{time} ").dark_gray()));
            spans.extend(entry.level.map(level_span));
            spans.extend(unknown_level.as_ref().map(|name| format!("{name:<5} ").into()));
            spans.push(message.as_str().into());
        }
        Body::Text(text) => spans.push(text.as_str().into()),
        Body::Notice(_) => spans.push(entry.to_string().yellow().italic()),
    }
    Line::from(spans)
}

fn source_color(source: SourceId) -> Color {
    SOURCE_COLORS[source % SOURCE_COLORS.len()]
}

fn level_span(level: Level) -> Span<'static> {
    let color = match level {
        Level::Trace | Level::Debug => Color::DarkGray,
        Level::Info => Color::Green,
        Level::Warn => Color::Yellow,
        Level::Error | Level::Fatal => Color::Red,
    };
    Span::styled(format!("{:<5} ", level.label()), Style::new().fg(color))
}

fn draw_status(frame: &mut Frame, area: Rect, view: &View) {
    let paragraph = match (view.error(), view.draft()) {
        (Some(reason), _) => Paragraph::new(reason).red(),
        (None, Some(draft)) => {
            let name = match draft.target {
                PatternKind::Include => "filter",
                PatternKind::Exclude => "exclude",
            };
            Paragraph::new(format!("{name}: {}▏  (Enter apply, Esc cancel)", draft.text))
        }
        (None, None) => Paragraph::new(status_text(view)),
    };
    frame.render_widget(paragraph.reversed(), area);
}

fn status_text(view: &View) -> String {
    let spec = view.spec();
    let state = if view.is_paused() { format!("PAUSED +{} new", view.new_lines()) } else { "LIVE".into() };
    let mut parts = vec![state, format!("level: {}", spec.min_level.map_or("all", Level::label))];
    let patterns = [("filter", &spec.include), ("exclude", &spec.exclude)];
    let used_patterns = patterns.iter().filter(|(_, text)| !text.is_empty());
    parts.extend(used_patterns.map(|(name, text)| format!("{name}: {text}")));
    parts.extend((spec.syntax == Syntax::Regex).then(|| "regex".into()));
    parts.extend((spec.scope == Scope::AllFields).then(|| "all fields".into()));
    parts.push(KEY_HINTS.into());
    parts.join(" │ ")
}
