//! How many records there are at each moment, with errors and warnings at the foot of the bars.
//! Dragging over it chooses a time range.

use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    Bounds, Context, Div, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Window,
    canvas, div, fill, outline, point, px, size,
};

use super::main_view::{MainView, WindowWidth};
use super::overview::Span;
use super::text;
use super::theme::{BAR_HEIGHT, Palette, SMALL_SIZE};
use super::widgets::{choice, swatch};
use crate::entry::timestamp::Millis;
use crate::filter::TimeRange;
use crate::timeline::{Bar, Severity, Timeline};

const PLOT_HEIGHT: Pixels = px(56.0);
const CAPTION_HEIGHT: Pixels = px(24.0);
const CLOCKS_HEIGHT: Pixels = px(20.0);
/// Room for the numbers beside the bars.
const SCALE_WIDTH: Pixels = px(48.0);
/// Width of one bar with its gap.
const BAR_WIDTH: Pixels = px(6.0);
const BAR_GAP: Pixels = px(1.0);
/// A few lines at one moment would otherwise fill the whole width.
const MAX_BAR_WIDTH: Pixels = px(24.0);
/// Even a single error can be seen.
const MIN_LAYER_HEIGHT: Pixels = px(2.0);
/// Shorter movements of the mouse are clicks.
const MIN_DRAG: Pixels = px(4.0);

/// Where the mouse is on the histogram, as shares of its width.
#[derive(Default)]
pub struct HistogramPointer {
    bounds: Rc<Cell<Bounds<Pixels>>>,
    hovered: Option<f32>,
    /// Where dragging started and where it is now.
    dragged: Option<(f32, f32)>,
}

impl HistogramPointer {
    fn share_at(&self, position: Point<Pixels>) -> f32 {
        let bounds = self.bounds.get();
        if bounds.size.width <= Pixels::ZERO {
            return 0.0;
        }
        ((position.x - bounds.origin.x) / bounds.size.width).clamp(0.0, 1.0)
    }

    /// How many bars fit. Before the first drawing the width is not known.
    pub fn bars(&self, window: &Window) -> usize {
        let drawn = self.bounds.get().size.width;
        let width = if drawn > Pixels::ZERO { drawn } else { window.viewport_size().width };
        (width / BAR_WIDTH) as usize
    }
}

impl MainView {
    pub fn render_histogram(&self, width: WindowWidth, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let number = |count: usize| div().line_height(px(12.0)).child(text::count(count));
        let ends = self.overview.timeline.as_ref().map(|timeline| [highest_total(timeline), 0].map(number));
        let scale = div()
            .flex_none()
            .w(SCALE_WIDTH)
            .h_full()
            .pr(px(8.0))
            .flex()
            .flex_col()
            .items_end()
            .justify_between()
            .text_size(SMALL_SIZE)
            .text_color(palette.muted)
            .children(ends.into_iter().flatten());
        div()
            .flex_none()
            .pr(px(12.0))
            .flex()
            .flex_col()
            .bg(palette.panel)
            .border_b_1()
            .border_color(palette.border)
            .child(self.render_caption(width, cx))
            .child(div().h(PLOT_HEIGHT).flex().child(scale).child(self.render_plot(cx)))
            .child(self.render_clocks(cx))
    }

