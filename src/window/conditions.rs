//! The strips above the log. Each one is there only while it has something to show: conditions, a
//! broken pattern, and alerts.

use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, Div, FontWeight, SharedString, Window, div, px};
use gpui_component::{Icon, IconName, Sizable};
use gpui_kit_assets::IconName as ExtraIcon;

use super::main_view::MainView;
use super::text;
use super::theme::{BAR_HEIGHT, Palette, RADIUS};
use super::widgets::{small_icon_button, text_button};
use crate::filter::TimeRange;
use crate::similar;

const CHIP_MAX_WIDTH: f32 = 320.0;

fn strip(palette: &Palette) -> Div {
    div()
        .flex_none()
        .px(px(12.0))
        .py(px(4.0))
        .min_h(BAR_HEIGHT)
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(8.0))
        .border_b_1()
        .border_color(palette.border)
}

impl MainView {
    /// The conditions that no other control shows, each with a button to remove it.
    pub fn render_conditions(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let spec = &self.state.wanted_filter;
        let mut chips = Vec::new();
        if let Some(TimeRange { from, to }) = spec.time_range {
            let label = format!("From {} to {}", text::minute_clock(from), text::minute_clock(to));
            chips.push(chip(
                "range",
                label,
                cx,
                cx.listener(|this, _, _, cx| {
                    this.change_filter(|state| state.wanted_filter.time_range = None, cx);
                }),
            ));
        }
        for (index, rule) in spec.fields.iter().enumerate() {
            let removed = rule.clone();
            let remove = cx.listener(move |this, _: &ClickEvent, _: &mut Window, cx| {
                this.change_filter(|state| state.wanted_filter.toggle_field(removed.clone()), cx);
            });
            chips.push(chip(format!("rule-{index}"), rule.to_string(), cx, remove));
        }
        if let Some(template) = &spec.template {
            let remove = cx.listener(|this, _: &ClickEvent, _: &mut Window, cx| {
                this.change_filter(|state| state.wanted_filter.template = None, cx);
            });
            chips.push(chip("template", format!("Similar to: {}", similar::title_of(template)), cx, remove));
        }
        (!chips.is_empty()).then(|| {
            let palette = Palette::of(cx);
            let label = div().text_color(palette.muted).child("Shows only");
            strip(&palette).child(label).children(chips)
        })
    }

    pub fn render_filter_error(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let palette = Palette::of(cx);
        let error = self.filter_error.clone()?;
        Some(
            strip(&palette)
                .child(Icon::new(IconName::CircleAlert).small().text_color(palette.error))
                .child(div().min_w_0().text_color(palette.error).child(error))
                .child(div().text_color(palette.muted).child("The last valid search is still in use.")),
        )
    }

    pub fn render_alert(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let report = self.state.alert_report?;
        let palette = Palette::of(cx);
        let latest = self.state.store.get(report.latest).map(|entry| entry.message().to_string());
        let title = match report.count {
            1 => "Alert".into(),
            count => format!("{} alerts, the latest", text::count(count)),
        };
        let show = text_button("show-alert", "Show the line").on_click(cx.listener(move |this, _, _, cx| {
            match this.state.go_to(report.latest) {
                Some(index) => {
                    this.groups = None;
                    this.reveal(index);
                }
                None => this.feedback = Some("The filter hides this line, or it was dropped".into()),
            }
            cx.notify();
        }));
        let dismiss = small_icon_button("dismiss-alert", IconName::Close, "Dismiss the alert").on_click(
            cx.listener(|this, _, _, cx| {
                this.state.alert_report = None;
                cx.notify();
            }),
        );
        Some(
            strip(&palette)
                .flex_nowrap()
                .child(Icon::new(ExtraIcon::BellRing).small().text_color(palette.warning))
                .child(div().flex_none().font_weight(FontWeight::SEMIBOLD).child(title))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(palette.muted)
                        .child(latest.unwrap_or_default()),
                )
                .child(show)
                .child(dismiss),
        )
    }
}

fn chip(
    id: impl Into<SharedString>,
    label: String,
    cx: &Context<MainView>,
    remove: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let palette = Palette::of(cx);
    div()
        .flex_none()
        .h(px(24.0))
        .pl(px(8.0))
        .pr(px(2.0))
        .flex()
        .items_center()
        .gap(px(4.0))
        .rounded(RADIUS)
        .bg(palette.hover)
        .child(div().max_w(px(CHIP_MAX_WIDTH)).truncate().child(label))
        .child(small_icon_button(id.into(), IconName::Close, "Remove this condition").on_click(remove))
        .into_any_element()
}
