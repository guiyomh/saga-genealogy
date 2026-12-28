//! The drop-down menus of the forms: a button with the value and a chevron, and under it the list of the values with a mark before the chosen one. The date field (`crate::ui::date_input`) draws its menus with them.

use gpui::{
    AnyElement, InteractiveElement, IntoElement, ParentElement, SharedString, Stateful,
    StatefulInteractiveElement, Styled, anchored, deferred, div, px, rgb, svg,
};

use crate::ui::theme;

/// The button of a menu: its value and a chevron.
pub(crate) fn button(id: String, text: String) -> Stateful<gpui::Div> {
    div()
        .id(SharedString::from(id.clone()))
        .debug_selector(move || id.clone())
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .h(px(36.))
        .px_3()
        .rounded_md()
        .border_1()
        .border_color(rgb(theme::LINE))
        .bg(rgb(theme::PANEL))
        .text_size(px(14.))
        .text_color(rgb(theme::INK))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(theme::HOVER)))
        .child(div().truncate().child(text))
        .child(
            svg()
                .path(crate::ui::assets::icon("chevron-down"))
                .size(px(14.))
                .flex_none()
                .text_color(rgb(theme::MUTED)),
        )
}

/// The items of an open menu, with whether each is the chosen one.
pub(crate) fn list(id: String, items: Vec<(bool, AnyElement)>) -> Stateful<gpui::Div> {
    div()
        .id(SharedString::from(id))
        .occlude()
        .min_w(px(180.))
        .max_h(px(400.))
        .overflow_y_scroll()
        .p_1()
        .flex()
        .flex_col()
        .rounded(px(10.))
        .bg(rgb(theme::PANEL))
        .border_1()
        .border_color(rgb(theme::LINE))
        .shadow_lg()
        .children(items.into_iter().map(|(on, item)| {
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .w(px(14.))
                        .text_color(rgb(theme::ACCENT))
                        .child(if on { "✓" } else { "" }),
                )
                .child(item)
        }))
}

/// A list placed under its button, over the rest of the window.
pub(crate) fn under(list: impl IntoElement) -> AnyElement {
    div()
        .absolute()
        .top_full()
        .left_0()
        .child(
            deferred(
                anchored()
                    .anchor(gpui::Anchor::TopLeft)
                    .snap_to_window()
                    .child(div().mt_1().child(list)),
            )
            .with_priority(1),
        )
        .into_any_element()
}

/// An item of a menu.
pub(crate) fn item(id: String, label: String) -> Stateful<gpui::Div> {
    let selector = id.clone();
    div()
        .id(SharedString::from(id))
        .debug_selector(move || selector.clone())
        .flex_1()
        .px_2()
        .py_1()
        .rounded_md()
        .text_size(px(14.))
        .text_color(rgb(theme::INK))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(theme::HOVER)))
        .child(if label.is_empty() {
            "—".to_owned()
        } else {
            label
        })
}
