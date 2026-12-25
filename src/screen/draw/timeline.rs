//! One row that shows when the records happened. The height of a bar is their number, its color
//! the worst severity among them.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Stylize};
use ratatui::text::{Line, Span};

use crate::entry::timestamp::{self, Millis};
use crate::store::LogStore;
use crate::timeline::{Bar, Severity, Timeline};

const HEIGHTS: [&str; 8] = ["▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];
/// Length of `12:00:01`.
const CLOCK_BYTES: usize = 8;

pub fn draw(frame: &mut Frame, area: Rect, store: &LogStore) {
    let room = usize::from(area.width).saturating_sub(2 * (CLOCK_BYTES + 1));
    let Some(timeline) = Timeline::build(store.severities(), room, None).filter(|_| room > 0) else {
        return;
    };
    let highest = timeline.bars.iter().map(|bar| bar.total()).max().unwrap_or(0);
    let mut spans = vec![format!("{} ", clock(timeline.start)).dark_gray()];
    spans.extend(timeline.bars.iter().map(|bar| bar_span(*bar, highest)));
    spans.push(format!(" {}", clock(timeline.end())).dark_gray());
    frame.render_widget(Line::from(spans), area);
}

fn clock(moment: Millis) -> String {
    timestamp::format_clock(moment).chars().take(CLOCK_BYTES).collect()
}

fn bar_span(bar: Bar, highest: usize) -> Span<'static> {
    let Some(worst) = Severity::ALL.into_iter().find(|severity| bar.count(*severity) > 0) else {
        return " ".into();
    };
    let color = match worst {
        Severity::Error => Color::Red,
        Severity::Warning => Color::Yellow,
        Severity::Info => Color::Green,
        Severity::Other => Color::DarkGray,
    };
    let height = (bar.total() * HEIGHTS.len()).div_ceil(highest).clamp(1, HEIGHTS.len());
    HEIGHTS[height - 1].fg(color)
}
