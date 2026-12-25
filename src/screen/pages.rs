//! The pages that cover the log: all keys, one whole record, and the groups of similar ones.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::Line;
use ratatui::widgets::{Paragraph, Wrap};

use super::draw::level_color;
use super::view::View;
use crate::entry::LogEntry;
use crate::entry::timestamp;
use crate::similar::{self, Group};
use crate::store::Direction;

#[cfg(test)]
mod tests;

pub const ALL_KEYS: &str = "\
Reading    Space pause or resume   Up Down PageUp PageDown Home End scroll   Left Right sideways
           j k choose a line   Enter whole record   b bookmark   [ ] previous, next bookmark
           e E next, previous error   n N next, previous match   t timeline   o sort by time
Filters    / text   x exclusion   l next level   r regular expressions   f search all fields
           w field rule, again to remove   m only mark matches   g similar lines   Esc clear
           S save filter   F next saved filter
Output     s write the shown lines to a file   c fields as columns
           ? this page   q quit";

pub enum Page {
    Keys,
    /// The chosen record with all lines and fields.
    Details {
        scroll: usize,
    },
    Groups {
        groups: Vec<Group>,
        chosen: usize,
    },
}

impl Page {
    pub fn scroll(&mut self, direction: Direction, rows: usize) {
        let (position, end) = match self {
            Self::Keys => return,
            Self::Details { scroll } => (scroll, usize::MAX),
            Self::Groups { groups, chosen } => (chosen, groups.len()),
        };
        *position = match direction {
            Direction::Older => position.saturating_sub(rows),
            Direction::Newer => position.saturating_add(rows).min(end.saturating_sub(1)),
        };
    }
}

/// Draws the open page and tells whether there is one.
pub fn draw(frame: &mut Frame, area: Rect, view: &mut View) -> bool {
    let Some(mut page) = view.open_page.take() else {
        return false;
    };
    match &mut page {
        Page::Keys => frame.render_widget(Paragraph::new(ALL_KEYS).wrap(Wrap { trim: false }), area),
        Page::Details { scroll } => draw_details(frame, area, view, scroll),
        Page::Groups { groups, chosen } => draw_groups(frame, area, groups, *chosen),
    }
    view.open_page = Some(page);
    true
}

fn draw_details(frame: &mut Frame, area: Rect, view: &View, scroll: &mut usize) {
    let Some(entry) = view.chosen_entry() else {
        frame.render_widget(Paragraph::new("This line is no longer in memory.").yellow(), area);
        return;
    };
    let lines = detail_lines(view, entry);
    let width = usize::from(area.width).max(1);
    let height: usize = lines.iter().map(|line| line.width().div_ceil(width).max(1)).sum();
    *scroll = (*scroll).min(height.saturating_sub(area.height.into()));
    let offset = u16::try_from(*scroll).unwrap_or(u16::MAX);
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }).scroll((offset, 0)), area);
}

fn detail_lines<'a>(view: &'a View, entry: &'a LogEntry) -> Vec<Line<'a>> {
    let mut origin = vec![view.label(entry.source).trim_end().cyan().bold()];
    origin.push(format!("  {}", timestamp::format_millis(entry.moment)).dark_gray());
    origin.extend(entry.stamp.is_none().then(|| " (estimated)".dark_gray()));
    let mut lines = vec![Line::from(origin), Line::from(entry.to_string())];
    lines.extend(entry.more.iter().map(|line| Line::from(line.as_str())));
    for field in entry.fields().iter() {
        let mut values = field.value.split('\n');
        let first = values.next().unwrap_or_default();
        lines.push(Line::from(vec![format!("{} = ", field.name).cyan(), first.to_string().into()]));
        lines.extend(values.map(|value| Line::from(value.to_string())));
    }
    lines
}

fn draw_groups(frame: &mut Frame, area: Rect, groups: &[Group], chosen: usize) {
    if groups.is_empty() {
        frame.render_widget(Paragraph::new("No lines to group."), area);
        return;
    }
    // The chosen row stays visible.
    let first = (chosen + 1).saturating_sub(area.height.into());
    let rows = groups.iter().enumerate().skip(first).take(area.height.into()).map(|(index, group)| {
        let color = group.worst_level.map_or(Color::Reset, level_color);
        let row = Line::from(vec![
            format!("{:>7} x ", group.count).bold(),
            format!("{:<5} ", group.worst_level.map_or("", |level| level.label())).fg(color),
            similar::title_of(&group.template).into(),
        ]);
        if index == chosen { row.style(Style::new().reversed()) } else { row }
    });
    frame.render_widget(Paragraph::new(rows.collect::<Vec<_>>()), area);
}
