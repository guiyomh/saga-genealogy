//! The welcome screen (D8): the window without an open tree. It stands for the empty database of gramps/gen/db/dummydb.py (`n/a`) and for Gramps' Family Trees manager (gramps/gui/dbman.py), which Gramps shows instead: New, Open and the recent trees.

use std::path::PathBuf;

use gpui::{Context, FontWeight, Role, div, prelude::*, px, rgb};

use crate::i18n::tr;
use crate::session;
use crate::shell::Workspace;
use crate::{fonts, theme};

/// The welcome screen.
pub fn render(ws: &Workspace, cx: &mut Context<Workspace>) -> impl IntoElement {
    let button = |id: &'static str, label: String| {
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(label.clone())
            .px_4()
            .py_2()
            .rounded_md()
            .bg(rgb(theme::ACCENT))
            .text_color(rgb(theme::PANEL))
            .text_sm()
            .cursor_pointer()
            .child(label)
    };
    let mut recent = div()
        .id("recent")
        .role(Role::List)
        .aria_label(tr("Recent family trees"))
        .flex()
        .flex_col()
        .w(px(460.))
        .rounded_md()
        .border_1()
        .border_color(rgb(theme::LINE))
        .bg(rgb(theme::PANEL));
    let items = session::recent_trees();
    if items.is_empty() {
        recent = recent.child(
            div()
                .p_4()
                .text_sm()
                .text_color(rgb(theme::MUTED))
                .child(tr("No recent family tree")),
        );
    }
    for (i, item) in items.into_iter().enumerate() {
        let path = PathBuf::from(&item.path);
        recent = recent.child(
            div()
                .id(("recent-item", i))
                .role(Role::ListItem)
                .aria_label(item.name.clone())
                .flex()
                .flex_col()
                .px_4()
                .py_2()
                .when(i > 0, |d| d.border_t_1().border_color(rgb(theme::LINE)))
                .cursor_pointer()
                .hover(|d| d.bg(rgb(theme::HOVER)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_path(path.clone(), false, window, cx)
                }))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::INK))
                        .child(item.name.clone()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::MUTED))
                        .child(item.path.clone()),
                ),
        );
    }
    div()
        .id("welcome")
        .role(Role::Main)
        .flex_1()
        .h_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_6()
        .child(
            div()
                .font_family(fonts::TITLE)
                .text_3xl()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::INK))
                .child(tr("Welcome to Saga")),
        )
        .child(
            div()
                .flex()
                .gap_3()
                .child(
                    button("welcome-new", tr("New Family Tree…"))
                        .on_click(cx.listener(|this, _, window, cx| this.new_tree(window, cx))),
                )
                .child(
                    button("welcome-open", tr("Open…"))
                        .on_click(cx.listener(|this, _, window, cx| this.open_dialog(window, cx))),
                ),
        )
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::ACCENT))
                .child(tr("Open Recent").to_uppercase()),
        )
        .child(recent)
        .when_some(ws.opening(), |d, _| {
            d.child(
                div()
                    .text_sm()
                    .text_color(rgb(theme::MUTED))
                    .child(ws.status().clone()),
            )
        })
}
