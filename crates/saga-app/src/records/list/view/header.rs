//! The header of a list: the title, the tabs, the filters, the buttons, and the batch of images that runs.

use gpui::prelude::*;
use gpui::{AnyElement, Context, FontWeight, Role, SharedString, div, px, rgb};
use gpui_component::input::Input;
use saga_db::dbconst::ObjKey;

use crate::i18n::tr;
use crate::media::image_batch::BatchLine;
use crate::records::editor;
use crate::records::list::view::{ListEvent, ListView};
use crate::ui::{fonts, theme};

impl ListView {
    pub(super) fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let tabs = self.model.tabs();
        let current = self.model.tab();
        // The migrations are not rows: nothing to add, filter or count.
        let rows = !self.model.shows_migrations();
        let actions: Vec<(String, ListEvent)> = if self.writable && rows {
            self.model
                .new_actions(self.selected_row())
                .iter()
                .map(|a| (a.label.clone(), self.action_event(a)))
                .collect()
        } else {
            Vec::new()
        };
        let count = self
            .model
            .summary(&self.state.rows)
            .unwrap_or_else(|| self.state.kept_count().to_string());
        div()
            .flex()
            .flex_col()
            .gap_3()
            .px_6()
            .pt_5()
            .pb_3()
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap_3()
                    .child(
                        div()
                            .font_family(fonts::TITLE)
                            .text_size(px(22.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::INK))
                            .child(self.model.title()),
                    )
                    .when(rows, |d| {
                        d.child(
                            div()
                                .id("list-count")
                                .text_size(px(14.))
                                .text_color(rgb(theme::MUTED))
                                .child(count),
                        )
                    })
                    .child(div().flex_1())
                    .children(self.render_tidy_places(cx))
                    .when(!self.model.grid() && rows, |d| {
                        d.child(
                            div()
                                .id("list-columns")
                                .debug_selector(|| "list-columns".to_owned())
                                .role(Role::Button)
                                .aria_label(tr("Columns"))
                                .px_3()
                                .py_1p5()
                                .rounded(px(10.))
                                .border_1()
                                .border_color(rgb(theme::LINE))
                                .text_size(px(13.))
                                .cursor_pointer()
                                .hover(|d| d.bg(rgb(theme::HOVER)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.chooser = !this.chooser;
                                    cx.notify();
                                }))
                                .child(tr("Columns")),
                        )
                    })
                    .children(actions.into_iter().enumerate().map(|(k, (label, event))| {
                        let id = if k == 0 {
                            "list-new".to_owned()
                        } else {
                            format!("list-new-{k}")
                        };
                        let selector = id.clone();
                        div()
                            .id(SharedString::from(id))
                            .debug_selector(move || selector.clone())
                            .role(Role::Button)
                            .aria_label(label.clone())
                            .px_4()
                            .py_1p5()
                            .rounded(px(10.))
                            .when(k == 0, |d| {
                                d.bg(rgb(theme::ACCENT))
                                    .text_color(rgb(theme::PANEL))
                                    .font_weight(FontWeight::MEDIUM)
                            })
                            .when(k > 0, |d| {
                                d.border_1()
                                    .border_color(rgb(theme::LINE))
                                    .hover(|d| d.bg(rgb(theme::HOVER)))
                            })
                            .text_size(px(13.))
                            .cursor_pointer()
                            .on_click(cx.listener(move |_, _, _, cx| cx.emit(event.clone())))
                            .child(label)
                    })),
            )
            .when(!tabs.is_empty(), |d| {
                d.child(
                    div()
                        .flex()
                        .gap_1()
                        .children(tabs.into_iter().enumerate().map(|(i, label)| {
                            let on = i == current;
                            div()
                                .id(("list-tab", i))
                                .role(Role::Tab)
                                .aria_label(label.clone())
                                .px_3()
                                .py_1()
                                .text_size(px(13.))
                                .border_b_2()
                                .cursor_pointer()
                                .when(on, |d| {
                                    d.border_color(rgb(theme::ACCENT))
                                        .text_color(rgb(theme::ACCENT))
                                        .font_weight(FontWeight::SEMIBOLD)
                                })
                                .when(!on, |d| {
                                    d.border_color(gpui::transparent_black())
                                        .text_color(rgb(theme::MUTED))
                                })
                                .on_click(cx.listener(move |this, _, _, cx| this.set_tab(i, cx)))
                                .child(label)
                        })),
                )
            })
            .when(rows, |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .flex_wrap()
                        .children(
                            self.model
                                .filters()
                                .into_iter()
                                .enumerate()
                                .map(|(i, label)| {
                                    editor::chip(
                                        SharedString::from(format!("list-filter-{i}")),
                                        label,
                                        self.state.filter == i,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            this.state.set_filter(i);
                                            cx.notify();
                                        },
                                    ))
                                }),
                        )
                        .children(self.render_rules(cx))
                        // Among the filters, which wrap: the first line has no room beside the detail panel.
                        .children(self.render_download_images(cx))
                        .children(self.render_tag_records(cx))
                        .child(div().flex_1())
                        .child(
                            div().w(px(240.)).child(
                                Input::new(&self.filter)
                                    .prefix(div().text_color(rgb(theme::MUTED)).child("⌕")),
                            ),
                        ),
                )
            })
    }

    /// "Download the images (12)", when rows ticked have images to download and no batch runs; "Download the web images (149)" in the media list.
    pub(super) fn render_download_images(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let running = self.batch.as_ref().is_some_and(|b| b.running);
        if !self.writable || running {
            return None;
        }
        let web = self.model.web_images();
        if web > 0 {
            let text = tr("Download the web images (%d)").replace("%d", &web.to_string());
            return Some(
                editor::button("list-download-web", text, false)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ListEvent::DownloadWebImages)))
                    .into_any_element(),
            );
        }
        if self.images_ready == 0 {
            return None;
        }
        let text = tr("Download the images (%d)").replace("%d", &self.images_ready.to_string());
        Some(
            editor::button("list-download-images", text, false)
                .on_click(cx.listener(|_, _, _, cx| cx.emit(ListEvent::DownloadImages)))
                .into_any_element(),
        )
    }

    /// "Tag the images of records (12)", in the media list, when some have no tag.
    pub(super) fn render_tag_records(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let count = self.model.records_to_tag();
        if !self.writable || count == 0 {
            return None;
        }
        let text = tr("Tag the images of records (%d)").replace("%d", &count.to_string());
        Some(
            editor::button("list-tag-records", text, false)
                .on_click(cx.listener(|_, _, _, cx| cx.emit(ListEvent::TagRecords)))
                .into_any_element(),
        )
    }

    /// The batch of images: its progress with "Stop", then its summary with the citations, or the media, that failed, a click opening each.
    pub(super) fn render_batch(
        &self,
        batch: &BatchLine,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let kind = match self.model.key() {
            ObjKey::Media => ObjKey::Media,
            _ => ObjKey::Citation,
        };
        let action = if batch.stopping {
            None
        } else if batch.running {
            Some(("list-batch-stop", tr("Stop"), ListEvent::StopImages))
        } else {
            Some(("list-batch-close", tr("Close"), ListEvent::CloseImages))
        };
        div()
            .id("list-batch")
            .mx_6()
            .mb_3()
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .rounded(px(10.))
            .border_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(theme::PANEL))
            .text_size(px(13.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::MEDIUM)
                            .child(batch.title.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(rgb(theme::MUTED))
                            .child(batch.note.clone()),
                    )
                    .children(action.map(|(id, text, event)| {
                        editor::button(id, text, false)
                            .on_click(cx.listener(move |_, _, _, cx| cx.emit(event.clone())))
                    })),
            )
            .when(batch.running, |d| {
                d.child(
                    div()
                        .id("list-batch-progress")
                        .role(Role::ProgressIndicator)
                        .aria_label(batch.title.clone())
                        .h(px(4.))
                        .rounded_full()
                        .bg(rgb(theme::LINE))
                        .child(
                            div()
                                .h_full()
                                .rounded_full()
                                .bg(rgb(theme::ACCENT))
                                .w(gpui::relative(batch.share)),
                        ),
                )
            })
            .children(batch.hint.clone().map(|hint| {
                div()
                    .text_size(px(12.))
                    .text_color(rgb(theme::MUTED))
                    .child(hint)
            }))
            .when(!batch.problems.is_empty(), |d| {
                d.child(
                    div()
                        .id("list-batch-problems")
                        .max_h(px(120.))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .children(batch.problems.iter().enumerate().map(|(i, problem)| {
                            let object = problem.object.clone();
                            div()
                                .id(("list-batch-problem", i))
                                .role(Role::Link)
                                .aria_label(problem.label.clone())
                                .cursor_pointer()
                                .hover(|d| d.bg(rgb(theme::HOVER)))
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.emit(ListEvent::Open(kind, object.clone()))
                                }))
                                .child(format!("{} · {}", problem.label, problem.reason))
                        })),
                )
            })
    }
}
