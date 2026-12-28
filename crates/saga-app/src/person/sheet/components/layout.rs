//! The parts of the page, and the buttons in their titles.

use gpui::{AnyElement, Role, SharedString, Stateful, div, prelude::*, rgb};

use crate::ui::click::Navigate;
use crate::ui::picture::icon;
use crate::ui::text::title_of_size;
use crate::ui::theme;

/// A part of the page.
pub(crate) fn part(
    id: &'static str,
    title: String,
    actions: Vec<AnyElement>,
) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .role(Role::Region)
        .aria_label(title.clone())
        .flex()
        .flex_col()
        .gap_2()
        .child(part_title(title, actions))
}

/// The title of a part of the page, a rule after it, then its actions.
fn part_title(text: String, actions: Vec<AnyElement>) -> gpui::Div {
    title_of_size(text, 20., actions)
}

/// The title of a block of the family: smaller, since it shares the width of the page with another.
pub(crate) fn block_title(text: String, actions: Vec<AnyElement>) -> gpui::Div {
    title_of_size(text, 18., actions)
}

pub(crate) fn edit_button(id: SharedString, label: String, on_click: Navigate) -> impl IntoElement {
    let selector = id.to_string();
    div()
        .id(id)
        .debug_selector(move || selector.clone())
        .role(Role::Button)
        .aria_label(label)
        .flex_none()
        .p_1p5()
        .rounded_md()
        .cursor_pointer()
        .hover(|d| d.bg(rgb(theme::HOVER)))
        .on_click(on_click)
        .child(icon("edit", 14., theme::MUTED))
}
