//! The river: how many records flowed by at each moment. Its core is red where errors are.
//! Dragging over it chooses a time range.

use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    Bounds, Context, FontWeight, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Path,
    PathBuilder, Pixels, Point, Window, canvas, div, fill, point, px, size,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::{ActiveTheme, Icon, IconName, Selectable, Sizable};
use gpui_kit_assets::IconName as ExtraIcon;

use super::main_view::{KEY_CONTEXT, MainView, WindowWidth};
use super::overview::Span;
use super::text;
use super::theme::{Palette, SECTION_SIZE, SMALL_SIZE};
use super::{TITLE, TogglePause};
use crate::filter::TimeRange;
use crate::timeline::{Bar, Severity, Timeline};

const WATER_HEIGHT: f32 = 64.0;
/// Even a single error can be seen.
const MIN_LAYER_HEIGHT: f32 = 3.0;
const THREAD_HEIGHT: f32 = 1.0;
/// Shorter movements of the mouse are clicks.
const MIN_DRAG: Pixels = px(4.0);

/// Where the mouse is on the river, as shares of its width.
#[derive(Default)]
pub struct RiverPointer {
    bounds: Rc<Cell<Bounds<Pixels>>>,
    hovered: Option<f32>,
    /// Where dragging started and where it is now.
    dragged: Option<(f32, f32)>,
}

impl RiverPointer {
    fn share_at(&self, position: Point<Pixels>) -> f32 {
        let bounds = self.bounds.get();
        if bounds.size.width <= Pixels::ZERO {
            return 0.0;
        }
        ((position.x - bounds.origin.x) / bounds.size.width).clamp(0.0, 1.0)
    }
}

impl MainView {
    pub fn render_river(&self, width: WindowWidth, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        div()
            .flex_none()
            .flex()
            .flex_col()
            .bg(palette.surface)
            .child(self.render_banks(width, cx))
            .child(self.render_water(cx))
            .child(self.render_clocks(cx))
    }

