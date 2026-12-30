//! The document view: what is said of the media beside the image, and the strip of the other pages.

use gpui::prelude::*;
use gpui::{Context, FontWeight, Role, SharedString, div, px, rgb, rgba};
use saga_db::dbconst::ObjKey;
use saga_model::baseobj::Handle;

use crate::i18n::{gramps, tr};
use crate::media::document_view::{
    ASIDE, DocumentEvent, DocumentView, DrawTarget, GROUND, GROUND_TEXT,
};
use crate::media::record_text;
use crate::records::list::components::record_card::record_card;
use crate::ui::form::small_button;
use crate::ui::picture::thumbnail;
use crate::ui::{fonts, theme};

impl DocumentView {
    pub(super) fn render_strip(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut strip = div()
            .absolute()
            .bottom(px(14.))
            .left_0()
            .right_0()
            .flex()
            .justify_center();
        let mut row = div()
            .flex()
            .gap_2()
            .p_2()
            .rounded(px(12.))
            .bg(rgba(0x16201fd9))
            // Over the stage, as the arrows.
            .occlude();
        let shown = super::strip_of(self.strip.len(), self.index);
        for (i, line) in self.strip.iter().enumerate() {
            if !shown.contains(&i) {
                continue;
            }
            let current = i == self.index;
            // The page of the open record: "View 4".
            let page = self.page_name(&line.handle, cx);
            row = row.child(
                div()
                    .id(SharedString::from(format!("document-strip-{i}")))
                    .role(Role::Button)
                    .aria_label(line.title.clone())
                    .rounded(px(7.))
                    .border_2()
                    .border_color(rgb(if current { 0x7fd1c4 } else { GROUND }))
                    .when(!current, |d| d.opacity(0.6))
                    .cursor_pointer()
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.leave(DocumentEvent::Show(i), cx)),
                    )
                    .child(thumbnail(
                        self.strip_thumbs.get(i).cloned().flatten(),
                        64.,
                        46.,
                    ))
                    .children(page.map(|name| {
                        div()
                            .text_size(px(11.))
                            .text_center()
                            .text_color(rgb(GROUND_TEXT))
                            .child(name)
                    })),
            );
        }
        strip = strip.child(row);
        strip
    }

    /// The name of an image among those of the record whose card is open, when it has several.
    fn page_name(&self, media: &str, cx: &gpui::App) -> Option<String> {
        let opened = self.cards.read(cx).opened()?;
        let pages = &self.document.citations.get(opened)?.record.as_ref()?.pages;
        let mut pages = pages.iter().filter(|_| pages.len() > 1);
        pages.find(|p| p.media == media).map(|p| p.name.clone())
    }

    /// The name of an object, which a click opens. An object that only has an editor is plain text in a tree that cannot be written.
    pub(super) fn object_link(
        &self,
        id: String,
        text: String,
        (key, handle): (ObjKey, Handle),
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let opens = self.writable || matches!(key, ObjKey::Person | ObjKey::Family | ObjKey::Event);
        div()
            .id(SharedString::from(id.clone()))
            .debug_selector(move || id)
            .text_size(px(14.))
            .font_weight(FontWeight::MEDIUM)
            .when(opens, |d| {
                d.role(Role::Link)
                    .aria_label(text.clone())
                    .text_color(rgb(theme::ACCENT))
                    .cursor_pointer()
                    .hover(|d| d.underline())
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(DocumentEvent::Open(key, handle.clone()))
                    }))
            })
            .child(text)
    }

    pub(super) fn render_aside(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let cap = |text: String| {
            div()
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::MUTED))
                .child(text.to_uppercase())
        };
        let doc = &self.document;
        let mut body = div()
            .id("document-info")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px_5()
            .py_4()
            .flex()
            .flex_col()
            .gap_5();

        if doc.records().next().is_some() {
            body = body.child(self.cards.clone());
        }

        // Sources and citations: those of the image itself, the records are above.
        let mut sources = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(cap(tr("Source and citation")));
        if doc.citations.is_empty() {
            sources = sources.child(
                div()
                    .text_size(px(13.))
                    .text_color(rgb(theme::MUTED))
                    .child(tr("No source.")),
            );
        }
        let levels = crate::records::editor::choices::confidence_labels();
        let own = doc.citations.iter().enumerate();
        for (i, citation) in own.filter(|(_, c)| c.record.is_none()) {
            let level = usize::try_from(citation.line.confidence)
                .ok()
                .and_then(|l| levels.get(l).cloned())
                .unwrap_or_default();
            sources = sources.child(
                div()
                    .flex()
                    .flex_col()
                    .child(self.object_link(
                        format!("document-citation-{i}"),
                        citation.line.text.clone(),
                        (ObjKey::Citation, citation.handle.clone()),
                        cx,
                    ))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(theme::MUTED))
                            .child(format!(
                                "{} · {}: {level}",
                                citation.saga_id,
                                gramps("Confidence")
                            )),
                    )
                    .child(
                        div()
                            .pt_2()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .children(Self::render_open(i, citation))
                            .children(self.render_take_off(i, citation, cx)),
                    ),
            );
            for (j, card) in citation.subjects.iter().enumerate() {
                let (key, handle) = card.target.clone();
                sources = sources.child(
                    record_card(format!("document-subject-{i}-{j}"), card).on_click(cx.listener(
                        move |_, _, _, cx| cx.emit(DocumentEvent::Open(key, handle.clone())),
                    )),
                );
            }
        }
        if doc.citations.is_empty() || doc.citations.iter().any(|c| c.record.is_none()) {
            body = body.child(sources);
        }

        // The people on the document.
        let frame_person = self.context_person.clone().filter(|(h, _)| {
            let mut there = doc.people.iter().flat_map(|p| p.cards());
            self.writable && !there.any(|card| &card.handle == h)
        });
        // The cards of the records say who is on them.
        let cards = doc.records().next().is_some();
        let alone = (0..doc.people.len()).any(|i| !doc.on_a_record(i));
        let shown = !cards || alone || frame_person.is_some();
        let mut people = div().flex().flex_col().gap_1().child(
            div()
                .flex()
                // A long name goes under the title, not out of the panel.
                .flex_wrap()
                .gap_x_3()
                .justify_between()
                .items_baseline()
                .child(cap(tr("People on the document")))
                .when_some(
                    frame_person.filter(|_| doc.image_path().is_some()),
                    |d, (handle, name)| {
                        d.child(
                            small_button("document-frame", tr("+ Frame %s").replace("%s", &name))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.start_drawing(DrawTarget::New(handle.clone()), cx)
                                })),
                        )
                    },
                ),
        );
        if doc.people.is_empty() {
            people = people.child(
                div()
                    .text_size(px(13.))
                    .text_color(rgb(theme::MUTED))
                    .child(tr("Nobody refers to this document.")),
            );
        }
        let people_there = doc.people.iter().enumerate();
        for (i, person) in people_there.filter(|(i, _)| !doc.on_a_record(*i)) {
            let selected = self.selected == Some(i);
            let names = person.cards().enumerate().map(|(n, card)| {
                let handle = card.handle.clone();
                let id = if n == 0 {
                    format!("document-person-name-{i}")
                } else {
                    format!("document-person-spouse-{i}")
                };
                div()
                    .id(SharedString::from(id))
                    .role(Role::Link)
                    .text_size(px(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .cursor_pointer()
                    .hover(|d| d.underline())
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(DocumentEvent::OpenPerson(handle.clone()))
                    }))
                    .child(card.name.clone())
            });
            let names = div().flex_1().min_w_0().children(names);
            let can_draw = self.writable && doc.image_path().is_some();
            people = people.child(
                div()
                    .id(SharedString::from(format!("document-person-{i}")))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1p5()
                    .rounded(px(9.))
                    .when(selected, |d| d.bg(rgb(theme::ACCENT_TINT)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected = Some(i);
                        cx.notify();
                    }))
                    .child(
                        div()
                            .size(px(10.))
                            .rounded(px(3.))
                            .border_2()
                            .border_color(rgb(if person.rect.is_some() {
                                theme::ACCENT
                            } else {
                                theme::LINE
                            })),
                    )
                    .child(names)
                    .when(can_draw, |d| {
                        let label = if person.rect.is_some() {
                            tr("Redraw region")
                        } else {
                            tr("Draw region")
                        };
                        d.child(small_button(format!("document-draw-{i}"), label).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.start_drawing(DrawTarget::Person(i), cx)
                            }),
                        ))
                    })
                    .when(!can_draw, |d| {
                        d.child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgb(theme::MUTED))
                                .child(if person.rect.is_some() {
                                    tr("Region drawn")
                                } else {
                                    tr("No region")
                                }),
                        )
                    }),
            );
        }
        body = body.when(shown, |d| d.child(people));

        // The transcription of the image: with a record, each has its own.
        let records = doc.records().count();
        let note = doc.transcription.clone();
        if records == 0 || note.is_some() {
            let read = self.writable && records == 0 && doc.image_path().is_some();
            body = body.child(
                div()
                    .id("document-transcription")
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .gap_3()
                            .items_baseline()
                            .child(cap(tr("Transcription")))
                            .child(div().flex_1())
                            .when(read, |d| {
                                d.child(
                                    small_button("document-read", tr("Read the handwriting"))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.open_reading(None, window, cx)
                                        })),
                                )
                            })
                            .when_some(note.clone().filter(|_| self.writable), |d, text| {
                                let handle = text.note;
                                d.child(small_button("document-edit-note", tr("Edit")).on_click(
                                    cx.listener(move |_, _, _, cx| {
                                        cx.emit(DocumentEvent::EditNote(handle.clone()))
                                    }),
                                ))
                            }),
                    )
                    // Kept with the image before the transcriptions were with the records.
                    .when(records > 0, |d| {
                        d.child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgb(theme::MUTED))
                                .child(tr("Not yet with a record.")),
                        )
                        .when(self.writable, |d| {
                            d.child(
                                small_button("document-tidy", tr("Tidy the transcriptions…"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.leave(DocumentEvent::TidyTranscriptions, cx)
                                    })),
                            )
                        })
                    })
                    .child(match note {
                        Some(text) => record_text::preview(&text, false).child(
                            record_text::open_button("document-open-text").on_click(
                                cx.listener(|this, _, window, cx| this.open_text(None, window, cx)),
                            ),
                        ),
                        None => div()
                            .text_size(px(13.))
                            .text_color(rgb(theme::MUTED))
                            .child(tr("No transcription.")),
                    }),
            );
        }

        if !doc.used_by.is_empty() {
            let mut uses = div().flex().flex_col().gap_2().child(cap(tr("Used by")));
            for (i, line) in doc.used_by.iter().enumerate() {
                let Some(target) = line.target.clone() else {
                    continue;
                };
                uses = uses.child(
                    div()
                        .flex()
                        .flex_col()
                        .child(self.object_link(
                            format!("document-use-{i}"),
                            line.text.clone(),
                            target,
                            cx,
                        ))
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgb(theme::MUTED))
                                .child(line.note.clone()),
                        ),
                );
            }
            body = body.child(uses);
        }

        div()
            .id("document-aside")
            .role(Role::Complementary)
            .aria_label(tr("About the document"))
            .w(px(ASIDE))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(0xfbfbf9))
            .text_color(rgb(theme::INK))
            .child(
                div()
                    .px_5()
                    .pt_5()
                    .pb_4()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .border_b_1()
                    .border_color(rgb(theme::LINE))
                    .child(cap(tr("Document")))
                    .child(
                        div()
                            .font_family(fonts::TITLE)
                            .text_size(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(doc.title.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(rgb(theme::MUTED))
                            .child(doc.details()),
                    ),
            )
            .child(body)
            .child(
                div()
                    .px_5()
                    .py_3()
                    .border_t_1()
                    .border_color(rgb(theme::LINE))
                    .flex()
                    .gap_2()
                    .when(self.writable, |d| {
                        let media = doc.handle.clone();
                        d.child(
                            crate::ui::form::button(
                                "document-edit-media",
                                tr("Edit the media"),
                                false,
                            )
                            .debug_selector(|| "document-edit-media".to_owned())
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.leave(
                                        DocumentEvent::Open(ObjKey::Media, media.clone()),
                                        cx,
                                    )
                                },
                            )),
                        )
                    })
                    .child(
                        crate::ui::form::button("document-back", self.back_label.clone(), true)
                            .flex_1()
                            .text_center()
                            .on_click(
                                cx.listener(|this, _, _, cx| this.leave(DocumentEvent::Close, cx)),
                            ),
                    ),
            )
    }
}
