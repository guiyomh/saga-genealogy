//! The parts the screens of the tools are drawn with: cards, titles, banners, small buttons, the header of a table.

use gpui::prelude::*;
use gpui::{FontWeight, Role, SharedString, div, px, rgb};
use saga_calc::tool::check::Checked;

use crate::i18n::tr;
use crate::tools::repair;
pub(crate) use crate::ui::form::small_button as small;
use crate::ui::text::muted;
use crate::ui::{fonts, theme};

/// The colour of what the user should look at.
pub(crate) const WARNING: u32 = 0x9a3412;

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

/// A banner: orange for a warning, green for a note.
pub(crate) fn banner(warning: bool, title: Option<String>, text: String) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .p_3()
        .rounded(px(12.))
        .text_size(px(14.))
        .bg(rgb(if warning { 0xfbefdf } else { 0xeef6f4 }))
        .when_some(title, |d, t| {
            d.child(div().font_weight(FontWeight::SEMIBOLD).child(t))
        })
        .child(text)
}

/// The title of a card.
pub(crate) fn card_title(text: String) -> gpui::Div {
    div()
        .font_family(fonts::TITLE)
        .text_size(px(20.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

/// The title of a part of a card.
pub(crate) fn group_title(text: String) -> gpui::Div {
    div()
        .font_family(fonts::TITLE)
        .text_size(px(15.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

pub(crate) fn sentence(text: String) -> gpui::Div {
    div()
        .text_size(px(14.))
        .text_color(rgb(theme::MUTED))
        .child(text)
}

/// A row of a list in a card.
pub(crate) fn row() -> gpui::Div {
    div()
        .flex()
        .gap_3()
        .items_center()
        .py_2()
        .border_t_1()
        .border_color(rgb(0xeef0ed))
}

/// The verifications in their groups: what is done about a problem, or that there was none.
pub(crate) fn render_verifications(checked: Option<&Checked>) -> gpui::Stateful<gpui::Div> {
    let mut list = card("check-list");
    if checked.is_none() {
        list = list.child(
            div()
                .flex()
                .gap_3()
                .child(div().flex_1().child(muted(
                    tr("%d verifications").replace("%d", &repair::count().to_string()),
                )))
                .child(div().w(px(360.)).child(muted(tr("If a problem is found")))),
        );
    }
    for (group, lines) in repair::groups(false) {
        list = list.child(
            div()
                .flex()
                .flex_col()
                .child(div().pb_1().child(group_title(group)))
                .children(
                    lines
                        .into_iter()
                        .map(|line| verification_row(line, checked.is_some())),
                ),
        );
    }
    list
}

pub(crate) fn verification_row(line: repair::Line, verified: bool) -> gpui::Div {
    row()
        .child(
            div()
                .w(px(16.))
                .flex_none()
                .text_size(px(13.))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(if verified {
                    theme::ACCENT
                } else {
                    theme::MUTED
                }))
                .child(if verified { "✓" } else { "·" }),
        )
        .child(div().flex_1().min_w_0().text_size(px(14.)).child(line.name))
        .child(
            div()
                .w(px(if verified { 160. } else { 360. }))
                .child(muted(if verified {
                    tr("Nothing to correct")
                } else {
                    line.remedy
                })),
        )
}

/// The header cells of a table, with their widths as fractions.
pub(crate) fn header(columns: &[(String, f32)]) -> gpui::Div {
    let mut row = div()
        .flex()
        .px_3()
        .py_2()
        .border_b_1()
        .border_color(rgb(theme::LINE))
        .bg(rgb(0xfbfbf9))
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme::MUTED));
    for (text, width) in columns {
        row = row.child(div().w(gpui::relative(*width)).child(text.to_uppercase()));
    }
    row
}

pub(crate) fn id_text(text: String) -> gpui::Div {
    div()
        .text_size(px(12.))
        .text_color(rgb(theme::MUTED))
        .child(text)
}

/// One of the answers to a question, with what is said under it, and what the user should look at.
pub(crate) fn radio(
    id: impl Into<SharedString>,
    text: String,
    under: Vec<String>,
    warning: String,
    on: bool,
) -> gpui::Stateful<gpui::Div> {
    let id = id.into();
    let selector = id.to_string();
    let ring = if on { theme::ACCENT } else { 0xb9c2bd };
    let said = |text: &&String| !text.is_empty();
    let all: Vec<&str> = std::iter::once(&text)
        .chain(&under)
        .chain([&warning])
        .filter(said)
        .map(String::as_str)
        .collect();
    let label = all.join(". ");
    div()
        .id(gpui::ElementId::Name(id))
        .debug_selector(move || selector.clone())
        .role(Role::RadioButton)
        .aria_selected(on)
        .aria_label(label)
        .flex()
        .items_start()
        .gap_3()
        .max_w_full()
        .cursor_pointer()
        .child(
            div()
                .mt(px(2.))
                .size(px(18.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .border_1()
                .border_color(rgb(ring))
                .when(on, |d| {
                    d.child(div().size(px(9.)).rounded_full().bg(rgb(theme::ACCENT)))
                }),
        )
        .child(
            div()
                .min_w_0()
                .child(div().text_size(px(15.)).child(text))
                .children(under.into_iter().filter(|text| !text.is_empty()).map(muted))
                .when(!warning.is_empty(), |d| {
                    d.child(muted(warning).text_color(rgb(WARNING)))
                }),
        )
}
