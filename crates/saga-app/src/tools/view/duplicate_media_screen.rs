//! The Tools section: "Duplicate media" (`saga_usecases::duplicate_media`), a Saga addition on a mock-up the user approved. The groups first, each with the media that stays; a copy of the tree is made before anything changes.

use gpui::{ObjectFit, img};

use super::*;
use crate::media::thumbnails::Thumbnails;
use crate::tools::components::parts::{banner, card, card_title, small};
use crate::tools::model::duplicate_media::{
    Done, DuplicateMediaModel, Group, GroupKind as MediaKind, Item, look,
};

/// The colour of the frames drawn on an image.
const FRAME: u32 = 0xd9480f;
/// The width of the window that compares images, inside its margins.
const COMPARED: f32 = 1500.;
const GAP: f32 = 16.;
/// The rail of the sections, on the left of the window, which this screen does not cover.
const RAIL: f32 = 168.;
/// Around the comparison, and inside it.
const MARGIN: f32 = 24.;
const PADDING: f32 = 24.;

impl ToolsView {
    /// Show the groups, and read the files in the background: the thumbnails, the sizes, the images that look alike.
    pub(super) fn show_duplicate_media(
        &mut self,
        model: DuplicateMediaModel,
        cx: &mut Context<Self>,
    ) {
        let (paths, lines, images) = (model.paths.clone(), model.lines(), model.images.clone());
        self.duplicate_media = Some(model);
        self.media_search += 1;
        let search = self.media_search;
        cx.notify();
        let task = cx
            .background_executor()
            .spawn(async move { look(&paths, &Thumbnails::from_config(), &lines, &images) });
        cx.spawn(async move |this, cx| {
            let looked = task.await;
            let _ = this.update(cx, |this, cx| {
                // Another search began, or another tree is open.
                if this.media_search != search {
                    return;
                }
                let tree = this.tree.clone();
                if let Some(model) = &mut this.duplicate_media
                    && let Some(tree) = tree.tree(cx)
                {
                    model.show(&tree.db, looked);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn change_media(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut DuplicateMediaModel),
    ) {
        if let Some(model) = &mut self.duplicate_media {
            change(model);
        }
        cx.notify();
    }

    /// The images of a group are different: it goes, and does not come back.
    pub fn different_media(&mut self, group: usize, cx: &mut Context<Self>) {
        let media = self
            .duplicate_media
            .as_mut()
            .map(|model| model.take_off(group))
            .unwrap_or_default();
        self.request(vec![ToolRequest::MediaDifferent(media)], cx);
        cx.notify();
    }

    pub(super) fn render_duplicate_media(
        &self,
        info: &TreeInfo,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let tool = ToolId::DuplicateMedia;
        let running = self.running.as_ref().is_some_and(|r| r.tool == tool);
        let column = div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.render_heading(tool, None))
            .children(self.error_banner(tool));
        if running {
            return column.children(self.render_progress()).into_any_element();
        }
        if let Some(done) = &self.media_done {
            return column
                .child(self.render_media_done(done, info, cx))
                .into_any_element();
        }
        let intro = card("media-intro")
            .py_3()
            .child(div().text_size(px(15.)).child(tool.description()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(div().flex_1().min_w_0().child(muted(tr(
                        "Only the images are put together, never the records: two records on one view stay two. Nothing changes until you agree.",
                    ))))
                    .child(
                        button("media-search", tr("Search"), self.duplicate_media.is_none())
                            .flex_none()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.request(vec![ToolRequest::MediaSearch], cx)
                            })),
                    ),
            );
        let column = column.child(intro);
        let Some(model) = &self.duplicate_media else {
            return column.into_any_element();
        };
        let kind = model.kind;
        let tabs = [
            (MediaKind::Same, tr("Same image"), "media-tab-same"),
            (MediaKind::Alike, tr("To check"), "media-tab-alike"),
        ]
        .map(|(which, title, id)| {
            let count = if model.looking && which == MediaKind::Alike {
                "…".to_owned()
            } else {
                model.count(which).to_string()
            };
            chip(id, format!("{title} · {count}"), kind == which)
                .debug_selector(move || id.to_owned())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.change_media(cx, |model| model.kind = which)
                }))
        });
        let help = match kind {
            MediaKind::Same => tr(
                "The files are identical, even under different names. Choose the image that stays, or untick a group to leave it as it is.",
            ),
            MediaKind::Alike => tr(
                "These images look alike, but their files differ. None is ticked: look at them first.",
            ),
        };
        let column = column
            .child(div().flex().flex_wrap().gap_2().children(tabs))
            .child(muted(help));
        let mut shown = model
            .groups
            .iter()
            .enumerate()
            .filter(|(_, group)| group.kind == kind)
            .peekable();
        let none = shown.peek().is_none().then(|| {
            muted(if model.looking && kind == MediaKind::Alike {
                tr("Comparing the images…")
            } else {
                tr("No group here.")
            })
        });
        let groups: Vec<_> = shown
            .map(|(i, group)| self.render_media_group(i, group, model, cx))
            .collect();
        column
            .children(none)
            .children(groups)
            .child(self.render_media_total(model, info, cx))
            .into_any_element()
    }

    fn render_media_group(
        &self,
        i: usize,
        group: &Group,
        model: &DuplicateMediaModel,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let why = match group.kind {
            MediaKind::Same => {
                tr("%d times the same image").replace("%d", &group.items.len().to_string())
            }
            MediaKind::Alike => tr("Almost the same image, in different files"),
        };
        let titles = group.titles_differ();
        let items = group.items.iter().enumerate().map(|(k, item)| {
            let kept = k == group.kept;
            let state = if kept {
                tr("Stays")
            } else {
                tr("Put with %s").replace("%s", &group.items[group.kept].saga_id)
            };
            let small_text = |text: String| {
                div()
                    .text_size(px(12.))
                    .text_color(rgb(theme::MUTED))
                    .child(text)
            };
            div()
                .id(SharedString::from(format!("media-item-{i}-{k}")))
                .debug_selector(move || format!("media-item-{i}-{k}"))
                .role(Role::RadioButton)
                .aria_label(format!("{} {state}", item.saga_id))
                .w(px(236.))
                .flex()
                .flex_col()
                .gap_2()
                .p(px(10.))
                .rounded(px(12.))
                .border_2()
                .border_color(rgb(if kept { theme::ACCENT } else { theme::LINE }))
                .cursor_pointer()
                .hover(|d| d.bg(rgb(theme::HOVER)))
                .child(crate::ui::picture::thumbnail(
                    model.looked.thumbs.get(&item.line.handle).cloned(),
                    212.,
                    132.,
                ))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(radio(kept))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(14.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(state),
                        )
                        .child(muted(item.saga_id.clone())),
                )
                .when(titles && !item.line.title.is_empty(), |d| {
                    d.child(small_text(item.line.title.clone()))
                })
                .children(
                    item.uses()
                        .into_iter()
                        .map(|text| div().text_size(px(13.)).child(text)),
                )
                .child(small_text(item.file().to_owned()))
                .child(small_text(model.size_text(&item.line.handle)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.change_media(cx, |model| model.groups[i].kept = k)
                }))
        });
        card(format!("media-group-{i}"))
            .when(group.ticked, |d| d.border_color(rgb(theme::ACCENT)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        checkbox(format!("media-tick-{i}"), String::new(), group.ticked)
                            .aria_label(group.title())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.change_media(cx, |model| {
                                    let group = &mut model.groups[i];
                                    group.ticked = !group.ticked;
                                })
                            })),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(15.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(group.title()),
                            )
                            .child(muted(why)),
                    )
                    .child(
                        small(format!("media-compare-{i}"), tr("Compare large"))
                            .flex_none()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.change_media(cx, |model| model.compared = Some(i))
                            })),
                    )
                    .when(group.kind == MediaKind::Alike, |d| {
                        d.child(
                            small(format!("media-different-{i}"), tr("Different images"))
                                .flex_none()
                                .on_click(
                                    cx.listener(move |this, _, _, cx| this.different_media(i, cx)),
                                ),
                        )
                    }),
            )
            .child(div().flex().flex_wrap().gap_3().children(items))
            .child(banner(false, Some(tr("Afterwards")), group.after()))
            .into_any_element()
    }

    /// What is ticked, and the button that does it.
    fn render_media_total(
        &self,
        model: &DuplicateMediaModel,
        info: &TreeInfo,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let lists = model.lists();
        let extra: usize = lists.iter().map(|list| list.len() - 1).sum();
        let enabled = !lists.is_empty() && !info.readonly;
        let total = tr("Groups ticked: %(groups)d. Media too many: %(media)d.")
            .replace("%(groups)d", &lists.len().to_string())
            .replace("%(media)d", &extra.to_string());
        card("media-total").py_3().child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(14.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(total),
                        )
                        .child(muted(tr(
                            "A dated copy of the tree is made first. No file is deleted from your disk.",
                        ))),
                )
                .child(
                    button("media-merge", tr("Put together"), enabled)
                        .flex_none()
                        .when(!enabled, |d| d.opacity(0.45))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if enabled {
                                let step = ToolRequest::MediaMerge(lists.clone());
                                this.request(vec![step], cx);
                            }
                        })),
                ),
        )
    }

    fn render_media_done(
        &self,
        done: &Done,
        info: &TreeInfo,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let thumbs = self.duplicate_media.as_ref().map(|m| &m.looked.thumbs);
        let rows = done.groups.iter().enumerate().map(|(i, group)| {
            let media = group.media.clone();
            row()
                .child(crate::ui::picture::thumbnail(
                    thumbs.and_then(|t| t.get(&group.media).cloned()),
                    92.,
                    64.,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(14.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(group.title.clone()),
                        )
                        .child(muted(group.after.clone())),
                )
                .child(
                    small(format!("media-see-{i}"), tr("See the image"))
                        .flex_none()
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(ToolsEvent::ViewMedia(media.clone()))
                        })),
                )
        });
        let title = tr("Media put with another: %d").replace("%d", &done.count.to_string());
        let copy = tr("A copy of the tree as it was is in %s.")
            .replace("%s", &done.copy.display().to_string());
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .debug_selector(|| "media-done".to_owned())
                    .child(banner(false, Some(title), copy)),
            )
            .child(
                card("media-results")
                    .children(rows)
                    .child(muted(tr(
                        "Their files are still on your disk, and the tree no longer uses them. “Tidy the files” can put aside those Saga had made.",
                    ))),
            )
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(
                        button("media-undo", tr("Undo it all"), false)
                            .when(info.readonly, |d| d.opacity(0.45))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.media_done = None;
                                cx.emit(ToolsEvent::Undo);
                                this.request(vec![ToolRequest::MediaSearch], cx);
                            })),
                    )
                    .child(
                        button("media-files", ToolId::Files.name(), false).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.open(ToolId::Files, cx);
                                this.request(vec![ToolRequest::FilesPreview], cx);
                            },
                        )),
                    )
                    .child(
                        button("media-again", tr("Search again"), false).on_click(cx.listener(
                            |this, _, _, cx| this.request(vec![ToolRequest::MediaSearch], cx),
                        )),
                    ),
            )
    }

    /// The images of a group side by side, large, with the frames drawn on them; over the whole section.
    pub(super) fn render_media_compared(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        if self.screen != Screen::Tool(ToolId::DuplicateMedia) || self.media_done.is_some() {
            return None;
        }
        let model = self.duplicate_media.as_ref()?;
        let i = model.compared?;
        let group = model.groups.get(i)?;
        let alike = group.kind == MediaKind::Alike;
        let columns = group.items.len().min(3) as f32;
        // As large as the window allows: the rail, the margins, the texts under the images and the buttons.
        let view = window.viewport_size();
        let room = f32::from(view.width) - RAIL - 2. * (MARGIN + PADDING);
        let whole = room.clamp(480., COMPARED);
        let width = ((whole - GAP * (columns - 1.)) / columns).floor();
        let height = (f32::from(view.height) - 420.).max(240.);
        let note = if alike {
            tr(
                "The frames go to the same place of the image that stays. If one of the two is cropped or turned, choose “Different images”.",
            )
        } else {
            tr(
                "The files are identical. A frame drawn on several is kept once; two different frames are both kept.",
            )
        };
        let items: Vec<_> = group
            .items
            .iter()
            .map(|item| self.render_media_large(item, model, width, height))
            .collect();
        let close = |this: &mut Self, cx: &mut Context<Self>| {
            this.change_media(cx, |model| model.compared = None)
        };
        Some(
            div()
                .id("media-scrim")
                .absolute()
                .inset_0()
                .occlude()
                .bg(gpui::rgba(0x16201f8c))
                .flex()
                .flex_col()
                .items_center()
                .p(px(MARGIN))
                .child(
                    div()
                        .id("media-compared")
                        .debug_selector(|| "media-compared".to_owned())
                        .role(Role::Dialog)
                        .aria_label(group.title())
                        .w(px(whole + 2. * PADDING))
                        .max_w_full()
                        .max_h_full()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .p(px(PADDING))
                        .rounded(px(16.))
                        .bg(rgb(theme::PANEL))
                        .shadow_lg()
                        .child(card_title(group.title()))
                        // The images scroll, so that the buttons are always in sight.
                        .child(
                            div()
                                .id("media-large")
                                .flex_initial()
                                .min_h_0()
                                .overflow_y_scroll()
                                .child(div().flex().flex_wrap().gap(px(GAP)).children(items)),
                        )
                        .child(muted(note))
                        .child(
                            div()
                                .flex()
                                .justify_end()
                                .gap_3()
                                .child(
                                    button("media-close", tr("Close"), false).on_click(
                                        cx.listener(move |this, _, _, cx| close(this, cx)),
                                    ),
                                )
                                .when(alike, |d| {
                                    d.child(
                                        button(
                                            "media-say-different",
                                            tr("Different images"),
                                            false,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.different_media(i, cx)
                                            }),
                                        ),
                                    )
                                    .child(
                                        button("media-say-same", tr("It is the same image"), true)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.change_media(cx, |model| {
                                                    model.compared = None;
                                                    model.groups[i].ticked = true;
                                                })
                                            })),
                                    )
                                }),
                        ),
                ),
        )
    }

    fn render_media_large(
        &self,
        item: &Item,
        model: &DuplicateMediaModel,
        width: f32,
        height: f32,
    ) -> gpui::AnyElement {
        let (w, h) = match model.looked.sizes.get(&item.line.handle) {
            Some((w, h, _)) if *w > 0 && *h > 0 => (*w as f32, *h as f32),
            _ => (3., 2.),
        };
        // Whole in its column, and no higher than wide enough to see both without scrolling.
        let scale = (width / w).min(height / h);
        let (w, h) = (w * scale, h * scale);
        let frames = item.frames.iter().map(|r| {
            let part = |a: i32, b: i32, whole: f32| px((b - a) as f32 / 100. * whole);
            div()
                .absolute()
                .left(part(0, r[0], w))
                .top(part(0, r[1], h))
                .w(part(r[0], r[2], w))
                .h(part(r[1], r[3], h))
                .border(px(3.))
                .rounded(px(4.))
                .border_color(rgb(FRAME))
        });
        div()
            .w(px(width))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .relative()
                    .w(px(w))
                    .h(px(h))
                    .bg(rgb(0xefe8da))
                    .children(
                        model
                            .picture(item)
                            .map(|path| img(path).size_full().object_fit(ObjectFit::Fill)),
                    )
                    .children(frames),
            )
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(item.saga_id.clone()),
            )
            .child(muted(model.size_text(&item.line.handle)))
            .children(
                item.uses()
                    .into_iter()
                    .map(|text| div().text_size(px(13.)).child(text)),
            )
            .into_any_element()
    }
}

/// The mark of the one that stays.
fn radio(on: bool) -> gpui::Div {
    div()
        .size(px(16.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .border_1()
        .border_color(rgb(if on { theme::ACCENT } else { 0xb9c2bd }))
        .when(on, |d| {
            d.child(div().size(px(8.)).rounded_full().bg(rgb(theme::ACCENT)))
        })
}
