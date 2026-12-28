//! The grid of thumbnails of a list.

use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{AnyElement, Context, ObjectFit, Role, Window, div, img, px, rgb, uniform_list};
use saga_db::dbconst::ObjKey;
use saga_model::baseobj::Handle;

use crate::records::list::view::{ListEvent, ListView};
use crate::ui::theme;

/// The height of a row of the thumbnail grid, and the width of a card.
const GRID_ROW_HEIGHT: f32 = 196.;

const GRID_CARD_WIDTH: f32 = 168.;

impl ListView {
    /// Make the missing thumbnails on a background thread, then draw them.
    pub(super) fn make_thumbnails(&mut self, cx: &mut Context<Self>) {
        let Some(job) = self.model.missing_thumbs() else {
            return;
        };
        let generation = self.generation;
        let task = cx.background_executor().spawn(async move { job() });
        cx.spawn(async move |this, cx| {
            let made = task.await;
            if made.is_empty() {
                return;
            }
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                let made: HashMap<Handle, PathBuf> = made.into_iter().collect();
                for row in &mut this.state.rows {
                    if let Some(path) = made.get(&row.handle) {
                        row.thumb = Some(path.clone());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The grid of thumbnails (D15): cards of the media's title, type and ID, as many per line as fit.
    pub(super) fn render_grid(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let width = f32::from(window.viewport_size().width) - 340. - 260.;
        self.grid_columns = ((width / (GRID_CARD_WIDTH + 12.)).floor() as usize).max(1);
        let lines = self.state.visible.len().div_ceil(self.grid_columns);
        div()
            .id("list-grid")
            .role(Role::Grid)
            .aria_label(self.model.title())
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .mx_6()
            .mb_4()
            .child(
                uniform_list(
                    "list-grid-rows",
                    lines,
                    cx.processor(move |this, range: Range<usize>, _window, cx| {
                        this.render_grid_lines(range, cx)
                    }),
                )
                .track_scroll(&self.scroll)
                .flex_1(),
            )
    }

    pub(super) fn render_grid_lines(
        &mut self,
        range: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let per = self.grid_columns.max(1);
        let key = self.model.key();
        range
            .map(|line| {
                let start = line * per;
                let end = (start + per).min(self.state.visible.len());
                div()
                    .id(("list-grid-line", line))
                    .h(px(GRID_ROW_HEIGHT))
                    .flex()
                    .gap_3()
                    .children((start..end).map(|ix| {
                        let row = &self.state.rows[self.state.visible[ix]];
                        let handle = row.handle.clone();
                        let selected = self.selected.as_deref() == Some(handle.as_str());
                        let picture = div()
                            .h(px(120.))
                            .w_full()
                            .rounded(px(10.))
                            .overflow_hidden()
                            .bg(rgb(0xe8ebe6))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(rgb(theme::MUTED))
                            .map(|d| match &row.thumb {
                                Some(path) => d.child(
                                    img(path.clone()).size_full().object_fit(ObjectFit::Cover),
                                ),
                                None => d.child("▢"),
                            });
                        div()
                            .id(("list-card", ix))
                            .role(Role::GridCell)
                            .aria_label(row.cells.first().cloned().unwrap_or_default())
                            .w(px(GRID_CARD_WIDTH))
                            .h(px(GRID_ROW_HEIGHT - 12.))
                            .p_2()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .rounded(px(12.))
                            .border_1()
                            .cursor_pointer()
                            .when(selected, |d| {
                                d.border_color(rgb(theme::ACCENT))
                                    .bg(rgb(theme::ACCENT_TINT))
                            })
                            .when(!selected, |d| {
                                d.border_color(rgb(theme::LINE))
                                    .bg(rgb(theme::PANEL))
                                    .hover(|d| d.bg(rgb(theme::HOVER)))
                            })
                            .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, cx| {
                                if event.click_count() > 1 && key == ObjKey::Media {
                                    cx.emit(ListEvent::View(handle.clone()));
                                } else if event.click_count() > 1 {
                                    cx.emit(ListEvent::Open(key, handle.clone()));
                                } else {
                                    this.select(&handle, cx);
                                }
                            }))
                            .child(picture)
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(rgb(theme::INK))
                                    .whitespace_nowrap()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .child(row.cells.first().cloned().unwrap_or_default()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(rgb(theme::MUTED))
                                    .whitespace_nowrap()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .child(format!(
                                        "{} · {}",
                                        row.cells.get(2).cloned().unwrap_or_default(),
                                        row.cells.get(1).cloned().unwrap_or_default()
                                    )),
                            )
                    }))
                    .into_any_element()
            })
            .collect()
    }
}
