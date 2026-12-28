//! What the forms of the reports draw: cards, rows, check boxes, choices.

use gpui::prelude::*;
use gpui::{AnimationExt, AnyElement, FontWeight, Role, SharedString, div, px, rgb};

use crate::ui::{assets, theme};

pub(crate) fn card(id: impl Into<SharedString>) -> gpui::Stateful<gpui::Div> {
    let id = id.into();
    let selector = id.to_string();
    div()
        .id(gpui::ElementId::Name(id))
        .debug_selector(move || selector.clone())
        .flex()
        .flex_col()
        .gap_3()
        .p_5()
        .rounded(px(14.))
        .bg(rgb(theme::PANEL))
        .border_1()
        .border_color(rgb(theme::LINE))
}

/// A ring that turns while something is being made.
pub(crate) fn spinner(id: &'static str, size: f32) -> impl IntoElement {
    gpui::svg()
        .path(assets::icon("spinner"))
        .size(px(size))
        .flex_none()
        .text_color(rgb(theme::ACCENT))
        .with_animation(
            id,
            gpui::Animation::new(std::time::Duration::from_millis(900)).repeat(),
            |svg, delta| {
                svg.with_transformation(gpui::Transformation::rotate(gpui::percentage(delta)))
            },
        )
}

pub(crate) fn muted(text: String) -> gpui::Div {
    div()
        .text_size(px(13.))
        .text_color(rgb(theme::MUTED))
        .child(text)
}

/// A line of choices of the export card: its label on the left, its choices.
pub(crate) fn choice_line(label: String, choices: Vec<AnyElement>) -> AnyElement {
    div()
        .flex()
        .items_start()
        .gap(px(18.))
        .child(
            div()
                .w(px(110.))
                .flex_none()
                .pt_1()
                .text_size(px(13.))
                .text_color(rgb(theme::MUTED))
                .child(label),
        )
        .child(div().flex().flex_wrap().gap_2().children(choices))
        .into_any_element()
}

/// An option's line: its label on the left (none for a tick box), its widget, its help under it; dimmed when unavailable.
pub(crate) fn row(
    label: Option<String>,
    widget: AnyElement,
    help: &str,
    available: bool,
) -> AnyElement {
    div()
        .flex()
        .items_start()
        .gap(px(18.))
        .py(px(8.))
        .border_t_1()
        .border_color(rgb(0xeef0ed))
        .when(!available, |d| d.opacity(0.45))
        .child(
            div()
                .w(px(210.))
                .flex_none()
                .pt(px(6.))
                .text_size(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .children(label),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_1()
                .child(widget)
                .when(!help.is_empty(), |d| {
                    d.child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(17.))
                            .text_color(rgb(theme::MUTED))
                            .child(help.to_owned()),
                    )
                }),
        )
        .into_any_element()
}

/// A tick box with its label.
pub(crate) fn check(id: String, label: String, on: bool) -> gpui::Stateful<gpui::Div> {
    let selector = id.clone();
    div()
        .id(gpui::ElementId::Name(id.into()))
        .debug_selector(move || selector.clone())
        .role(Role::CheckBox)
        .aria_label(label.clone())
        .flex()
        .items_center()
        .gap_2p5()
        .text_size(px(14.))
        .cursor_pointer()
        .child(
            div()
                .size(px(16.))
                .flex_none()
                .rounded(px(4.))
                .border_1()
                .border_color(rgb(if on { theme::ACCENT } else { 0xb8bfbb }))
                .bg(rgb(if on { theme::ACCENT } else { theme::PANEL }))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(11.))
                .text_color(rgb(theme::PANEL))
                .when(on, |d| d.child("✓")),
        )
        .child(label)
}
