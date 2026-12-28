//! The actions of the head of the sheet, "Add…" and "•••" with their menus.

use gpui::{AnyElement, FontWeight, Role, Stateful, anchored, deferred, div, prelude::*, px, rgb};

use crate::i18n::{gramps, menu_label, tr};
use crate::person::home_link::HomeLink;
use crate::person::sheet::components::actions::{FamilyEdit, SheetEdit, SheetFrame};
use crate::person::sheet::model::PersonSheet;
use crate::ui::click::{MouseDownOut, Navigate};
use crate::ui::picture::icon;
use crate::ui::{colors, theme};

/// The buttons of the page: "Edit", "Add…" with its menu, and "•••" with the rest.
pub(crate) fn render_actions(
    sheet: &PersonSheet,
    frame: &mut SheetFrame<'_>,
    edit: Option<&SheetEdit>,
) -> impl IntoElement {
    let mut buttons = div().flex().items_center().justify_end().gap_2();
    if let Some(edit) = edit {
        buttons = buttons
            .child(
                header_button("sheet-edit-person", false)
                    .aria_label(tr("Edit Person…"))
                    .on_click((edit.person)())
                    .child(icon("edit", 14., theme::ACCENT))
                    .child(tr("Edit")),
            )
            .child(
                div()
                    .relative()
                    .child(
                        header_button("sheet-add", true)
                            .aria_label(tr("Add…"))
                            .on_click((edit.toggle_add)())
                            .child(tr("Add…")),
                    )
                    .when(edit.add_open, |d| d.child(render_add_menu(edit))),
            );
    }
    if frame.locked {
        let closed = |id: &'static str, text: String| {
            div()
                .id(id)
                .debug_selector(move || id.to_owned())
                .role(Role::Button)
                .aria_label(tr("%s (locked)").replace("%s", &text))
                .flex()
                .items_center()
                .gap_1p5()
                .px_4()
                .py_1p5()
                .rounded(px(10.))
                .border_1()
                .border_color(rgb(0xd5dadf))
                .bg(rgb(theme::BG))
                .text_size(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(theme::MUTED))
                .child(icon("lock", 14., theme::MUTED))
                .child(text)
        };
        buttons = buttons
            .child(closed("sheet-edit-locked", tr("Edit")))
            .child(closed("sheet-add-locked", tr("Add…")));
    }
    let menu = frame.more.take();
    buttons.child(
        div()
            .relative()
            .child(
                header_button("sheet-more", false)
                    .aria_label(tr("Other actions"))
                    .on_click((frame.toggle_more)())
                    .child("•••"),
            )
            .children(menu.map(|close| render_more_menu(sheet, frame, edit, close))),
    )
}

/// A button of the sheet's header: outlined, or filled for the main one.
fn header_button(id: &'static str, primary: bool) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .role(Role::Button)
        .flex()
        .items_center()
        .gap_1p5()
        .px_4()
        .py_1p5()
        .rounded(px(10.))
        .text_size(px(14.))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .map(|d| {
            if primary {
                d.bg(rgb(theme::ACCENT))
                    .text_color(rgb(theme::PANEL))
                    .hover(|d| d.opacity(0.9))
            } else {
                d.bg(rgb(theme::PANEL))
                    .border_1()
                    .border_color(rgb(0xd5dadf))
                    .text_color(rgb(theme::INK))
                    .hover(|d| d.bg(rgb(theme::HOVER)))
            }
        })
}

/// The frame of the menus of the header, under their button.
fn header_menu(id: &'static str, close: MouseDownOut, items: Vec<AnyElement>) -> impl IntoElement {
    let menu = div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .occlude()
        .role(Role::Menu)
        .w(px(300.))
        .p_1p5()
        .flex()
        .flex_col()
        .rounded(px(12.))
        .bg(rgb(theme::PANEL))
        .border_1()
        .border_color(rgb(theme::LINE))
        .shadow_lg()
        .on_mouse_down_out(close)
        .children(items);
    div().absolute().top_full().right_0().child(
        deferred(
            anchored()
                .anchor(gpui::Anchor::TopRight)
                .snap_to_window()
                .child(div().mt_1().child(menu)),
        )
        .with_priority(1),
    )
}

