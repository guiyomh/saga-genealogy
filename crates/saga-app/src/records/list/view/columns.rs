//! The columns of a list: which are shown, in which order, and the chooser.

use gpui::prelude::*;
use gpui::{Context, Role, div, px, rgb};

use crate::i18n::tr;
use crate::records::editor;
use crate::records::list::view::ListView;
use crate::ui::theme;

impl ListView {
    /// The columns of the tab shown, in order, each shown or not.
    pub fn layout(&self) -> Vec<(usize, bool)> {
        if let Some(layout) = self.layouts.get(&self.model.tab()) {
            return layout.clone();
        }
        self.model
            .columns()
            .iter()
            .enumerate()
            .map(|(i, c)| (i, c.visible))
            .collect()
    }

    /// The model indexes of the columns shown, in order.
    pub fn shown_columns(&self) -> Vec<usize> {
        self.layout()
            .into_iter()
            .filter(|&(_, on)| on)
            .map(|(i, _)| i)
            .collect()
    }

    /// Show or hide a column; the last one shown stays.
    pub fn toggle_column(&mut self, col: usize, cx: &mut Context<Self>) {
        let mut layout = self.layout();
        let shown = layout.iter().filter(|&&(_, on)| on).count();
        if let Some(entry) = layout.iter_mut().find(|(i, _)| *i == col)
            && !(entry.1 && shown == 1)
        {
            entry.1 = !entry.1;
        }
        self.layouts.insert(self.model.tab(), layout);
        cx.notify();
    }

    /// Move a column one place up (towards the left) or down.
    pub fn move_column(&mut self, col: usize, up: bool, cx: &mut Context<Self>) {
        let mut layout = self.layout();
        if let Some(pos) = layout.iter().position(|(i, _)| *i == col) {
            let other = if up {
                pos.checked_sub(1)
            } else {
                Some(pos + 1)
            };
            if let Some(other) = other.filter(|&o| o < layout.len()) {
                layout.swap(pos, other);
            }
        }
        self.layouts.insert(self.model.tab(), layout);
        cx.notify();
    }

    /// The column chooser (gramps/gui/columnorder.py): each column with its box, and arrows to move it.
    pub(super) fn render_chooser(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let columns = self.model.columns();
        div()
            .id("list-chooser")
            .occlude()
            .absolute()
            .top(px(56.))
            .right(px(24.))
            .w(px(280.))
            .max_h(px(420.))
            .overflow_y_scroll()
            .p_3()
            .flex()
            .flex_col()
            .gap_1()
            .rounded(px(14.))
            .border_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(theme::PANEL))
            .shadow_lg()
            .child(editor::label(tr("Columns")))
            .children(self.layout().into_iter().map(|(col, on)| {
                let title = columns
                    .get(col)
                    .map(|c| c.title.clone())
                    .unwrap_or_default();
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_size(px(13.))
                    .child(
                        div()
                            .id(("list-chooser-col", col))
                            .role(Role::CheckBox)
                            .aria_label(title.clone())
                            .flex_1()
                            .flex()
                            .gap_2()
                            .cursor_pointer()
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.toggle_column(col, cx)),
                            )
                            .child(if on { "☑" } else { "☐" })
                            .child(title),
                    )
                    .child(
                        div()
                            .id(("list-chooser-up", col))
                            .role(Role::Button)
                            .aria_label(tr("Move up"))
                            .px_1()
                            .cursor_pointer()
                            .text_color(rgb(theme::MUTED))
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.move_column(col, true, cx)),
                            )
                            .child("↑"),
                    )
                    .child(
                        div()
                            .id(("list-chooser-down", col))
                            .role(Role::Button)
                            .aria_label(tr("Move down"))
                            .px_1()
                            .cursor_pointer()
                            .text_color(rgb(theme::MUTED))
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.move_column(col, false, cx)),
                            )
                            .child("↓"),
                    )
            }))
    }
}
