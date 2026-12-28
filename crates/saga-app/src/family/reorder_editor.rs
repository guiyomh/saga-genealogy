//! The Reorder Relationships dialog of gramps/gui/widgets/reorderfam.py, on screen: the person's parent families and families, each list with its up and down buttons, which move the selected row (`crate::family::reorder::Reorder`); Save commits the person as `ok_clicked` does.

use gpui::{Context, EventEmitter, FontWeight, Role, Window, div, prelude::*, rgb};

use crate::family::reorder::Reorder;
use crate::i18n::gramps;
use crate::records::editor::frame::{EditorEvent, frame};
use crate::ui::form::{button, label};
use crate::ui::theme;

/// Which list a row belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum List {
    Parents,
    Families,
}

/// The dialog.
pub struct ReorderEditor {
    pub reorder: Reorder,
    /// The selected row of each list.
    pub selected: (Option<usize>, Option<usize>),
    title: String,
}

impl EventEmitter<EditorEvent> for ReorderEditor {}

impl ReorderEditor {
    pub fn new(reorder: Reorder, title: String) -> Self {
        ReorderEditor {
            reorder,
            selected: (None, None),
            title,
        }
    }

    /// Select a row.
    pub fn select(&mut self, list: List, row: usize, cx: &mut Context<Self>) {
        match list {
            List::Parents => self.selected.0 = Some(row),
            List::Families => self.selected.1 = Some(row),
        }
        cx.notify();
    }

    /// Move the selected row of a list up or down; the selection follows it.
    pub fn shift(&mut self, list: List, up: bool, cx: &mut Context<Self>) {
        let (row, len) = match list {
            List::Parents => (self.selected.0, self.reorder.parent_list.len()),
            List::Families => (self.selected.1, self.reorder.family_list.len()),
        };
        match (list, up) {
            (List::Parents, true) => self.reorder.pup(row),
            (List::Parents, false) => self.reorder.pdown(row),
            (List::Families, true) => self.reorder.fup(row),
            (List::Families, false) => self.reorder.fdown(row),
        }
        let moved = row.map(|r| match up {
            true if r > 0 => r - 1,
            false if r + 1 < len => r + 1,
            _ => r,
        });
        match list {
            List::Parents => self.selected.0 = moved,
            List::Families => self.selected.1 = moved,
        }
        cx.notify();
    }

    fn render_list(
        &self,
        list: List,
        rows: Vec<String>,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (name, caption, selected) = match list {
            List::Parents => ("parents", gramps("Parents"), self.selected.0),
            List::Families => ("families", gramps("Family"), self.selected.1),
        };
        let mut items = div().id(name).role(Role::ListBox).flex().flex_col().gap_1();
        for (i, text) in rows.into_iter().enumerate() {
            let on = selected == Some(i);
            items = items.child(
                div()
                    .id(gpui::ElementId::Name(format!("{name}-{i}").into()))
                    .role(Role::ListBoxOption)
                    .aria_label(text.clone())
                    .px_3()
                    .py_1p5()
                    .rounded_md()
                    .text_sm()
                    .cursor_pointer()
                    .when(on, |d| {
                        d.bg(rgb(theme::ACCENT_TINT))
                            .font_weight(FontWeight::SEMIBOLD)
                    })
                    .when(!on, |d| d.hover(|d| d.bg(rgb(theme::HOVER))))
                    .on_click(cx.listener(move |this, _, _, cx| this.select(list, i, cx)))
                    .child(text),
            );
        }
        let up_id = if list == List::Parents {
            "parents-up"
        } else {
            "families-up"
        };
        let down_id = if list == List::Parents {
            "parents-down"
        } else {
            "families-down"
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(label(caption))
            .child(items)
            .when(enabled, |d| {
                d.child(
                    div()
                        .flex()
                        .gap_2()
                        .child(button(up_id, "↑".into(), false).on_click(
                            cx.listener(move |this, _, _, cx| this.shift(list, true, cx)),
                        ))
                        .child(button(down_id, "↓".into(), false).on_click(
                            cx.listener(move |this, _, _, cx| this.shift(list, false, cx)),
                        )),
                )
            })
    }
}

impl Render for ReorderEditor {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (penable, fenable) = self.reorder.enabled();
        let parents = self
            .reorder
            .parent_rows
            .iter()
            .map(|r| format!("{} · {}", r.father, r.mother))
            .collect();
        let families = self
            .reorder
            .family_rows
            .iter()
            .map(|r| format!("{} · {}", r.spouse, r.relationship))
            .collect();
        let body = div()
            .flex()
            .flex_col()
            .gap_5()
            .child(self.render_list(List::Parents, parents, penable, cx))
            .child(self.render_list(List::Families, families, fenable, cx))
            .into_any_element();
        frame(
            self.title.clone(),
            div().into_any_element(),
            body,
            false,
            cx,
        )
    }
}