    /// The choice of the time that the histogram covers.
    pub fn render_spans(&self, width: WindowWidth, cx: &mut Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let mut spans = Vec::new();
        for span in Span::ALL {
            let hint = if span == Span::All { "All lines in memory" } else { "Only the newest part" };
            spans.push(choice(span.label(), self.span == span, &palette).tooltip(hint).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.span = span;
                    this.outdate_overview(cx);
                }),
            ));
        }
        let label = div().pr(px(4.0)).text_color(palette.muted).child("Chart shows");
        div()
            .flex_none()
            .h(BAR_HEIGHT)
            .flex()
            .items_center()
            .gap(px(4.0))
            .when(width == WindowWidth::Wide, |row| row.child(label))
            .children(spans)
    }

    /// What the bars count, or what the mouse points at.
    fn render_caption(&self, width: WindowWidth, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let row = div()
            .flex_none()
            .h(CAPTION_HEIGHT)
            .pl(px(12.0))
            .flex()
            .items_center()
            .gap(px(16.0))
            .whitespace_nowrap()
            .overflow_hidden()
            .text_size(SMALL_SIZE)
            .text_color(palette.muted);
        let Some(timeline) = &self.overview.timeline else {
            return row.child("Lines over time");
        };
        let pointed = self.histogram.hovered.and_then(|share| timeline.bar_at(share));
        let (time, counted) = match pointed {
            Some((moment, bar)) => (format!("From {}", text::minute_clock(moment)), bar),
            None => (format!("Lines per {}", describe_length(timeline.step)), sum_of(timeline)),
        };
        let other = counted.count(Severity::Info) + counted.count(Severity::Other);
        let legend = [
            (Severity::Error, "Errors", counted.count(Severity::Error)),
            (Severity::Warning, "Warnings", counted.count(Severity::Warning)),
            (Severity::Other, "Other", other),
        ];
        let legend = legend.map(|(severity, name, count)| {
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(swatch(palette.severity(severity)))
                .child(format!("{name} {}", text::count(count)))
        });
        let hint = (width == WindowWidth::Wide).then_some("Drag over the bars to choose a time");
        row.child(div().flex_none().text_color(palette.text).child(time))
            .children(legend)
            .child(div().flex_1())
            .children(hint)
    }

    fn render_plot(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let timeline = self.overview.timeline.clone();
        let chosen = self.chosen_share();
        let hovered = self.histogram.hovered.filter(|_| self.histogram.dragged.is_none());
        let stored_bounds = self.histogram.bounds.clone();
        let picture = canvas(
            move |bounds, _, _| stored_bounds.set(bounds),
            move |bounds, (), window, _| {
                if let Some(timeline) = &timeline {
                    paint_bars(bounds, timeline, hovered, &palette, window);
                }
                let foot = Bounds::new(
                    point(bounds.left(), bounds.bottom() - px(1.0)),
                    size(bounds.size.width, px(1.0)),
                );
                window.paint_quad(fill(foot, palette.border));
                if let Some((from, to)) = chosen {
                    paint_choice(bounds, from, to, &palette, window);
                }
            },
        );
        div()
            .id("histogram")
            .flex_1()
            .min_w_0()
            .h_full()
            .cursor_crosshair()
            .child(picture.size_full())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    let share = this.histogram.share_at(event.position);
                    this.histogram.dragged = Some((share, share));
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                let share = this.histogram.share_at(event.position);
                this.histogram.hovered = Some(share);
                if let Some((_, end)) = &mut this.histogram.dragged {
                    *end = share;
                }
                cx.notify();
            }))
            .on_hover(cx.listener(|this, is_hovered: &bool, _, cx| {
                if !is_hovered {
                    this.histogram.hovered = None;
                    cx.notify();
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::finish_choice))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::finish_choice))
    }

    /// The part that is being dragged over, or the range of the filter.
    fn chosen_share(&self) -> Option<(f32, f32)> {
        if let Some((start, end)) = self.histogram.dragged {
            return Some((start.min(end), start.max(end)));
        }
        let timeline = self.overview.timeline.as_ref()?;
        let TimeRange { from, to } = self.state.wanted_filter.time_range?;
        Some((timeline.share_of(from), timeline.share_of(to)))
    }

    /// A click takes the range back, a drag chooses a new one.
    fn finish_choice(&mut self, event: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some((start, _)) = self.histogram.dragged.take() else {
            return;
        };
        let end = self.histogram.share_at(event.position);
        let is_drag = self.histogram.bounds.get().size.width * (end - start).abs() >= MIN_DRAG;
        let range = self.overview.timeline.as_ref().filter(|_| is_drag).map(|timeline| TimeRange {
            from: timeline.moment_at(start.min(end)),
            to: timeline.moment_at(start.max(end)),
        });
        self.change_filter(|state| state.wanted_filter.time_range = range, cx);
    }

    fn render_clocks(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let clocks = self.overview.timeline.as_ref().map(|timeline| {
            [0.0, 0.5, 1.0].map(|share| div().child(text::minute_clock(timeline.moment_at(share))))
        });
        div()
            .flex_none()
            .h(CLOCKS_HEIGHT)
            .pl(SCALE_WIDTH)
            .flex()
            .items_center()
            .justify_between()
            .text_size(SMALL_SIZE)
            .text_color(palette.muted)
            .children(clocks.into_iter().flatten())
    }
}

