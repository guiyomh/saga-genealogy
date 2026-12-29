//! The parts a page of fields is drawn with: rows, fields, suggestions, cards.

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Role, SharedString, StatefulInteractiveElement, Styled, Window, div, px, rgb,
    svg,
};
use gpui_component::input::{Input, InputState};

use crate::i18n::tr;
use crate::ui::text::text_action;
use crate::ui::{colors, fonts, theme};

/// The width of the labels before the fields.
const LABEL_WIDTH: f32 = 104.;

/// The width under which the list of the parts leaves its place to the form.
pub(crate) const NARROW: f32 = 1000.;

/// "Private", chosen: brown.
pub(crate) const PRIVATE: u32 = 0x8a3a12;
pub(crate) const PRIVATE_TINT: u32 = 0xf7e6dc;

pub(crate) fn icon(name: &str, size: f32, color: u32) -> impl IntoElement {
    svg()
        .path(crate::ui::assets::icon(name))
        .size(px(size))
        .flex_none()
        .text_color(rgb(color))
}

/// A line of the form: its label, then its field.
pub(crate) fn row(label: String, field: impl IntoElement) -> gpui::Div {
    div()
        .flex()
        .items_start()
        .gap(px(14.))
        .child(
            div()
                .w(px(LABEL_WIDTH))
                .flex_none()
                .pt(px(7.))
                .text_size(px(13.))
                .text_right()
                .text_color(rgb(colors::MUTED_2))
                .child(label),
        )
        .child(div().flex_1().min_w_0().child(field))
}

pub(crate) fn hint(text: String) -> gpui::Div {
    div()
        .text_size(px(13.))
        .text_color(rgb(colors::MUTED_2))
        .child(text)
}

pub(crate) fn column() -> gpui::Div {
    div().flex().flex_col().gap_2()
}

pub(crate) fn wrap() -> gpui::Div {
    div().flex().flex_wrap().items_center().gap_2()
}

/// A field of a given width, which shrinks with the page.
pub(crate) fn field(state: &Entity<InputState>, width: f32) -> gpui::Div {
    div().w(px(width)).max_w_full().child(Input::new(state))
}

/// A small label, then its field: "usual [Henri]".
pub(crate) fn small_field(label: String, state: &Entity<InputState>, width: f32) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(hint(label))
        .child(field(state, width))
}

/// A link-like button that changes the page.
pub(crate) fn action<P: 'static>(
    id: String,
    text: String,
    cx: &mut Context<P>,
    act: impl Fn(&mut P, &mut Window, &mut Context<P>) + 'static,
) -> gpui::Stateful<gpui::Div> {
    text_action(
        id,
        text,
        Box::new(cx.listener(move |this, _: &ClickEvent, window, cx| act(this, window, cx))),
    )
}

pub(crate) fn will_be_created(name: &str) -> String {
    tr("“%s” is not in the tree: it will be created when you save.").replace("%s", name)
}

/// The title of a part that folds: grey while there is nothing in it, with what it holds on its line when it is folded.
pub(crate) fn folded_title(
    title: String,
    lit: bool,
    summary: Option<String>,
    actions: Vec<AnyElement>,
) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(px(14.))
        .min_h(px(32.))
        .child(
            div()
                .flex_none()
                .font_family(fonts::TITLE)
                .text_size(px(19.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(if lit { theme::ACCENT } else { colors::MUTED_2 }))
                .child(title),
        )
        .children(summary.map(|text| hint(text).min_w_0().truncate()))
        .child(div().flex_1().min_w(px(12.)).h(px(1.)).bg(rgb(theme::LINE)))
        .children(actions)
}

pub(crate) fn suggestion_list() -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .p_1()
        .rounded_md()
        .border_1()
        .border_color(rgb(theme::LINE))
}

pub(crate) fn suggestion(id: String, text: String) -> gpui::Stateful<gpui::Div> {
    let selector = id.clone();
    div()
        .id(SharedString::from(id))
        .debug_selector(move || selector.clone())
        .role(Role::ListItem)
        .aria_label(text.clone())
        .px_2()
        .py_1()
        .rounded_md()
        .text_size(px(13.))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(theme::HOVER)))
        .child(text)
}

/// The width a source keeps for its title: its actions go under it before they take more.
const SOURCE_TITLE_MIN: f32 = 180.;

/// A source of the event: its title, under it the place in the source, and its actions, beside them or on the next line when the card is narrow.
pub(crate) fn source_card(title: String, under: String, actions: Vec<AnyElement>) -> gpui::Div {
    let selector = format!("source-title-{title}");
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x_3()
        .gap_y_1()
        .px_3()
        .py_2()
        .rounded(px(8.))
        .bg(rgb(0xeaf3f1))
        .child(
            div()
                .flex_1()
                .min_w(px(SOURCE_TITLE_MIN))
                .flex()
                .items_center()
                .gap_3()
                .child(icon("source", 18., theme::ACCENT))
                .child(
                    div()
                        .debug_selector(move || selector.clone())
                        .flex_1()
                        .min_w_0()
                        .text_size(px(14.))
                        .child(div().font_weight(FontWeight::MEDIUM).child(title))
                        .when(!under.is_empty(), |d| d.child(hint(under))),
                ),
        )
        .child(
            div()
                .max_w_full()
                .ml_auto()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_end()
                .gap_x_3()
                .gap_y_1()
                .children(actions),
        )
}

pub(crate) fn open_link(id: String, url: &str) -> impl IntoElement {
    let url = url.to_owned();
    text_action(
        id,
        tr("Open the record ↗"),
        Box::new(move |_, _, cx: &mut App| cx.open_url(&url)),
    )
}

pub(crate) fn presence(name: String, role: String) -> gpui::Div {
    wrap()
        .child(div().text_size(px(14.)).child(name))
        .child(hint(role).flex_1())
}
