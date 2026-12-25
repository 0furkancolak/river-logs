//! The narrow map of the whole list at its right edge: errors, bookmarks and what is visible.
//! Pressing or dragging on it scrolls.

use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    Bounds, Context, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, canvas, div, fill, point,
    px, size,
};

use super::log_row::ROW_HEIGHT;
use super::main_view::MainView;
use super::overview::{MAP_PLACES, MapMark};
use super::theme::Palette;

pub const WIDTH: f32 = 16.0;
const MARK_HEIGHT: f32 = 2.0;
const MIN_VIEW_HEIGHT: f32 = 14.0;

impl MainView {
    pub fn render_map(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let marks = self.overview.map.clone();
        let handle = self.scroll.0.borrow().base_handle.clone();
        let rows = self.state.row_count();
        let bounds_cell: Rc<Cell<Bounds<Pixels>>> = Rc::default();
        let (painted_bounds, pressed_bounds) = (bounds_cell.clone(), bounds_cell.clone());
        let picture = canvas(
            move |bounds, _, _| painted_bounds.set(bounds),
            move |bounds, (), window, _| {
                let content = (ROW_HEIGHT * rows as f32).max(px(1.0));
                let visible = (bounds.size.height / content).min(1.0);
                let start = (-handle.offset().y / content).clamp(0.0, 1.0 - visible);
                if visible < 1.0 {
                    let view = part_of(bounds, start, visible, px(MIN_VIEW_HEIGHT));
                    window.paint_quad(fill(view, palette.muted.opacity(0.28)).corner_radii(px(3.0)));
                }
                for (place, mark) in marks.iter().enumerate() {
                    if let Some(mark) = mark {
                        let share = place as f32 / MAP_PLACES as f32;
                        let line = part_of(bounds, share, 0.0, px(MARK_HEIGHT));
                        window.paint_quad(fill(line, color_of(*mark, &palette)));
                    }
                }
            },
        );
        div()
            .id("map")
            .flex_none()
            .w(px(WIDTH))
            .h_full()
            .bg(palette.surface)
            .border_l_1()
            .border_color(palette.border)
            .child(picture.size_full())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    this.scroll_to_place(pressed_bounds.get(), event.position, cx);
                }),
            )
            .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                if event.pressed_button == Some(MouseButton::Left) {
                    this.scroll_to_place(bounds_cell.get(), event.position, cx);
                }
            }))
    }

    /// Brings the pressed place to the middle of the list.
    fn scroll_to_place(&mut self, map: Bounds<Pixels>, pressed: Point<Pixels>, cx: &mut Context<Self>) {
        let share = ((pressed.y - map.origin.y) / map.size.height).clamp(0.0, 1.0);
        let middle = (share * self.state.row_count() as f32) as usize;
        let last_top = self.state.row_count().saturating_sub(self.visible_rows());
        self.scroll_to_top_row(middle.saturating_sub(self.visible_rows() / 2).min(last_top));
        cx.notify();
    }
}

fn part_of(bounds: Bounds<Pixels>, start: f32, length: f32, min_height: Pixels) -> Bounds<Pixels> {
    let height = (bounds.size.height * length).max(min_height);
    let top = (bounds.size.height * start).min(bounds.size.height - height);
    let inset = px(3.0);
    Bounds::new(
        point(bounds.origin.x + inset, bounds.origin.y + top),
        size(bounds.size.width - inset * 2.0, height),
    )
}

fn color_of(mark: MapMark, palette: &Palette) -> gpui::Hsla {
    match mark {
        MapMark::Error => palette.error,
        MapMark::Bookmark => palette.own,
    }
}
