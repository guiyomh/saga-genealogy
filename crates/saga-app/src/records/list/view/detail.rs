//! The detail panel of the row selected.

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, FontWeight, ObjectFit, Role, SharedString, div, img, px, rgb, svg,
};
use gpui_component::input::Input;
use saga_db::dbconst::ObjKey;

use crate::i18n::tr;
use crate::records::list::components::record_card::record_card;
use crate::records::list::model::{Detail, RecordCard};
use crate::records::list::view::{ListEvent, ListView};
use crate::ui::form::button;
use crate::ui::selectable::selectable;
use crate::ui::{fonts, theme};

impl ListView {
    pub(super) fn render_detail(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.model.key() == ObjKey::Media && !self.state.checked.is_empty() {
            return self.render_ticked_media(cx);
        }
        let Some(detail) = &self.detail else {
            return div().into_any_element();
        };
        let handle = self.selected.clone().unwrap_or_default();
        if let Some(record) = &detail.record {
            return self.render_record(detail, record, &handle, cx);
        }
        if let Some(media) = &detail.media {
            return self.render_media(detail, media, &handle, cx);
        }
        let mut panel = div()
            .id("list-detail")
            .role(Role::Complementary)
            .aria_label(detail.title.clone())
            .w(px(340.))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap_4()
            .p_5()
            .overflow_y_scroll()
            .bg(rgb(theme::PANEL))
            .border_l_1()
            .border_color(rgb(theme::LINE))
            .child(
                div()
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::ACCENT))
                    .child(if detail.id.is_empty() {
                        detail.kind.to_uppercase()
                    } else {
                        format!("{} · {}", detail.kind.to_uppercase(), detail.id)
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .font_family(fonts::TITLE)
                            .text_size(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::INK))
                            .child(selectable("detail-title", detail.title.clone())),
                    )
                    .when(!detail.subtitle.is_empty(), |d| {
                        d.child(
                            div()
                                .text_size(px(13.))
                                .text_color(rgb(theme::MUTED))
                                .child(selectable("detail-subtitle", detail.subtitle.clone())),
                        )
                    }),
            );
        for (f, (label, value)) in detail.fields.iter().enumerate() {
            panel = panel.child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(theme::MUTED))
                            .child(label.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(rgb(theme::INK))
                            .child(selectable(format!("detail-field-{f}"), value.clone())),
                    ),
            );
        }
        panel = panel.children(self.render_image(detail, cx));
        panel = panel.children(self.render_download(detail, cx));
        panel = panel.children(self.render_links(detail));
        if let Some((lat, long)) = detail.map {
            panel = panel.child(self.render_map(lat, long, &detail.title, cx));
        }
        panel = panel.children(self.render_sections(detail, cx));
        panel = panel.children(self.render_actions(&handle, cx));
        panel.into_any_element()
    }

    /// The image of the detail, which opens its media object.
    pub(super) fn render_image(
        &self,
        detail: &Detail,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if let Some((path, media)) = detail.image.clone() {
            return Some(
                div()
                    .id("detail-image")
                    .debug_selector(|| "detail-image".to_owned())
                    .role(Role::Button)
                    .aria_label(detail.title.clone())
                    .w_full()
                    .h(px(380.))
                    .flex_none()
                    .rounded(px(8.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(rgb(theme::LINE))
                    .bg(rgb(theme::HOVER))
                    .cursor_pointer()
                    .child(img(path).size_full().object_fit(ObjectFit::Contain))
                    .on_click(
                        cx.listener(move |_, _, _, cx| cx.emit(ListEvent::View(media.clone()))),
                    )
                    .into_any_element(),
            );
        }
        None
    }

    /// "Download the record's image".
    fn render_download(&self, detail: &Detail, cx: &mut Context<Self>) -> Option<AnyElement> {
        if let Some(link) = detail.download.clone().filter(|_| self.writable) {
            let citation = self.selected.clone().unwrap_or_default();
            let busy = self.downloading;
            return Some(
                button(
                    "detail-download",
                    if busy {
                        tr("Downloading…")
                    } else {
                        tr("Download the record's image")
                    },
                    false,
                )
                .when(!busy, |b| {
                    b.on_click(cx.listener(move |this, _, _, cx| {
                        this.downloading = true;
                        cx.emit(ListEvent::DownloadImage(citation.clone(), link.clone()));
                        cx.notify();
                    }))
                })
                .into_any_element(),
            );
        }
        None
    }

    /// The web links of the detail.
    pub(super) fn render_links(&self, detail: &Detail) -> Vec<AnyElement> {
        let mut found = Vec::new();
        for (k, link) in detail.links.iter().enumerate() {
            let url = link.clone();
            let selector = format!("detail-link-{k}");
            found.push(
                div()
                    .id(SharedString::from(selector.clone()))
                    .debug_selector(move || selector.clone())
                    .role(Role::Link)
                    .aria_label(link.clone())
                    .text_size(px(13.))
                    .text_color(rgb(theme::ACCENT))
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .hover(|d| d.underline())
                    .child(format!("↗ {link}"))
                    .on_click(move |_, _, cx| cx.open_url(&url))
                    .into_any_element(),
            );
        }
        found
    }

    /// The sections of the detail, each with its lines.
    pub(super) fn render_sections(
        &self,
        detail: &Detail,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut found = Vec::new();
        for (s, section) in detail.sections.iter().enumerate() {
            let title = match section.count {
                Some(n) => format!("{} · {n}", section.title),
                None => section.title.clone(),
            };
            found.push(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::MUTED))
                            .child(title.to_uppercase()),
                    )
                    .children(section.lines.iter().enumerate().map(|(l, line)| {
                        let target = line.target.clone();
                        let row = div()
                            .id(SharedString::from(format!("detail-{s}-{l}")))
                            .debug_selector(move || format!("detail-{s}-{l}"))
                            .flex()
                            .flex_wrap()
                            .gap_1()
                            .text_size(px(13.))
                            .child(
                                div()
                                    .text_color(rgb(if target.is_some() {
                                        theme::ACCENT
                                    } else {
                                        theme::INK
                                    }))
                                    .when(target.is_some(), |d| d.hover(|d| d.underline()))
                                    .child(line.text.clone()),
                            )
                            .when(!line.note.is_empty(), |d| {
                                d.child(
                                    div()
                                        .text_color(rgb(theme::MUTED))
                                        .child(format!("· {}", line.note)),
                                )
                            })
                            .when_some(target, |d, (key, handle)| {
                                d.cursor_pointer().on_click(cx.listener(move |_, _, _, cx| {
                                    cx.emit(ListEvent::Open(key, handle.clone()))
                                }))
                            });
                        div().flex().flex_col().child(row).children(
                            line.links
                                .iter()
                                .enumerate()
                                .map(|(k, (label, (key, handle)))| {
                                    let (key, handle) = (*key, handle.clone());
                                    let selector = format!("detail-{s}-{l}-link-{k}");
                                    div()
                                        .id(SharedString::from(selector.clone()))
                                        .debug_selector(move || selector.clone())
                                        .role(Role::Link)
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .pl_3()
                                        .text_size(px(12.))
                                        .text_color(rgb(theme::ACCENT))
                                        .cursor_pointer()
                                        .hover(|d| d.underline())
                                        .child(
                                            svg()
                                                .path(crate::ui::assets::icon(
                                                    if key == ObjKey::Family {
                                                        "family"
                                                    } else {
                                                        "person"
                                                    },
                                                ))
                                                .size(px(12.))
                                                .flex_none()
                                                .text_color(rgb(theme::MUTED)),
                                        )
                                        .child(label.clone())
                                        .on_click(cx.listener(move |_, _, _, cx| {
                                            cx.emit(ListEvent::Open(key, handle.clone()))
                                        }))
                                }),
                        )
                    }))
                    .into_any_element(),
            );
        }
        found
    }

    /// Edit and Delete.
    pub(super) fn render_actions(
        &self,
        handle: &str,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let handle = handle.to_owned();
        let key = self.row_key(&handle);
        let group = self.selected_row().is_some_and(|r| r.group);
        if self.writable && !handle.is_empty() && !group {
            let delete = handle.clone();
            return Some(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        button("detail-edit", tr("Edit"), false).on_click(cx.listener(
                            move |_, _, _, cx| cx.emit(ListEvent::Open(key, handle.clone())),
                        )),
                    )
                    .child(
                        button("detail-delete", tr("Delete"), false).on_click(cx.listener(
                            move |_, _, _, cx| cx.emit(ListEvent::Delete(key, delete.clone())),
                        )),
                    )
                    .into_any_element(),
            );
        }
        None
    }

    /// The panel of a citation: the image of the record, what it is about, its number and view, the archive's page, who it concerns and its source; the rest is folded under "Details" (a Saga addition).
    fn render_record(
        &self,
        detail: &Detail,
        record: &RecordCard,
        handle: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tag = |text: String| {
            div()
                .px_3()
                .py_1()
                .rounded_full()
                .border_1()
                .border_color(rgb(theme::LINE))
                .text_size(px(12.))
                .text_color(rgb(theme::INK))
                .child(text)
        };
        let writable = self.writable;
        let number_text = match &record.number {
            Some(number) => saga_usecases::labels::record_number(number),
            None => tr("+ record no."),
        };
        let number = tag(number_text.clone())
            .id("record-number")
            .debug_selector(|| "record-number".to_owned())
            .role(Role::Button)
            .aria_label(number_text)
            .border_color(rgb(theme::ACCENT))
            .text_color(rgb(theme::ACCENT))
            .when(record.number.is_some(), |d| {
                d.bg(rgb(theme::ACCENT_TINT))
                    .font_weight(FontWeight::SEMIBOLD)
            })
            .when(record.number.is_none(), |d| d.border_dashed())
            .when(writable, |d| {
                d.cursor_pointer()
                    .on_click(cx.listener(|this, _, window, cx| this.edit_number(window, cx)))
            });
        let mut tags = div().flex().flex_wrap().gap_2();
        if record.number.is_some() || writable {
            tags = tags.child(number);
        }
        tags = tags.children(record.tags.iter().cloned().map(tag));
        let mut panel = div()
            .id("list-detail")
            .role(Role::Complementary)
            .aria_label(detail.title.clone())
            .w(px(340.))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap_3()
            .p_5()
            .overflow_y_scroll()
            .bg(rgb(theme::PANEL))
            .border_l_1()
            .border_color(rgb(theme::LINE))
            .children(self.render_image(detail, cx))
            .child(
                div()
                    .font_family(fonts::TITLE)
                    .text_size(px(18.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::INK))
                    .child(selectable("detail-title", detail.title.clone())),
            )
            .child(tags);
        if self.number_open {
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.number_input)),
                    )
                    .child(
                        button("record-number-save", tr("Save"), true)
                            .flex_none()
                            .on_click(cx.listener(|this, _, _, cx| this.save_number(cx))),
                    ),
            );
        }
        if let Some(link) = detail.links.first() {
            let url = link.clone();
            panel = panel.child(
                button(
                    "record-open",
                    format!("{} ↗", tr("See at the archives")),
                    false,
                )
                .on_click(move |_, _, cx| cx.open_url(&url)),
            );
        }
        match detail.image.clone().filter(|_| self.writable) {
            Some((_, media)) => {
                let citation = handle.to_owned();
                panel = panel.child(div().flex().child(
                    button("detail-read", tr("Read the handwriting"), false).on_click(cx.listener(
                        move |_, _, _, cx| {
                            cx.emit(ListEvent::ReadImage(media.clone(), citation.clone()))
                        },
                    )),
                ));
            }
            None if detail.image.is_none() => {
                panel = panel.children(self.render_download(detail, cx));
            }
            None => {}
        }
        for (index, card) in record.cards.iter().enumerate() {
            let (key, target) = card.target.clone();
            panel = panel.child(record_card(format!("record-card-{index}"), card).on_click(
                cx.listener(move |_, _, _, cx| cx.emit(ListEvent::Open(key, target.clone()))),
            ));
        }
        let open = self.details_open;
        panel = panel.child(
            div()
                .id("record-details")
                .debug_selector(|| "record-details".to_owned())
                .role(Role::Button)
                .aria_label(tr("Details"))
                .flex()
                .justify_between()
                .pt_3()
                .border_t_1()
                .border_color(rgb(theme::LINE))
                .text_size(px(13.))
                .text_color(rgb(theme::MUTED))
                .cursor_pointer()
                .child(format!("{} · {}", tr("Details"), detail.id))
                .child(if open { "▾" } else { "▸" })
                .on_click(cx.listener(|this, _, _, cx| {
                    this.details_open = !this.details_open;
                    cx.notify();
                })),
        );
        if open {
            panel = panel
                .children(self.render_sections(detail, cx))
                .children(self.render_links(detail));
            if detail.image.is_some() {
                panel = panel.children(self.render_download(detail, cx));
            }
        }
        panel
            .children(self.render_actions(handle, cx))
            .into_any_element()
    }
}
