//! What the forms draw: buttons, labels, chips, text fields, the band of an error.

use gpui::prelude::*;
use gpui::{Context, Entity, FontWeight, Role, SharedString, Stateful, Window, div, px, rgb};
use gpui_component::input::{InputEvent, InputState};

use crate::i18n::gramps;
use crate::ui::theme;

/// A chip of a row of choices.
pub fn chip(id: impl Into<SharedString>, label: String, on: bool) -> Stateful<gpui::Div> {
    div()
        .id(gpui::ElementId::Name(id.into()))
        .role(Role::RadioButton)
        .aria_label(label.clone())
        .px_3()
        .py_1()
        .rounded_full()
        .border_1()
        .text_size(px(13.))
        .cursor_pointer()
        .when(on, |d| {
            d.bg(rgb(theme::ACCENT_TINT))
                .border_color(rgb(theme::ACCENT))
                .text_color(rgb(theme::ACCENT))
                .font_weight(FontWeight::SEMIBOLD)
        })
        .when(!on, |d| {
            d.border_color(rgb(theme::LINE))
                .text_color(rgb(theme::INK))
                .hover(|d| d.bg(rgb(theme::HOVER)))
        })
        .child(label)
}

/// A field's label.
pub fn label(text: String) -> impl IntoElement {
    div()
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme::MUTED))
        .child(text.to_uppercase())
}

/// A button of the footer or a list.
pub fn button(id: impl Into<SharedString>, text: String, primary: bool) -> Stateful<gpui::Div> {
    let id: SharedString = id.into();
    div()
        .id(id.clone())
        .debug_selector(move || id.to_string())
        .role(Role::Button)
        .aria_label(text.clone())
        .px_4()
        .py_2()
        .rounded_md()
        .text_sm()
        .cursor_pointer()
        .when(primary, |d| {
            d.bg(rgb(theme::ACCENT)).text_color(rgb(theme::PANEL))
        })
        .when(!primary, |d| {
            d.border_1()
                .border_color(rgb(theme::LINE))
                .text_color(rgb(theme::INK))
                .hover(|d| d.bg(rgb(theme::HOVER)))
        })
        .child(text)
}

/// A small button: the header of a list, the actions of a card.
pub(crate) fn small_button(id: impl Into<SharedString>, text: String) -> Stateful<gpui::Div> {
    let id = id.into();
    let selector = id.to_string();
    div()
        .id(gpui::ElementId::Name(id))
        .debug_selector(move || selector.clone())
        .role(Role::Button)
        .aria_label(text.clone())
        .px_3()
        .py_1()
        .rounded(px(8.))
        .border_1()
        .border_color(rgb(theme::LINE))
        .text_size(px(13.))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(theme::HOVER)))
        .child(text)
}

/// A small link-like button.
pub fn link(id: impl Into<SharedString>, text: String) -> Stateful<gpui::Div> {
    let id = id.into();
    let selector = id.to_string();
    div()
        .id(gpui::ElementId::Name(id))
        .debug_selector(move || selector)
        .role(Role::Button)
        .aria_label(text.clone())
        .text_size(px(13.))
        .text_color(rgb(theme::ACCENT))
        .cursor_pointer()
        .hover(|d| d.underline())
        .child(text)
}

/// The refusal of the last save, as Gramps' `ErrorDialog`, at the top of the editor.
pub fn error_banner(error: &Option<(String, String)>) -> Option<impl IntoElement> {
    error.as_ref().map(|(title, text)| {
        div()
            .id("editor-error")
            .role(Role::Alert)
            .aria_label(format!("{title}. {text}"))
            .p_3()
            .rounded_md()
            .bg(rgb(0xfbeaea))
            .text_color(rgb(0x8a1f1f))
            .text_sm()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(title.clone()))
            .child(text.clone())
    })
}

/// A text field, notifying its editor of each change.
pub fn text_input<T: 'static>(
    window: &mut Window,
    cx: &mut Context<T>,
    value: &str,
    placeholder: String,
) -> Entity<InputState> {
    let state = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(placeholder)
            .default_value(value.to_owned())
    });
    cx.subscribe(&state, |_, _, event: &InputEvent, cx| {
        if let InputEvent::Change = event {
            cx.notify();
        }
    })
    .detach();
    state
}

/// The text of a field.
pub fn value(state: &Entity<InputState>, cx: &gpui::App) -> String {
    state.read(cx).value().to_string()
}

/// The two columns of the editors D17 to D22: the main fields on the left, the sections on the right.
pub fn two_columns(left: gpui::AnyElement, right: gpui::AnyElement) -> gpui::AnyElement {
    div()
        .flex()
        .gap_6()
        .items_start()
        // `min_w_0`: a wide left column (the family's children table) scrolls instead of pushing the right one out of the editor.
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_3()
                .child(left),
        )
        .child(
            div()
                .w(px(330.))
                .flex_none()
                .flex()
                .flex_col()
                .gap_3()
                .p_3()
                .rounded(px(12.))
                .bg(rgb(theme::BG))
                .child(right),
        )
        .into_any_element()
}

/// The "Private" toggle of the header (`PrivacyButton`).
pub fn private_chip(on: bool) -> Stateful<gpui::Div> {
    chip("editor-private", gramps("Private"), on).role(Role::CheckBox)
}
