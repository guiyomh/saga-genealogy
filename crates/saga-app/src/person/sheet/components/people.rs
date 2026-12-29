//! A person or a family named on a page: links and cards.

use gpui::{FontWeight, Role, SharedString, div, prelude::*, px, rgb};
use gpui_component::tooltip::Tooltip;
use saga_model::baseobj::Handle;
use saga_model::person::Person;

use crate::i18n::tr;
use crate::person::card::PersonCard;
use crate::records::lines::EventLine;
use crate::ui::click::Navigate;
use crate::ui::selectable::{selectable, unless_selecting};
use crate::ui::{colors, theme};

/// A link to a person: their name, in the accent colour, which can be selected too.
pub(crate) fn person_link(
    id: SharedString,
    card: &PersonCard,
    nav: &dyn Fn(Handle) -> Navigate,
) -> impl IntoElement {
    div()
        .id(id)
        .role(Role::Link)
        .aria_label(card.name.clone())
        .text_color(rgb(theme::ACCENT))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(|d| d.underline())
        .on_click(unless_selecting(nav(card.handle.clone())))
        .child(selectable("name", card.name.clone()).cursor_pointer())
}

/// A link to a person with the mark of their gender before it and their years after it.
pub(crate) fn person_row(
    id: SharedString,
    card: &PersonCard,
    nav: &dyn Fn(Handle) -> Navigate,
) -> gpui::Div {
    let square = card.gender == Person::MALE;
    let selector = id.to_string();
    div()
        .flex()
        .items_start()
        .gap_2()
        .text_size(px(14.))
        .line_height(px(20.))
        .child(
            div()
                .mt(px(6.))
                .size(px(8.))
                .flex_none()
                .rounded(px(if square { 1.5 } else { 4. }))
                .bg(rgb(theme::gender_color(card.gender))),
        )
        .child(
            div()
                .min_w_0()
                .flex()
                .flex_wrap()
                .gap_x_1p5()
                .child(
                    div()
                        .debug_selector(move || selector.clone())
                        .min_w_0()
                        .max_w_full()
                        .child(person_link(id, card, nav)),
                )
                .child(
                    div()
                        .id("years")
                        .text_color(rgb(colors::MUTED_2))
                        .when_some(card.dates.clone(), |d, dates| {
                            d.tooltip(move |window, cx| {
                                Tooltip::new(dates.clone()).build(window, cx)
                            })
                        })
                        .child(card.years.clone()),
                ),
        )
}

/// A person card: a coloured edge for the gender, the name and the years.
pub(crate) fn person_card(
    id: SharedString,
    card: &PersonCard,
    top_edge: bool,
    nav: &dyn Fn(Handle) -> Navigate,
) -> impl IntoElement {
    let edge = rgb(theme::gender_color(card.gender));
    div()
        .id(id)
        .role(Role::Link)
        .aria_label(format!("{} {}", card.name, card.years))
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .px_3()
        .py_1p5()
        .rounded(px(9.))
        .bg(rgb(colors::SUBTLE))
        .when(top_edge, |d| d.border_t_3().border_color(edge))
        .when(!top_edge, |d| d.border_l_3().border_color(edge))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(theme::HOVER)))
        .on_click(nav(card.handle.clone()))
        .when_some(card.dates.clone(), |d, dates| {
            d.tooltip(move |window, cx| Tooltip::new(dates.clone()).build(window, cx))
        })
        .child(
            div()
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::INK))
                .child(card.name.clone()),
        )
        .child(
            div()
                .text_size(px(12.))
                .text_color(rgb(colors::MUTED_2))
                .child(card.years.clone()),
        )
}

/// A link to the family view of a family.
pub(crate) fn family_link(
    id: SharedString,
    handle: &Handle,
    family_nav: &dyn Fn(Handle) -> Navigate,
) -> impl IntoElement {
    div()
        .id(id)
        .role(Role::Link)
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(theme::ACCENT))
        .cursor_pointer()
        .hover(|d| d.underline())
        .on_click(family_nav(handle.clone()))
        .child(tr("Family view ›"))
}

pub(crate) fn participants_line(
    event: &EventLine,
    key: &str,
    nav: &dyn Fn(Handle) -> Navigate,
) -> Option<impl IntoElement> {
    if event.participants.is_empty() {
        return None;
    }
    let mut line = div()
        .flex()
        .flex_wrap()
        .gap_x_1()
        .text_size(px(13.))
        .text_color(rgb(colors::TEXT_2))
        .child(tr("With:"));
    for (i, (card, role)) in event.participants.iter().enumerate() {
        line = line
            .child(person_link(
                SharedString::from(format!("{key}-p{i}")),
                card,
                nav,
            ))
            .child(
                div()
                    .text_color(rgb(colors::MUTED_2))
                    .child(format!("({role})")),
            );
    }
    Some(line)
}
