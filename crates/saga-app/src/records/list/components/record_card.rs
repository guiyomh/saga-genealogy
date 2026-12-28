//! The card of a record that a line of the detail panel leads to.

use gpui::prelude::*;
use gpui::{FontWeight, Role, SharedString, div, px, rgb, svg};

use crate::records::list::model::RecordLink;
use crate::ui::theme;

/// A card drawn, without what a click on it does.
pub(crate) fn record_card(id: String, card: &RecordLink) -> gpui::Stateful<gpui::Div> {
    div()
        .id(SharedString::from(id.clone()))
        .debug_selector(move || id)
        .role(Role::Link)
        .aria_label(format!("{}, {}", card.title, card.note))
        .flex()
        .items_center()
        .gap_3()
        .px_3()
        .py_2()
        .rounded(px(10.))
        .bg(rgb(theme::BG))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(theme::ACCENT_TINT)))
        .child(
            svg()
                .path(crate::ui::assets::icon(card.icon))
                .size(px(18.))
                .flex_none()
                .text_color(rgb(theme::ACCENT)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::INK))
                        .child(card.title.clone()),
                )
                .when(!card.note.is_empty(), |d| {
                    d.child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(theme::MUTED))
                            .child(card.note.clone()),
                    )
                }),
        )
}
