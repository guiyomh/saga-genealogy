//! What the panels draw: rows, hints, headings, check boxes, choices.

use gpui::prelude::*;
use gpui::{Context, Entity, FontWeight, Role, div, px, rgb};
use gpui_component::input::{Input, InputState};

use crate::i18n::tr;
use crate::ui::form::chip;
use crate::ui::{fonts, theme};

/// A row: the label on the left, the setting on the right, as D9 draws it.
pub(crate) fn row(label: String, body: impl IntoElement) -> impl IntoElement {
    div()
        .flex()
        .items_start()
        .gap(px(18.))
        .py(px(14.))
        .border_b_1()
        .border_color(rgb(0xeef0ed))
        .child(
            div()
                .w(px(210.))
                .flex_none()
                .pt(px(5.))
                .text_size(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_2()
                .child(body),
        )
}

pub(crate) fn hint(text: String) -> impl IntoElement {
    div()
        .text_size(px(12.))
        .line_height(px(18.))
        .text_color(rgb(theme::MUTED))
        .child(text)
}

pub(crate) fn heading(text: String) -> impl IntoElement {
    div()
        .font_family(fonts::TITLE)
        .text_size(px(22.))
        .font_weight(FontWeight::SEMIBOLD)
        .mb_1p5()
        .child(text)
}

/// A checkbox line.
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
        // A long label wraps instead of leaving the panel.
        .child(div().flex_1().min_w_0().child(label))
}

/// A row of choices, the current one marked.
pub(crate) fn choices<T: 'static>(
    id: &'static str,
    items: Vec<(String, bool)>,
    cx: &mut Context<T>,
    on_pick: impl Fn(&mut T, usize, &mut Context<T>) + Clone + 'static,
) -> impl IntoElement {
    let mut line = div().flex().flex_wrap().gap_2();
    for (i, (text, on)) in items.into_iter().enumerate() {
        let on_pick = on_pick.clone();
        line = line.child(
            chip(format!("{id}-{i}"), text, on)
                .debug_selector(move || format!("{id}-{i}"))
                .on_click(cx.listener(move |this, _, _, cx| on_pick(this, i, cx))),
        );
    }
    line
}

pub(crate) fn input_row(
    label: &str,
    state: Option<&Entity<InputState>>,
    width: f32,
) -> impl IntoElement {
    row(
        tr(label),
        div().w(px(width)).children(state.map(Input::new)),
    )
}