fn highest_total(timeline: &Timeline) -> usize {
    timeline.bars.iter().map(|bar| bar.total()).max().unwrap_or(0)
}

fn sum_of(timeline: &Timeline) -> Bar {
    timeline.bars.iter().fold(Bar::default(), |sum, bar| sum.plus(*bar))
}

/// What comes after "per": `250 ms`, `30 s`, `minute`, `5 min` or `2 d`.
fn describe_length(length: Millis) -> String {
    use crate::entry::timestamp::{DAY, HOUR, MINUTE, SECOND};
    let units = [(DAY, "day", "d"), (HOUR, "hour", "h"), (MINUTE, "minute", "min"), (SECOND, "second", "s")];
    match units.into_iter().find(|(unit, ..)| length >= *unit) {
        None => format!("{length} ms"),
        Some((unit, single, _)) if length == unit => single.into(),
        Some((unit, _, short)) => format!("{} {short}", length / unit),
    }
}

/// Stacks the errors, the warnings and the rest from the foot upwards.
fn paint_bars(
    bounds: Bounds<Pixels>,
    timeline: &Timeline,
    hovered: Option<f32>,
    palette: &Palette,
    window: &mut Window,
) {
    let highest = highest_total(timeline).max(1);
    let hovered = hovered.and_then(|share| timeline.index_at(share));
    // Whole pixels keep the bars equally sharp.
    let left_of = |index: usize| {
        (bounds.left() + bounds.size.width * (index as f32 / timeline.bars.len() as f32)).round()
    };
    for (index, bar) in timeline.bars.iter().enumerate() {
        let (left, right) = (left_of(index), left_of(index + 1));
        let width = (right - left - BAR_GAP).clamp(px(1.0), MAX_BAR_WIDTH);
        let part =
            |bottom: Pixels, height: Pixels| Bounds::new(point(left, bottom - height), size(width, height));
        if hovered == Some(index) {
            window.paint_quad(fill(part(bounds.bottom(), bounds.size.height), palette.hover));
        }
        let mut bottom = bounds.bottom();
        for (severity, count) in layers_of(*bar) {
            let height = (bounds.size.height * (count as f32 / highest as f32)).max(MIN_LAYER_HEIGHT);
            // The smallest layers are drawn larger than they are, so the last one can lack room.
            let height = height.min(bottom - bounds.top());
            window.paint_quad(fill(part(bottom, height), palette.severity(severity)));
            bottom -= height;
        }
    }
}

fn layers_of(bar: Bar) -> impl Iterator<Item = (Severity, usize)> {
    let counted = Severity::ALL.into_iter().map(move |severity| (severity, bar.count(severity)));
    counted.filter(|(_, count)| *count > 0)
}

fn paint_choice(bounds: Bounds<Pixels>, from: f32, to: f32, palette: &Palette, window: &mut Window) {
    let part = |from: f32, to: f32| {
        let left = bounds.left() + bounds.size.width * from;
        Bounds::new(point(left, bounds.top()), size(bounds.size.width * (to - from), bounds.size.height))
    };
    for outside in [part(0.0, from), part(to, 1.0)] {
        window.paint_quad(fill(outside, palette.panel.opacity(0.65)));
    }
    window.paint_quad(outline(part(from, to), palette.accent, gpui::BorderStyle::Solid));
}

#[cfg(test)]
mod tests;
