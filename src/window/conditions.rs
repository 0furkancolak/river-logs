//! The strips between the search and the log. Each one is there only while it has something to
//! show: saved filters, conditions, a broken pattern, and alerts.

use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, Div, Hsla, SharedString, Window, div, px};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::Input;
use gpui_component::{Icon, IconName, IconNamed, Sizable};
use gpui_kit_assets::IconName as ExtraIcon;

use super::main_view::MainView;
use super::text;
use super::theme::{Palette, SMALL_SIZE, tint};
use crate::filter::TimeRange;
use crate::similar;

const NAME_WIDTH: f32 = 220.0;
const CHIP_MAX_WIDTH: f32 = 320.0;

fn strip(palette: &Palette) -> Div {
    div()
        .flex_none()
        .px_3()
        .py_2()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_2()
        .border_b_1()
        .border_color(palette.border)
}

impl MainView {
    /// The conditions that no other control shows, each with a button to remove it.
    pub fn render_conditions(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let spec = &self.state.wanted_filter;
        let mut chips = Vec::new();
        if let Some(TimeRange { from, to }) = spec.time_range {
            let label = format!("{} to {}", text::minute_clock(from), text::minute_clock(to));
            chips.push(chip(
                "range",
                ExtraIcon::Clock,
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
            chips.push(chip(format!("rule-{index}"), ExtraIcon::Braces, rule.to_string(), cx, remove));
        }
        if let Some(template) = &spec.template {
            let remove = cx.listener(|this, _: &ClickEvent, _: &mut Window, cx| {
                this.change_filter(|state| state.wanted_filter.template = None, cx);
            });
            chips.push(chip(
                "template",
                ExtraIcon::Layers,
                similar::title_of(template).to_string(),
                cx,
                remove,
            ));
        }
        (!chips.is_empty()).then(|| strip(&Palette::of(cx)).children(chips))
    }

    /// The saved filters and a place to save the current one.
    pub fn render_shelf(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let filters = self.shelf.as_ref()?;
        let palette = Palette::of(cx);
        let mut chips = Vec::new();
        for (index, (name, filter)) in filters.iter().enumerate() {
            let (filter, forgotten) = (filter.clone(), name.clone());
            let apply = Button::new(("saved-filter", index)).label(name.clone()).small().outline().on_click(
                cx.listener(move |this, _, window, cx| {
                    let spec = filter.to_spec(&this.state.names);
                    this.shelf = None;
                    this.use_filter(|state| state.wanted_filter = spec, window, cx);
                }),
            );
            let forget = Button::new(("forget-filter", index))
                .icon(IconName::Close)
                .xsmall()
                .ghost()
                .accessibility_label("Delete this saved filter")
                .tooltip("Delete this saved filter")
                .on_click(cx.listener(move |this, _, _, cx| this.forget_filter(&forgotten, cx)));
            chips.push(div().flex().items_center().child(apply).child(forget));
        }
        let hint = filters
            .is_empty()
            .then(|| div().text_color(palette.muted).child("No filter is saved yet. Save the current one:"));
        let save = Button::new("save-filter")
            .label("Save")
            .small()
            .primary()
            .on_click(cx.listener(|this, _, window, cx| this.save_filter(window, cx)));
        let name = div().w(px(NAME_WIDTH)).child(Input::new(&self.name_input).small());
        Some(strip(&palette).bg(palette.surface).children(hint).children(chips).child(name).child(save))
    }

    pub fn render_filter_error(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let palette = Palette::of(cx);
        let error = self.filter_error.clone()?;
        Some(
            strip(&palette)
                .bg(tint(palette.error))
                .child(Icon::new(IconName::CircleAlert).small().text_color(palette.error))
                .child(div().min_w_0().child(format!("{error}. The last valid search is still in use."))),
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
        let show = Button::new("show-alert").label("Show").small().outline().on_click(cx.listener(
            move |this, _, _, cx| {
                match this.state.go_to(report.latest) {
                    Some(index) => {
                        this.groups = None;
                        this.reveal(index);
                    }
                    None => this.feedback = Some("The filter hides this line, or it was dropped".into()),
                }
                cx.notify();
            },
        ));
        let dismiss = Button::new("dismiss-alert")
            .icon(IconName::Close)
            .small()
            .ghost()
            .accessibility_label("Dismiss the alert")
            .tooltip("Dismiss the alert")
            .on_click(cx.listener(|this, _, _, cx| {
                this.state.alert_report = None;
                cx.notify();
            }));
        Some(
            strip(&palette)
                .flex_nowrap()
                .bg(tint(palette.warning))
                .child(Icon::new(ExtraIcon::BellRing).small().text_color(palette.warning))
                .child(div().flex_none().child(title))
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
    icon: impl IconNamed,
    label: String,
    cx: &Context<MainView>,
    remove: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let color: Hsla = Palette::of(cx).own;
    div()
        .flex_none()
        .h(px(26.0))
        .pl_2()
        .pr(px(2.0))
        .flex()
        .items_center()
        .gap_1()
        .rounded_full()
        .bg(tint(color))
        .border_1()
        .border_color(color.opacity(0.5))
        .text_size(SMALL_SIZE)
        .child(Icon::new(icon).xsmall().text_color(color))
        .child(div().max_w(px(CHIP_MAX_WIDTH)).truncate().child(label))
        .child(
            Button::new(id.into())
                .icon(IconName::Close)
                .xsmall()
                .ghost()
                .accessibility_label("Remove this condition")
                .tooltip("Remove this condition")
                .on_click(remove),
        )
        .into_any_element()
}