    /// The row above the water: the name, what the mouse points at, and the main actions.
    fn render_banks(&self, width: WindowWidth, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let mut spans = Vec::new();
        for span in Span::ALL {
            spans.push(self.render_span(span, cx));
        }
        div()
            .flex_none()
            .h(px(44.0))
            .px_3()
            .flex()
            .items_center()
            .gap_2()
            .child(Icon::new(ExtraIcon::WavesHorizontal).text_color(palette.accent))
            .child(div().flex_none().text_size(SECTION_SIZE).font_weight(FontWeight::SEMIBOLD).child(TITLE))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .pl_2()
                    .truncate()
                    .text_size(SMALL_SIZE)
                    .text_color(palette.muted)
                    .child(self.describe_pointer(width)),
            )
            .child(div().flex_none().flex().gap(px(2.0)).children(spans))
            .child(render_theme_button(cx))
            .child(self.render_pause_button(cx))
    }

    fn describe_pointer(&self, width: WindowWidth) -> String {
        let timeline = self.overview.timeline.as_ref();
        let pointed = self.river.hovered.and_then(|share| timeline?.bar_at(share));
        match (pointed, width) {
            (Some((moment, bar)), _) => {
                let errors = bar.count(Severity::Error);
                let warnings = bar.count(Severity::Warning);
                let (clock, total) = (text::minute_clock(moment), text::count(bar.total()));
                format!("{clock}  {total} lines, {errors} errors, {warnings} warnings")
            }
            (None, WindowWidth::Wide) if timeline.is_some() => "Drag over the river to choose a time".into(),
            (None, _) => String::new(),
        }
    }

    fn render_span(&self, span: Span, cx: &mut Context<Self>) -> Button {
        let is_chosen = self.span == span;
        Button::new(span.label())
            .label(span.label())
            .xsmall()
            .ghost()
            .selected(is_chosen)
            .tooltip(if span == Span::All { "All lines in memory" } else { "Only the newest part" })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.span = span;
                this.outdate_overview(cx);
            }))
    }

    /// Going back to the end is the main action while paused, pausing is not while live.
    fn render_pause_button(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let new_lines = self.state.store.new_lines();
        let button =
            Button::new("pause").small().on_click(cx.listener(|this, _, _, cx| this.toggle_pause(cx)));
        if !self.state.is_paused() {
            return button.outline().icon(IconName::Pause).label("Pause").tooltip_with_action(
                "Stop scrolling, new lines are still collected",
                &TogglePause,
                Some(KEY_CONTEXT),
            );
        }
        let label = match new_lines {
            0 => "Go live".into(),
            new_lines => format!("Go live ({} new)", text::count(new_lines)),
        };
        button.primary().icon(IconName::Play).label(label).tooltip_with_action(
            "Follow the newest lines again",
            &TogglePause,
            Some(KEY_CONTEXT),
        )
    }

    fn render_water(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let timeline = self.overview.timeline.clone();
        let chosen = self.chosen_share();
        let hovered = self.river.hovered.filter(|_| self.river.dragged.is_none());
        let stored_bounds = self.river.bounds.clone();
        let picture = canvas(
            move |bounds, _, _| stored_bounds.set(bounds),
            move |bounds, (), window, _| {
                paint_thread(bounds, &palette, window);
                if let Some(timeline) = &timeline {
                    paint_layers(bounds, timeline, &palette, window);
                }
                if let Some(share) = hovered {
                    let line = part_of(bounds, share, share).dilate_width(px(0.5));
                    window.paint_quad(fill(line, palette.text.opacity(0.5)));
                }
                if let Some((from, to)) = chosen {
                    paint_choice(bounds, from, to, &palette, window);
                }
            },
        );
        div()
            .id("river")
            .flex_none()
            .w_full()
            .h(px(WATER_HEIGHT))
            .cursor_crosshair()
            .child(picture.size_full())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    let share = this.river.share_at(event.position);
                    this.river.dragged = Some((share, share));
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                let share = this.river.share_at(event.position);
                this.river.hovered = Some(share);
                if let Some((_, end)) = &mut this.river.dragged {
                    *end = share;
                }
                cx.notify();
            }))
            .on_hover(cx.listener(|this, is_hovered: &bool, _, cx| {
                if !is_hovered {
                    this.river.hovered = None;
                    cx.notify();
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::finish_choice))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::finish_choice))
    }

    /// The part that is being dragged over, or the range of the filter.
    fn chosen_share(&self) -> Option<(f32, f32)> {
        if let Some((start, end)) = self.river.dragged {
            return Some((start.min(end), start.max(end)));
        }
        let timeline = self.overview.timeline.as_ref()?;
        let TimeRange { from, to } = self.state.wanted_filter.time_range?;
        Some((timeline.share_of(from), timeline.share_of(to)))
    }

    /// A click takes the range back, a drag chooses a new one.
    fn finish_choice(&mut self, event: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some((start, _)) = self.river.dragged.take() else {
            return;
        };
        let end = self.river.share_at(event.position);
        let is_drag = self.river.bounds.get().size.width * (end - start).abs() >= MIN_DRAG;
        let range = self.overview.timeline.as_ref().filter(|_| is_drag).map(|timeline| TimeRange {
            from: timeline.moment_at(start.min(end)),
            to: timeline.moment_at(start.max(end)),
        });
        self.change_filter(|state| state.wanted_filter.time_range = range, cx);
    }

    fn render_clocks(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let clocks = self.overview.timeline.as_ref().map(|timeline| {
            [0.0, 0.5, 1.0].map(|share| div().child(text::minute_clock(timeline.moment_at(share))))
        });
        div()
            .flex_none()
            .h(px(20.0))
            .px_3()
            .flex()
            .items_center()
            .justify_between()
            .text_size(px(11.0))
            .font_family(cx.theme().mono_font_family.clone())
            .text_color(palette.muted)
            .children(clocks.into_iter().flatten())
    }
}

/// The part of the water between two shares of its width.
fn part_of(bounds: Bounds<Pixels>, from: f32, to: f32) -> Bounds<Pixels> {
    let left = bounds.origin.x + bounds.size.width * from;
    Bounds::new(point(left, bounds.origin.y), size(bounds.size.width * (to - from), bounds.size.height))
}

trait DilateWidth {
    fn dilate_width(self, by: Pixels) -> Self;
}

impl DilateWidth for Bounds<Pixels> {
    fn dilate_width(mut self, by: Pixels) -> Self {
        self.origin.x -= by;
        self.size.width += by * 2.0;
        self
    }
}

/// The river never dries up completely.
fn paint_thread(bounds: Bounds<Pixels>, palette: &Palette, window: &mut Window) {
    window.paint_quad(fill(centered(bounds, px(THREAD_HEIGHT)), palette.accent.opacity(0.35)));
}

