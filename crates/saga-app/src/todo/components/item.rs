//! A record to find or to finish, or a task: its dot, its words and its actions.

use gpui::{FontWeight, Role, SharedString, Stateful, div, prelude::*, px, rgb};

use crate::i18n::tr;
use crate::todo::model::{Dot, Item, Status};
use crate::ui::checkbox::checkbox;
use crate::ui::click::Navigate;
use crate::ui::text::text_action;
use crate::ui::{colors, theme};

/// The dot of what the tree has nothing about.
const ABSENT: u32 = 0xb9c0bb;
const AMBER_TINT: u32 = 0xfdf1d8;
const AMBER_TEXT: u32 = 0x6b4708;

/// What the user can do about an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Do {
    /// Look for the record on other sites.
    Search,
    /// Write where they have looked, or change the task.
    Note,
    /// Reach the next level.
    Step,
    /// Do without the next level.
    Skip,
    Delete,
    /// The task is done, or is not.
    Done,
}

fn dot_color(dot: Dot) -> u32 {
    match dot {
        Dot::Absent => ABSENT,
        Dot::Unsourced => colors::NONE,
        Dot::Sourced | Dot::Task => colors::PARTIAL,
    }
}

/// A count in amber: what is left to do.
pub(crate) fn count_badge(text: String) -> gpui::Div {
    div()
        .flex_none()
        .px_2()
        .rounded_full()
        .bg(rgb(AMBER_TINT))
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(AMBER_TEXT))
        .child(text)
}

/// A button of a line, as wide as its neighbours in the column.
fn line_button(
    id: String,
    text: String,
    (fill, ink): (u32, u32),
    on_click: Navigate,
) -> Stateful<gpui::Div> {
    let selector = id.clone();
    div()
        .id(SharedString::from(id))
        .debug_selector(move || selector.clone())
        .role(Role::Button)
        .aria_label(text.clone())
        .flex_none()
        .min_w(px(112.))
        .px_3()
        .py_1p5()
        .rounded(px(9.))
        .border_1()
        .border_color(rgb(0xd5dadf))
        .bg(rgb(fill))
        .text_center()
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(ink))
        .cursor_pointer()
        .hover(|d| d.border_color(rgb(theme::ACCENT)))
        .on_click(on_click)
        .child(text)
}

/// What a record is, and what is known of it.
pub(crate) fn item_text(
    title: String,
    known: String,
    last: Option<String>,
    dot: Option<Dot>,
) -> gpui::Div {
    let small = |text: String| {
        div()
            .text_size(px(13.))
            .text_color(rgb(colors::MUTED_2))
            .child(text)
    };
    div()
        .min_w_0()
        .flex()
        .gap_2()
        .children(dot.map(|dot| {
            div()
                .mt(px(6.))
                .size(px(10.))
                .flex_none()
                .map(|d| match dot {
                    // A task is a square, a record is a disc.
                    Dot::Task => d
                        .rounded(px(3.))
                        .border_2()
                        .border_color(rgb(dot_color(dot))),
                    _ => d.rounded_full().bg(rgb(dot_color(dot))),
                })
        }))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_size(px(14.))
                        .line_height(px(22.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::INK))
                        .child(title),
                )
                .when(!known.is_empty(), |d| d.child(small(known)))
                .children(last.map(small)),
        )
}

/// The actions of an item, at the right of its line; `on` gives what a click does, `None` for what is not possible here.
pub(crate) fn item_actions(
    key: &str,
    item: &Item,
    on: &dyn Fn(Do) -> Option<Navigate>,
) -> gpui::Div {
    let link = |what: Do, name: &str, text: String| {
        on(what).map(|click| text_action(format!("{key}-{name}"), text, click))
    };
    let mut line = div()
        .flex_none()
        .flex()
        .items_center()
        .justify_end()
        .gap_3();
    if let Some(step) = &item.step {
        return line
            .children(link(Do::Skip, "skip", tr("Not needed")))
            .children(on(Do::Step).map(|click| {
                line_button(
                    format!("{key}-step"),
                    step.label(),
                    (theme::PANEL, theme::INK),
                    click,
                )
            }));
    }
    if item.searchable {
        line = line.children(link(
            Do::Search,
            "search",
            format!("{} ›", tr("Search for it")),
        ));
    }
    let task = item.is_task();
    if task {
        line = line.children(link(Do::Delete, "delete", tr("Delete")));
    }
    let fill = match item.status {
        Status::Nothing | Status::Done => (theme::PANEL, theme::INK),
        Status::Notes(_) => (AMBER_TINT, AMBER_TEXT),
        Status::NotFound => (0xeceeec, theme::INK),
        Status::Found => (theme::ACCENT_TINT, colors::CHIP_TEXT),
    };
    let text = match item.status {
        Status::Nothing | Status::Done if task => tr("Modify"),
        status => status.label(),
    };
    line.children(on(Do::Note).map(|click| line_button(format!("{key}-note"), text, fill, click)))
        .children(on(Do::Done).filter(|_| task).map(|click| {
            checkbox(
                format!("{key}-done"),
                tr("Done"),
                item.status == Status::Done,
            )
            .on_click(click)
        }))
}
