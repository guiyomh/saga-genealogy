//! The menu of a recent tree.

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Entity, Pixels, Point, Role, Window, anchored, deferred, div, px, rgb,
};

use crate::i18n::tr;
use crate::session::RecentTree;
use crate::shell::Workspace;
use crate::shell::welcome::Welcome;
use crate::ui::theme;

/// The menu of a recent tree.
pub(crate) fn render_menu(
    welcome: &Entity<Welcome>,
    path: &std::path::Path,
    at: Point<Pixels>,
    cx: &mut Context<Workspace>,
) -> Option<AnyElement> {
    let row = welcome
        .read(cx)
        .rows
        .iter()
        .find(|r| r.path == path)?
        .clone();
    let item = |id: &'static str, label: String, danger: bool| {
        div()
            .id(id)
            .debug_selector(move || id.to_owned())
            .role(Role::MenuItem)
            .aria_label(label.clone())
            .px_3()
            .py(px(7.))
            .rounded(px(8.))
            .text_size(px(14.))
            .text_color(rgb(if danger { 0xa3302a } else { theme::INK }))
            .cursor_pointer()
            .hover(|d| d.bg(rgb(theme::HOVER)))
            .child(label)
    };
    let reveal = if cfg!(target_os = "macos") {
        tr("Show in Finder")
    } else {
        tr("Show in the file manager")
    };
    let with_row = |f: fn(&mut Workspace, &RecentTree, &mut Window, &mut Context<Workspace>)| {
        let row = row.clone();
        cx.listener(move |this: &mut Workspace, _, window, cx| f(this, &row, window, cx))
    };
    let menu = div()
        .id("recent-menu")
        .debug_selector(|| "recent-menu".to_owned())
        .role(Role::Menu)
        .aria_label(tr("Actions on %s").replace("%s", &row.name))
        .w(px(250.))
        .flex()
        .flex_col()
        .p_1p5()
        .rounded(px(12.))
        .bg(rgb(theme::PANEL))
        .border_1()
        .border_color(rgb(theme::LINE))
        .shadow_lg()
        // Drawn over the list: a click on the menu must not reach the rows under it.
        .occlude()
        .on_mouse_down_out(cx.listener(|this, _, _, cx| this.close_welcome_menu(cx)))
        .child(
            item("menu-open", tr("Open"), false).on_click(with_row(|this, row, window, cx| {
                this.close_welcome_menu(cx);
                this.open_path(row.path.clone(), false, window, cx)
            })),
        )
        .child(item("menu-rename", tr("Rename…"), false).on_click(with_row(
            |this, row, window, cx| this.start_rename(row, window, cx),
        )))
        .child(
            item("menu-reveal", reveal, false).on_click(with_row(|this, row, _, cx| {
                this.close_welcome_menu(cx);
                cx.reveal_path(&row.path);
            })),
        )
        .child(item("menu-export", tr("Export…"), false).on_click(with_row(
            |this, row, window, cx| this.export_recent(row.path.clone(), window, cx),
        )))
        .child(
            item("menu-info", tr("Information"), false)
                .on_click(with_row(|this, row, _, cx| this.tree_information(row, cx))),
        )
        .child(div().my_1().mx_1p5().h(px(1.)).bg(rgb(0xeef0ed)))
        .child(
            item("menu-forget", tr("Remove from list"), false)
                .on_click(with_row(|this, row, _, cx| this.forget_tree(&row.path, cx))),
        )
        .child(
            item("menu-delete", tr("Delete the tree…"), true).on_click(with_row(
                |this, row, window, cx| this.remove_tree_dialog(row, window, cx),
            )),
        );
    Some(
        deferred(anchored().position(at).snap_to_window().child(menu))
            .with_priority(1)
            .into_any_element(),
    )
}
