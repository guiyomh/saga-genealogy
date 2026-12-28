//! The check box.

use gpui::{Role, SharedString, div, prelude::*, px, rgb};

use crate::ui::theme;

/// A check box with its label.
pub(crate) fn checkbox(
    id: impl Into<SharedString>,
    text: String,
    on: bool,
) -> gpui::Stateful<gpui::Div> {
    let id = id.into();
    let selector = id.to_string();
    div()
        .id(gpui::ElementId::Name(id))
        .debug_selector(move || selector.clone())
        .role(Role::CheckBox)
        .aria_label(text.clone())
        .flex()
        .items_center()
        .gap_2()
        .text_size(px(14.))
        .cursor_pointer()
        .child(
            div()
                .size(px(16.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.))
                .border_1()
                .border_color(rgb(if on { theme::ACCENT } else { 0xb9c2bd }))
                .when(on, |d| {
                    d.bg(rgb(theme::ACCENT))
                        .text_color(rgb(theme::PANEL))
                        .text_size(px(11.))
                        .child("✓")
                }),
        )
        .when(!text.is_empty(), |d| d.child(text))
}
