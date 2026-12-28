//! The locked tree question (D28): `DbManager.__ask_to_break_lock` of gramps/gui/dbman.py, as a dialog in the window.
//!
//! Gramps asks "Break the lock on the '%s' database?" with its message, and the buttons Cancel and "Break lock"; Cancel is the default. Saga asks it when a locked tree is opened (Gramps asks it in its Family Trees manager, which Saga does not have) and shows under the message who holds the lock and since when, as `find_locker_name` of gramps/cli/clidbman.py reads the lock that `write_lock_file` (gramps/gen/db/utils.py) wrote, and the tree's file. Breaking the lock opens the tree (`__really_break_lock`, then Load). The dialog frame here is also the frame of the failed import (D29), the tree's information and About (D31).

use std::path::{Path, PathBuf};

use gpui::{AnyElement, App, ClickEvent, FontWeight, Role, Window, div, prelude::*, px, rgb};

use crate::i18n::tr;
use crate::session::{self, LockHolder};
use crate::ui::{fonts, theme};

/// What a button of a dialog does.
pub type Action = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// The question about a locked tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockQuestion {
    pub path: PathBuf,
    /// The tree's title, as the recent list knows it, else its file name.
    pub name: String,
    /// Who holds the lock; `None` when the lock went away meanwhile.
    pub holder: Option<LockHolder>,
}

impl LockQuestion {
    /// The question about the tree at `path`, with the lock as it is now.
    pub fn new(path: &Path) -> Self {
        LockQuestion {
            path: path.to_owned(),
            name: saga_usecases::tree::tree_title(path),
            holder: session::lock_holder(path),
        }
    }

    /// Gramps' question.
    pub fn title(&self) -> String {
        tr("Break the lock on the '%s' database?").replace("%s", &self.name)
    }

    /// Gramps' message.
    pub fn message(&self) -> String {
        saga_usecases::tree::OpenError::Locked(self.path.clone()).message()
    }

    /// The lines under the message: who holds the lock, since when, the file.
    pub fn details(&self) -> Vec<(String, String)> {
        let mut lines = Vec::new();
        if let Some(holder) = &self.holder {
            lines.push((tr("Locked by"), holder.who()));
            if holder.since.is_some() {
                lines.push((tr("Since"), holder.since_text()));
            }
        }
        lines.push((tr("File"), self.path.display().to_string()));
        lines
    }
}

/// The frame of a dialog drawn over the window: a dimmed backdrop that takes every click (the dialog is modal), and the card. `role` is `Role::Dialog` or `Role::AlertDialog`.
pub fn frame(
    id: &'static str,
    label: String,
    role: Role,
    width: f32,
    body: impl IntoElement,
) -> impl IntoElement {
    div()
        .id("dialog-scrim")
        .absolute()
        .inset_0()
        // Modal: a click on the dialog, or beside it, must not reach the window under it.
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .bg(gpui::rgba(0x16201f6b))
        .child(
            div()
                .id(id)
                .debug_selector(move || id.to_owned())
                .role(role)
                .aria_label(label)
                .occlude()
                .w(px(width))
                .flex()
                .flex_col()
                .gap_4()
                .px(px(30.))
                .pt(px(28.))
                .pb(px(22.))
                .rounded(px(18.))
                .bg(rgb(0xfbfbf9))
                .shadow_lg()
                .child(body),
        )
}

/// The heading of a dialog: an icon in a tinted square, the title and the text under it.
pub fn heading(
    icon: &'static str,
    tint: u32,
    ink: u32,
    title: String,
    text: AnyElement,
) -> AnyElement {
    div()
        .flex()
        .gap_4()
        .items_start()
        .child(
            div()
                .size(px(48.))
                .flex_none()
                .rounded(px(14.))
                .bg(rgb(tint))
                .text_color(rgb(ink))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(22.))
                .child(icon),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .font_family(fonts::TITLE)
                        .text_size(px(20.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::INK))
                        .child(title),
                )
                .child(text),
        )
        .into_any_element()
}

/// A grid of labels and values on a white card.
pub fn details(lines: &[(String, String)]) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(7.))
        .px_4()
        .py_3()
        .rounded(px(12.))
        .border_1()
        .border_color(rgb(theme::LINE))
        .bg(rgb(theme::PANEL))
        .text_size(px(14.))
        .children(lines.iter().map(|(label, value)| {
            div()
                .flex()
                .gap_3()
                .child(
                    div()
                        .w(px(120.))
                        .flex_none()
                        .text_color(rgb(theme::MUTED))
                        .child(label.clone()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(rgb(theme::INK))
                        .child(value.clone()),
                )
        }))
        .into_any_element()
}

/// A button of a dialog: `primary` in the accent, `danger` in red, else plain.
pub fn button(
    id: &'static str,
    text: String,
    primary: bool,
    danger: bool,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .role(Role::Button)
        .aria_label(text.clone())
        .px(px(14.))
        .py_2()
        .rounded(px(10.))
        .text_size(px(14.))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .border_1()
        .when(primary, |d| {
            d.bg(rgb(theme::ACCENT))
                .border_color(rgb(theme::ACCENT))
                .text_color(rgb(theme::PANEL))
        })
        .when(danger, |d| {
            d.bg(rgb(theme::PANEL))
                .border_color(rgb(0xe2b4ae))
                .text_color(rgb(0xa3302a))
                .hover(|d| d.bg(rgb(0xfbeeec)))
        })
        .when(!primary && !danger, |d| {
            d.bg(rgb(theme::PANEL))
                .border_color(rgb(0xd5dadf))
                .text_color(rgb(theme::INK))
                .hover(|d| d.bg(rgb(theme::HOVER)))
        })
        .child(text)
}

/// Draw the question; `cancel` keeps the tree closed, `break_lock` breaks the lock and opens it.
pub fn render(question: &LockQuestion, cancel: Action, break_lock: Action) -> impl IntoElement {
    let text = div()
        .text_size(px(14.))
        .text_color(rgb(0x3d474f))
        .child(question.message())
        .into_any_element();
    let body = div()
        .flex()
        .flex_col()
        .gap_4()
        .child(heading("🔒", 0xfbefdf, 0x8a4a12, question.title(), text))
        .child(details(&question.details()))
        .child(
            div()
                .flex()
                .gap_2p5()
                .items_center()
                .pt_1()
                .child(div().flex_1())
                .child(button("lock-break", tr("Break lock"), false, true).on_click(break_lock))
                // Cancel is the default, as in Gramps' question.
                .child(button("lock-cancel", tr("Cancel"), true, false).on_click(cancel)),
        );
    frame(
        "lock-dialog",
        question.title(),
        Role::AlertDialog,
        580.,
        body,
    )
}
