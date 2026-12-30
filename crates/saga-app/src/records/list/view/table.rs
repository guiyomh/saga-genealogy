//! The table of a list.

use std::ops::Range;

use gpui::prelude::*;
use gpui::{AnyElement, Context, FontWeight, Role, div, px, rgb, uniform_list};
use saga_db::dbconst::ObjKey;

use crate::i18n::tr;
use crate::records::list::view::{ListEvent, ListView};
use crate::ui::theme;

/// The height of a list row.
const ROW_HEIGHT: f32 = 34.;

/// The least width of a column that shares the room left: when the table is too narrow (the detail panel is open), the columns of a set width give some of theirs, each in proportion.
pub(super) const SHARED_MIN_WIDTH: f32 = 180.;

/// A table cell of the given width, or sharing the room left; its text stays on one line.
pub(super) fn cell(width: Option<f32>) -> gpui::Div {
    let c = div()
        .pr_3()
        .whitespace_nowrap()
        .overflow_hidden()
        .text_ellipsis();
    match width {
        Some(w) => c.min_w_0().w(px(w)).flex_shrink(1.),
        None => c.flex_1().min_w(px(SHARED_MIN_WIDTH)),
    }
}

impl ListView {
    /// A box to tick rows: "☑", "☐", or "▣" for some of the rows under it.
    pub(super) fn check_box(
        id: (&'static str, usize),
        mark: Option<bool>,
        label: String,
    ) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .debug_selector(move || format!("{}-{}", id.0, id.1))
            .role(Role::CheckBox)
            .aria_label(label)
            .flex_none()
            .w(px(24.))
            .text_size(px(14.))
            .text_color(rgb(theme::MUTED))
            .cursor_pointer()
            .child(match mark {
                Some(true) => "☑",
                Some(false) => "☐",
                None => "▣",
            })
    }

    /// Whether the rows have a box to tick.
    pub(crate) fn has_checks(&self) -> bool {
        self.writable && self.model.checkable()
    }

