//! The dialog an editor is drawn in, and what an editor tells the window.

use gpui::prelude::*;
use gpui::{Context, Entity, EventEmitter, FontWeight, KeyDownEvent, Role, div, px, rgb};
use gpui_component::input::{Input, InputState};

use crate::i18n::tr;
use crate::records::editor::sections::private_chip;
use crate::ui::form::button;
use crate::ui::theme;

/// What an editor asks of the workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorEvent {
    /// Save; with `another`, open a new editor of the same kind after.
    Save { another: bool },
    /// Close and forget the changes.
    Cancel,
    /// Close and keep the changes as a draft.
    Dismiss,
}

/// The dialog around an editor: title line, body, footer with Cancel, Save and add another (when given) and Save. Escape keeps the draft and closes; ⌘↵ (Ctrl+Enter) saves.
pub fn frame<T: EventEmitter<EditorEvent>>(
    title: String,
    header_extra: gpui::AnyElement,
    body: gpui::AnyElement,
    another: bool,
    cx: &mut Context<T>,
) -> impl IntoElement {
    let body = div()
        .id("editor-body")
        .flex_1()
        .overflow_y_scroll()
        .px_6()
        .py_4()
        .child(body)
        .into_any_element();
    let footer = footer(another, cx);
    dialog_frame(title, header_extra, body, Some(footer), false, cx)
}

/// The frame of an editor that takes most of the window, whose `body` fills the height between the header and the footer and scrolls by itself: the media editor, with its image. Without `actions`, the body has its own.
pub fn wide_frame<T: EventEmitter<EditorEvent>>(
    title: String,
    header_extra: gpui::AnyElement,
    body: gpui::AnyElement,
    actions: bool,
    cx: &mut Context<T>,
) -> impl IntoElement {
    let body = div().flex_1().min_h_0().child(body).into_any_element();
    let footer = actions.then(|| footer(false, cx));
    dialog_frame(title, header_extra, body, footer, true, cx)
}

/// Save, Cancel and, with `another`, "Save and add another".
pub(crate) fn footer<T: EventEmitter<EditorEvent>>(
    another: bool,
    cx: &mut Context<T>,
) -> gpui::AnyElement {
    div()
        .flex()
        .items_center()
        .gap_2()
        .px_6()
        .py_3()
        .border_t_1()
        .border_color(rgb(theme::LINE))
        .child(
            div()
                .flex_1()
                .text_size(px(12.))
                .text_color(rgb(theme::MUTED))
                .child(format!("{} · ⌘↵", tr("Draft kept in memory"))),
        )
        .child(
            button("editor-cancel", tr("Cancel"), false)
                .on_click(cx.listener(|_, _, _, cx| cx.emit(EditorEvent::Cancel))),
        )
        .when(another, |d| {
            d.child(
                button("editor-save-another", tr("Save and add another"), false).on_click(
                    cx.listener(|_, _, _, cx| cx.emit(EditorEvent::Save { another: true })),
                ),
            )
        })
        .child(
            button("editor-save", tr("Save"), true)
                .on_click(cx.listener(|_, _, _, cx| cx.emit(EditorEvent::Save { another: false }))),
        )
        .into_any_element()
}

fn dialog_frame<T: EventEmitter<EditorEvent>>(
    title: String,
    header_extra: gpui::AnyElement,
    body: gpui::AnyElement,
    footer: Option<gpui::AnyElement>,
    wide: bool,
    cx: &mut Context<T>,
) -> impl IntoElement {
    div()
        .id("editor-scrim")
        .absolute()
        .inset_0()
        // The editor is modal: a click on it, or beside it, must not reach the view under it.
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .bg(gpui::rgba(0x1d252166))
        .child(
            div()
                .id("editor")
                .debug_selector(|| "editor".to_owned())
                .role(Role::Dialog)
                .aria_label(title.clone())
                // The editor follows the window: wider and taller as the window grows, within bounds.
                .min_w(px(720.))
                .map(|d| {
                    if wide {
                        d.w(gpui::relative(0.96))
                            .h(gpui::relative(0.95))
                            .overflow_hidden()
                    } else {
                        d.w(gpui::relative(0.9))
                            .max_w(px(1240.))
                            .max_h(gpui::relative(0.92))
                    }
                })
                .flex()
                .flex_col()
                .rounded(px(14.))
                .bg(rgb(theme::PANEL))
                .shadow_lg()
                .on_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                    let keys = &event.keystroke;
                    if keys.key == "escape" {
                        cx.emit(EditorEvent::Dismiss);
                    } else if keys.key == "enter"
                        && (keys.modifiers.platform || keys.modifiers.control)
                    {
                        cx.emit(EditorEvent::Save { another: false });
                    }
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .px_6()
                        .py_4()
                        .border_b_1()
                        .border_color(rgb(theme::LINE))
                        .child(
                            div()
                                .flex_1()
                                .font_family(crate::ui::fonts::TITLE)
                                .text_xl()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(theme::INK))
                                .child(title),
                        )
                        .child(header_extra),
                )
                .child(body)
                .children(footer),
        )
}

/// The header of the editors D17 to D22: the Private toggle and the Gramps ID.
pub fn header<T: 'static>(
    private: bool,
    saga_id: &Entity<InputState>,
    toggle: impl Fn(&mut T) + 'static,
    cx: &mut Context<T>,
) -> gpui::AnyElement {
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(
            private_chip(private).on_click(cx.listener(move |this, _, _, cx| {
                toggle(this);
                cx.notify();
            })),
        )
        .child(div().w(px(110.)).child(Input::new(saga_id)))
        .into_any_element()
}