/// The menu "•••": the tree, the reports, the relationship with someone, the search on other sites, the home person, the merge, then the deletion, apart and in red. A tree open for reading only offers the first four.
fn render_more_menu(
    sheet: &PersonSheet,
    frame: &SheetFrame,
    edit: Option<&SheetEdit>,
    close: MouseDownOut,
) -> impl IntoElement {
    let item = |id: &'static str, text: String, color: u32, on_click: Navigate| {
        div()
            .id(id)
            .debug_selector(move || id.to_owned())
            .role(Role::MenuItem)
            .aria_label(text.clone())
            .px_4()
            .py_2()
            .rounded(px(8.))
            .text_size(px(14.))
            .text_color(rgb(color))
            .cursor_pointer()
            .hover(|d| d.bg(rgb(theme::HOVER)))
            .on_click(on_click)
            .child(text)
            .into_any_element()
    };
    let mut items = vec![
        item(
            "sheet-in-tree",
            tr("Show in the tree"),
            theme::INK,
            (frame.in_tree)(),
        ),
        item(
            "sheet-reports",
            tr("Reports"),
            theme::INK,
            (frame.reports)(),
        ),
        item(
            "sheet-relationship",
            tr("Relationship with…"),
            theme::INK,
            (frame.relationship)(),
        ),
    ];
    if let Some(search) = frame.search {
        items.push(item(
            "sheet-web-search",
            tr("Search on other sites…"),
            theme::INK,
            search(None),
        ));
    }
    if let Some(edit) = edit {
        if sheet.home_link != HomeLink::Home {
            items.push(item(
                "sheet-set-home",
                menu_label("Set _Home Person"),
                theme::INK,
                (edit.set_home)(),
            ));
        }
        items.push(item(
            "sheet-merge-person",
            tr("Merge with…"),
            theme::INK,
            (edit.merge)(),
        ));
        items.push(
            div()
                .my_1()
                .h(px(1.))
                .bg(rgb(colors::RULE))
                .into_any_element(),
        );
        // Delete, also in Edit > Delete Person… (a Saga addition on the sheet): Gramps asks first (`delete_person_question`).
        items.push(item(
            "sheet-delete-person",
            tr("Delete Person…"),
            theme::DANGER,
            (edit.delete)(),
        ));
    }
    header_menu("sheet-more-menu", close, items)
}

/// The menu of "Add…": what can be added to the person, each with a line saying what it is.
fn render_add_menu(edit: &SheetEdit) -> impl IntoElement {
    let item = |id: &'static str, title: String, detail: String, on_click: Navigate| {
        div()
            .id(id)
            .debug_selector(move || id.to_owned())
            .role(Role::MenuItem)
            .aria_label(title.clone())
            .flex()
            .flex_col()
            .px_4()
            .py_2()
            .rounded(px(8.))
            .cursor_pointer()
            .hover(|d| d.bg(rgb(theme::HOVER)))
            .on_click(on_click)
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(theme::INK))
                    .child(title),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(rgb(theme::MUTED))
                    .child(detail),
            )
            .into_any_element()
    };
    let items = vec![
        item(
            "sheet-add-event",
            tr("Event"),
            tr("birth, occupation, census…"),
            (edit.event)(None),
        ),
        item(
            "sheet-add-union",
            tr("Union"),
            tr("marriage, spouse, children"),
            (edit.family)(FamilyEdit::Spouse),
        ),
        item(
            "sheet-add-parents",
            tr("Parents"),
            tr("father, mother, siblings"),
            (edit.family)(FamilyEdit::Parents),
        ),
        item(
            "sheet-menu-association",
            tr("Association"),
            tr("godparent, witness, friend…"),
            (edit.association)(None),
        ),
        item(
            "sheet-add-note",
            gramps("Note"),
            tr("research note"),
            (edit.person)(),
        ),
    ];
    header_menu("sheet-add-menu", (edit.close_add)(), items)
}
