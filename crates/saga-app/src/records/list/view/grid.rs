//! The grid of thumbnails of a list.

use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{AnyElement, Context, FontWeight, ObjectFit, Role, Window, div, img, px, rgb, size};
use gpui_component::v_virtual_list;
use saga_db::dbconst::ObjKey;
use saga_model::baseobj::Handle;

use crate::records::list::model::{Card, Row};
use crate::records::list::state::GridLine;
use crate::records::list::view::media_bar::dot;
use crate::records::list::view::{ListEvent, ListView};
use crate::ui::checkbox::tick;
use crate::ui::theme;

/// The height of a row of the thumbnail grid, and the width of a card.
const GRID_ROW_HEIGHT: f32 = 196.;

const GRID_CARD_WIDTH: f32 = 168.;

/// The height of the heading of a group.
const HEADING_HEIGHT: f32 = 38.;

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

    /// The grid of thumbnails (D15): cards as many per line as fit, under the headings of their groups.
    pub(super) fn render_grid(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let width = f32::from(window.viewport_size().width) - 340. - 260.;
        self.grid_columns = ((width / (GRID_CARD_WIDTH + 12.)).floor() as usize).max(1);
        let lines: Rc<[GridLine]> = self.state.grid_lines(self.grid_columns).into();
        let sizes = lines.iter().map(|line| {
            let height = match line {
                GridLine::Heading(..) => HEADING_HEIGHT,
                GridLine::Cards(_) => GRID_ROW_HEIGHT,
            };
            size(px(0.), px(height))
        });
        let sizes = Rc::new(sizes.collect::<Vec<_>>());
        div()
            .id("list-grid")
            .role(Role::Grid)
            .aria_label(self.model.title())
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .mx_6()
            .mb_4()
            .child(
                v_virtual_list(
                    cx.entity(),
                    "list-grid-rows",
                    sizes,
                    move |this, range: Range<usize>, _window, cx| {
                        let shown = lines.get(range.clone()).unwrap_or_default();
                        let shown = range.zip(shown);
                        shown
                            .map(|(at, line)| this.render_grid_line(at, line, cx))
                            .collect()
                    },
                )
                .track_scroll(&self.media.scroll)
                .flex_1(),
            )
    }

    fn render_grid_line(&self, at: usize, line: &GridLine, cx: &mut Context<Self>) -> AnyElement {
        match line {
            GridLine::Heading(title, count) => div()
                .id(("list-grid-heading", at))
                .w_full()
                .h(px(HEADING_HEIGHT))
                .pb_2()
                .flex()
                .items_end()
                .gap_2()
                .text_size(px(14.))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::INK))
                        .child(title.clone()),
                )
                .child(div().text_color(rgb(theme::MUTED)).child(count.to_string()))
                .into_any_element(),
            GridLine::Cards(range) => div()
                .id(("list-grid-line", at))
                .w_full()
                .h(px(GRID_ROW_HEIGHT))
                .flex()
                .gap_3()
                .children(range.clone().map(|ix| self.render_card(ix, cx)))
                .into_any_element(),
        }
    }

    /// The picture of a card, or why it has none.
    fn render_card_picture(&self, row: &Row, card: &Card) -> impl IntoElement {
        div()
            .h(px(120.))
            .w_full()
            .rounded(px(10.))
            .overflow_hidden()
            .bg(rgb(0xe8ebe6))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(12.))
            .text_center()
            .text_color(rgb(theme::MUTED))
            .map(|d| match (&row.thumb, &card.missing) {
                (Some(path), _) => {
                    d.child(img(path.clone()).size_full().object_fit(ObjectFit::Cover))
                }
                (None, Some(why)) => d
                    .p_2()
                    .border_1()
                    .border_dashed()
                    .border_color(rgb(theme::MUTED))
                    .child(why.clone()),
                (None, None) => d.child("▢"),
            })
    }

    /// The card of the row at this place of the rows shown.
    fn render_card(&self, ix: usize, cx: &mut Context<Self>) -> AnyElement {
        let row = &self.state.rows[self.state.visible[ix]];
        let card = row.card.as_deref().cloned().unwrap_or_default();
        let key = self.model.key();
        let handle = row.handle.clone();
        let ticked = self.state.checked.contains(&handle);
        // The panel is about the media ticked: the one selected is not marked then.
        let selected = if self.state.checked.is_empty() {
            self.selected.as_deref() == Some(handle.as_str())
        } else {
            ticked
        };
        let line = |text: String| {
            div()
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .child(text)
        };
        let tags = self.model.tags().iter();
        let dots: Vec<_> = tags
            .filter(|tag| card.tags.contains(&tag.handle))
            .map(|tag| dot(tag.color))
            .collect();
        let tick_handle = handle.clone();
        let name = card.name.clone();
        div()
            .id(("list-card", ix))
            .debug_selector(move || format!("list-card-{ix}"))
            .role(Role::GridCell)
            .aria_label(row.text(0).to_owned())
            .relative()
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
                    this.pick(&handle, cx);
                }
            }))
            .child(self.render_card_picture(row, &card))
            .child(
                line(card.name)
                    .text_size(px(13.))
                    .text_color(rgb(theme::INK)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        line(card.note)
                            .flex_1()
                            .min_w_0()
                            .text_size(px(11.))
                            .text_color(rgb(theme::MUTED)),
                    )
                    .children(dots),
            )
            .when(self.has_checks(), |d| {
                d.child(
                    div()
                        .id(("list-card-check", ix))
                        .debug_selector(move || format!("list-card-check-{ix}"))
                        .role(Role::CheckBox)
                        .aria_label(name)
                        .absolute()
                        .top(px(12.))
                        .left(px(12.))
                        .p_1()
                        .rounded(px(6.))
                        .bg(rgb(theme::PANEL))
                        .child(tick(ticked))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.state.toggle_check(&tick_handle);
                            cx.emit(ListEvent::Checked);
                            cx.notify();
                        })),
                )
            })
            .into_any_element()
    }
}
