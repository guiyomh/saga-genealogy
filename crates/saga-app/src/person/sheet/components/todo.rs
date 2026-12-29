//! "To do": the records of the person that are missing or unfinished, and the tasks about them.

use gpui::{FontWeight, Role, Stateful, div, prelude::*, px, rgb};

use crate::i18n::tr;
use crate::todo::components::item::{Do, count_badge, item_actions, item_text};
use crate::todo::model::{Item, PersonTodo};
use crate::ui::click::Navigate;
use crate::ui::picture::icon;
use crate::ui::text::{small_text, text_action};
use crate::ui::{colors, fonts, theme};

/// What the panel receives from the window.
pub struct TodoFrame<'a> {
    pub open: bool,
    pub toggle: Navigate,
    /// What a click on a record does; `None` when the tree cannot be changed and the click would change it.
    pub act: &'a dyn Fn(Do, &Item) -> Option<Navigate>,
    /// "+ Task", when the tree can be changed.
    pub add: Option<Navigate>,
    /// Whether the tasks that are done are shown, and what changes it.
    pub done_shown: bool,
    pub toggle_done: Navigate,
}

/// The panel, folded or not. Nothing when there is nothing to do and nothing can be added.
pub(crate) fn render_todo(todo: &PersonTodo, frame: TodoFrame) -> Option<Stateful<gpui::Div>> {
    let TodoFrame {
        open,
        toggle,
        act,
        add,
        done_shown,
        toggle_done,
    } = frame;
    if todo.items.is_empty() && todo.finished.is_empty() && add.is_none() {
        return None;
    }
    let head = div()
        .flex()
        .items_center()
        .gap_3()
        .child(
            div()
                .id("sheet-todo-toggle")
                .debug_selector(|| "sheet-todo-toggle".to_owned())
                .role(Role::Button)
                .aria_label(tr("To do"))
                .aria_expanded(open)
                .flex_1()
                .flex()
                .items_center()
                .gap_3()
                .py_2p5()
                .cursor_pointer()
                .on_click(toggle)
                .child(icon(
                    if open { "chevron-down" } else { "expand" },
                    14.,
                    theme::ACCENT,
                ))
                .child(
                    div()
                        .font_family(fonts::TITLE)
                        .text_size(px(20.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::ACCENT))
                        .child(tr("To do")),
                )
                .when(!todo.items.is_empty(), |d| {
                    d.child(count_badge(todo.items.len().to_string()))
                }),
        )
        .children(
            add.filter(|_| open)
                .map(|add| text_action("sheet-todo-add", tr("+ Task"), add)),
        );
    let finished = todo.finished.iter().filter(|_| done_shown);
    let rows = todo
        .items
        .iter()
        .chain(finished)
        .enumerate()
        .map(|(i, item)| {
            let key = format!("sheet-todo{i}");
            let selector = key.clone();
            div()
                .debug_selector(move || selector.clone())
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x_5()
                .gap_y_2()
                .py_2p5()
                .border_t_1()
                .border_color(rgb(colors::RULE))
                .child(
                    item_text(
                        item.title.clone(),
                        item.known.clone(),
                        item.last.clone(),
                        Some(item.dot),
                    )
                    .flex_1()
                    .min_w(px(260.)),
                )
                .child(item_actions(&key, item, &|what| act(what, item)))
        });
    Some(
        div()
            .id("sheet-todo")
            .debug_selector(|| "sheet-todo".to_owned())
            .role(Role::Region)
            .aria_label(tr("To do"))
            .flex()
            .flex_col()
            .px_4()
            .rounded(px(12.))
            .border_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(colors::SUBTLE))
            .child(head)
            .when(open, |d| {
                d.when(todo.items.is_empty(), |d| {
                    d.child(small_text(tr("Every record of this person is complete.")).pb_3())
                })
                .children(rows)
                .when(!todo.finished.is_empty(), |d| {
                    let text = match (done_shown, todo.finished.len()) {
                        (true, _) => tr("Hide the tasks done"),
                        (false, 1) => tr("Show the task done"),
                        (false, n) => tr("Show the %d tasks done").replace("%d", &n.to_string()),
                    };
                    d.child(div().flex().py_2().child(text_action(
                        "sheet-todo-finished",
                        text,
                        toggle_done,
                    )))
                })
            }),
    )
}