fn centered(bounds: Bounds<Pixels>, height: Pixels) -> Bounds<Pixels> {
    let top = bounds.origin.y + (bounds.size.height - height) / 2.0;
    Bounds::new(point(bounds.origin.x, top), size(bounds.size.width, height))
}

/// Paints from the bank to the core. Each layer covers the middle of the one before it, so the
/// visible parts are proportional to the numbers.
fn paint_layers(bounds: Bounds<Pixels>, timeline: &Timeline, palette: &Palette, window: &mut Window) {
    let highest = timeline.bars.iter().map(|bar| bar.total()).max().unwrap_or(0).max(1);
    for (number, severity) in Severity::ALL.into_iter().enumerate().rev() {
        let covered = &Severity::ALL[..=number];
        let heights: Vec<_> = timeline
            .bars
            .iter()
            .map(|bar| layer_height(*bar, covered, highest, bounds.size.height))
            .collect();
        // A path that cannot be built leaves a gap in the picture and nothing else.
        if let Ok(path) = layer_path(bounds, &heights) {
            window.paint_path(path, palette.severity(severity));
        }
    }
}

fn layer_height(bar: Bar, covered: &[Severity], highest: usize, full_height: Pixels) -> Pixels {
    match covered.iter().map(|severity| bar.count(*severity)).sum() {
        0 => Pixels::ZERO,
        count => (full_height * (count as f32 / highest as f32)).max(px(MIN_LAYER_HEIGHT)),
    }
}

/// A smooth shape around the middle line that has the given height at the middle of each bar.
fn layer_path(bounds: Bounds<Pixels>, heights: &[Pixels]) -> gpui::Result<Path> {
    let middle = bounds.origin.y + bounds.size.height / 2.0;
    let bar_width = bounds.size.width / heights.len() as f32;
    let left = |index: usize| bounds.origin.x + bar_width * (index as f32 + 0.5);
    let upper = heights.iter().enumerate().map(|(index, height)| point(left(index), middle - *height / 2.0));
    let lower = heights.iter().enumerate().map(|(index, height)| point(left(index), middle + *height / 2.0));
    let (start, end) = (point(bounds.left(), middle), point(bounds.right(), middle));
    let mut path = PathBuilder::fill();
    path.move_to(start);
    let turn = curve_through(&mut path, start, upper);
    curve_to(&mut path, turn, end);
    let turn = curve_through(&mut path, end, lower.rev());
    curve_to(&mut path, turn, start);
    path.close();
    path.build()
}

/// Returns the last point.
fn curve_through(
    path: &mut PathBuilder,
    start: Point<Pixels>,
    points: impl Iterator<Item = Point<Pixels>>,
) -> Point<Pixels> {
    points.fold(start, |from, to| {
        curve_to(path, from, to);
        to
    })
}

/// Level at both ends, so the curve never goes beyond the numbers it connects.
fn curve_to(path: &mut PathBuilder, from: Point<Pixels>, to: Point<Pixels>) {
    let between = (from.x + to.x) / 2.0;
    path.cubic_bezier_to(to, point(between, from.y), point(between, to.y));
}

fn paint_choice(bounds: Bounds<Pixels>, from: f32, to: f32, palette: &Palette, window: &mut Window) {
    let shade = palette.surface.opacity(0.7);
    window.paint_quad(fill(part_of(bounds, 0.0, from), shade));
    window.paint_quad(fill(part_of(bounds, to, 1.0), shade));
    window.paint_quad(fill(part_of(bounds, from, to), palette.own.opacity(0.14)));
    for edge in [from, to] {
        window.paint_quad(fill(part_of(bounds, edge, edge).dilate_width(px(1.0)), palette.own));
    }
}

fn render_theme_button(cx: &mut Context<MainView>) -> impl IntoElement + use<> {
    let is_dark = cx.theme().is_dark();
    let (icon, name) =
        if is_dark { (IconName::Sun, "Use light colors") } else { (IconName::Moon, "Use dark colors") };
    Button::new("theme")
        .ghost()
        .small()
        .icon(icon)
        .accessibility_label(name)
        .tooltip(name)
        .on_click(cx.listener(|this, _, window, cx| this.toggle_mode(window, cx)))
}