    pub(super) fn render_table(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let columns = self.model.columns();
        let shown = self.shown_columns();
        let sort = self.state.sort;
        let header = div()
            .flex()
            .h(px(30.))
            .items_center()
            .px_3()
            .border_b_1()
            .border_color(rgb(theme::LINE))
            .text_size(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(theme::MUTED))
            .when(self.has_checks(), |d| {
                let all = self.state.all_leaves();
                let on = all
                    .iter()
                    .filter(|&&i| self.state.checked.contains(&self.state.rows[i].handle))
                    .count();
                let mark = match on {
                    0 => Some(false),
                    on if on == all.len() => Some(true),
                    _ => None,
                };
                d.child(
                    Self::check_box(("list-check-all", 0), mark, tr("Tick all")).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.state.toggle_all_checks();
                            cx.emit(ListEvent::Checked);
                            cx.notify();
                        }),
                    ),
                )
            })
            .children(shown.iter().map(|&i| {
                let col = &columns[i];
                let arrow = match sort {
                    Some((c, false)) if c == i => " ↑",
                    Some((c, true)) if c == i => " ↓",
                    _ => "",
                };
                cell(col.width)
                    .id(("list-head", i))
                    .debug_selector(move || format!("list-head-{i}"))
                    .role(Role::ColumnHeader)
                    .aria_label(col.title.clone())
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state.sort_by(i);
                        cx.notify();
                    }))
                    .child(format!("{}{arrow}", col.title))
            }));
        div()
            .id("list-table")
            .role(Role::Table)
            .aria_label(self.model.title())
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .mx_6()
            .mb_4()
            .rounded(px(14.))
            .border_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(theme::PANEL))
            .overflow_hidden()
            .child(header)
            .child(
                uniform_list(
                    "list-rows",
                    self.state.visible.len(),
                    cx.processor(move |this, range: Range<usize>, _window, cx| {
                        this.render_rows(range, cx)
                    }),
                )
                .track_scroll(&self.scroll)
                .flex_1(),
            )
    }

    pub(super) fn render_rows(
        &mut self,
        range: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let columns = self.model.columns();
        let shown = self.shown_columns();
        let model_key = self.model.key();
        let tree = self.state.hierarchy;
        range
            .map(|ix| {
                let row = &self.state.rows[self.state.visible[ix]];
                let handle = row.handle.clone();
                let key = row.kind.unwrap_or(model_key);
                let group = row.group;
                let selected = self.selected.as_deref() == Some(handle.as_str());
                let open = self.state.is_open(&handle);
                let toggle_handle = handle.clone();
                let hint_handle = handle.clone();
                div()
                    .id(("list-row", ix))
                    .role(Role::Row)
                    .aria_label(
                        (0..row.cells.len())
                            .map(|i| row.text(i))
                            .chain((!row.note.is_empty()).then_some(row.note.as_str()))
                            .collect::<Vec<_>>()
                            .join(", "),
                    )
                    // As wide as the table, so that each cell has its column's width and not its text's.
                    .w_full()
                    .h(px(ROW_HEIGHT))
                    .px_3()
                    .flex()
                    .items_center()
                    .text_size(px(13.))
                    .border_b_1()
                    .border_color(rgb(0xeef0ec))
                    .cursor_pointer()
                    .when(selected, |d| d.bg(rgb(theme::ACCENT_TINT)))
                    .when(!selected, |d| d.hover(|d| d.bg(rgb(theme::HOVER))))
                    .text_color(rgb(theme::INK))
                    .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, cx| {
                        if event.click_count() > 1 && group {
                            this.state.toggle(&handle);
                            cx.notify();
                        } else if event.click_count() > 1 && key == ObjKey::Media {
                            cx.emit(ListEvent::View(handle.clone()));
                        } else if event.click_count() > 1 {
                            cx.emit(ListEvent::Open(key, handle.clone()));
                        } else if key == ObjKey::Media {
                            this.pick(&handle, cx);
                        } else {
                            this.select(&handle, cx);
                        }
                    }))
                    .when(self.has_checks(), |d| {
                        let handle = row.handle.clone();
                        let mark = self.state.check_mark(row);
                        d.child(
                            Self::check_box(("list-check", ix), mark, row.text(0).to_owned())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.state.toggle_check(&handle);
                                    cx.emit(ListEvent::Checked);
                                    cx.notify();
                                })),
                        )
                    })
                    .children(shown.iter().enumerate().map(|(pos, &i)| {
                        let text = row.text(i).to_owned();
                        let mut c = cell(columns[i].width);
                        if pos == 0 && tree {
                            let toggle_handle = toggle_handle.clone();
                            c = c
                                .flex()
                                .items_center()
                                .pl(px(row.depth as f32 * 18.))
                                .child(
                                    div()
                                        .id(("list-toggle", ix))
                                        .w(px(18.))
                                        .flex_none()
                                        .text_color(rgb(theme::MUTED))
                                        .when(row.has_children, |d| {
                                            d.child(if open { "▾" } else { "▸" }).on_click(
                                                cx.listener(move |this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    this.state.toggle(&toggle_handle);
                                                    cx.notify();
                                                }),
                                            )
                                        }),
                                );
                            // In a flex cell the text needs a box that can shrink, or it is cut without an ellipsis.
                            return c
                                .child(
                                    div()
                                        .debug_selector(|| format!("list-tree-text-{ix}"))
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .when(row.note.is_empty(), |d| d.child(text.clone()))
                                        .when(!row.note.is_empty(), |d| {
                                            d.child(
                                                gpui::StyledText::new(format!(
                                                    "{text}  {}",
                                                    row.note
                                                ))
                                                .with_highlights([(
                                                    text.len()..text.len() + 2 + row.note.len(),
                                                    gpui::HighlightStyle::color(
                                                        rgb(theme::MUTED).into(),
                                                    ),
                                                )]),
                                            )
                                        }),
                                )
                                .when_some(
                                    row.hint.clone().filter(|_| self.writable),
                                    |d, hint| {
                                        let handle = hint_handle.clone();
                                        d.child(
                                            div()
                                                .id(("list-hint", ix))
                                                .debug_selector(move || format!("list-hint-{ix}"))
                                                .role(Role::Button)
                                                .aria_label(hint.clone())
                                                .flex_none()
                                                .ml_2()
                                                .px_2()
                                                .rounded_full()
                                                .border_1()
                                                .border_color(rgb(theme::LINE))
                                                .text_size(px(12.))
                                                .text_color(rgb(theme::ACCENT))
                                                .hover(|d| d.bg(rgb(theme::PANEL)))
                                                .child(hint)
                                                .on_click(cx.listener(move |_, _, _, cx| {
                                                    cx.stop_propagation();
                                                    cx.emit(ListEvent::Open(key, handle.clone()));
                                                })),
                                        )
                                    },
                                );
                        }
                        c.child(text)
                    }))
                    .into_any_element()
            })
            .collect()
    }
}
