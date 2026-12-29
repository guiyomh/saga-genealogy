//! The document view: "Records on this image", a card for each citation the media is the image of, with its page, its number, its frame and its transcription. A Saga addition (`port/notes.md`): a register's view has several records, and Gramps shows neither on the media.

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, Role, SharedString, Window, div, px, rgb,
};
use gpui_component::input::{Input, InputState};
use saga_db::dbconst::ObjKey;
use saga_model::baseobj::Handle;

use crate::i18n::tr;
use crate::media::document::{DocCitation, DocRecord};
use crate::media::document_view::aside::text_box;
use crate::media::document_view::{DocumentEvent, DocumentView, DrawTarget};
use crate::ui::form::{button, label, link, text_input, value};
use crate::ui::theme;

/// The page and the number of a record, being typed.
pub(super) struct Fields {
    citation: Handle,
    /// The page of the citation when the fields were filled.
    written: String,
    place: Entity<InputState>,
    number: Entity<InputState>,
}

impl DocumentView {
    /// The fields of the records shown: those of a record whose page changed in the tree are filled again.
    pub(super) fn sync_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.document.records();
        let same = shown
            .map(|(_, c, r)| (&c.handle, &r.written))
            .eq(self.fields.iter().map(|f| (&f.citation, &f.written)));
        if same {
            return;
        }
        let mut before = std::mem::take(&mut self.fields);
        let records: Vec<_> = self
            .document
            .records()
            .map(|(_, c, r)| (c.handle.clone(), r.written.clone(), r.page.clone()))
            .collect();
        for (citation, written, page) in records {
            let kept = before
                .iter()
                .position(|f| f.citation == citation && f.written == written);
            self.fields.push(match kept {
                Some(i) => before.swap_remove(i),
                None => Fields {
                    citation,
                    written,
                    place: text_input(window, cx, &page.place, tr("view 122")),
                    number: text_input(
                        window,
                        cx,
                        page.number.as_deref().unwrap_or_default(),
                        String::new(),
                    ),
                },
            });
        }
    }

    /// The pages and numbers typed that the tree does not have.
    pub(super) fn changes(&self, cx: &App) -> Vec<(Handle, String, String)> {
        let of = |f: &Fields| {
            let (place, number) = (value(&f.place, cx), value(&f.number, cx));
            let mut records = self.document.records();
            let (_, _, record) = records.find(|(_, c, _)| c.handle == f.citation)?;
            let changed = record.written == f.written
                && (record.page.place != place.trim()
                    || record.page.number.as_deref().unwrap_or_default() != number.trim());
            changed.then(|| (f.citation.clone(), place, number))
        };
        self.fields.iter().filter_map(of).collect()
    }

    /// Whether leaving would lose a page or a number.
    pub fn is_changed(&self, cx: &App) -> bool {
        !self.changes(cx).is_empty()
    }

    /// Type the page and the number of the record at `index` of the cards; for the tests.
    pub fn type_record(
        &mut self,
        index: usize,
        place: &str,
        number: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sync_fields(window, cx);
        for (field, text) in [
            (&self.fields[index].place, place),
            (&self.fields[index].number, number),
        ] {
            field.update(cx, |state, cx| state.set_value(text.to_owned(), window, cx));
        }
    }

    /// Keep the pages and numbers typed.
    pub fn save_records(&mut self, cx: &mut Context<Self>) {
        let changes = self.changes(cx);
        if !changes.is_empty() {
            cx.emit(DocumentEvent::SaveRecords(changes));
        }
    }

    /// The cards of the records; none for an image no citation refers to.
    pub(super) fn render_records(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let several = self.document.records().count() > 1;
        let cards: Vec<_> = self
            .document
            .records()
            .map(|(i, citation, record)| self.render_record(i, citation, record, several, cx))
            .collect();
        if cards.is_empty() {
            return None;
        }
        let changed = self.is_changed(cx);
        let asking = changed && self.leaving.is_some();
        Some(
            div()
                .id("document-records")
                .role(Role::Group)
                .aria_label(tr("Records on this image"))
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::MUTED))
                        .child(tr("Records on this image").to_uppercase()),
                )
                .when(asking, |d| d.child(self.render_question(cx)))
                .children(cards)
                .when(changed && !asking, |d| {
                    d.child(
                        div().flex().child(
                            button("document-save-records", tr("Save"), true)
                                .debug_selector(|| "document-save-records".to_owned())
                                .on_click(cx.listener(|this, _, _, cx| this.save_records(cx))),
                        ),
                    )
                })
                .when(self.writable && self.document.image_path().is_some(), |d| {
                    d.child(
                        link(
                            "document-another-record",
                            format!("+ {}", tr("Another record on this view")),
                        )
                        .debug_selector(|| "document-another-record".to_owned())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.leave(DocumentEvent::AnotherRecord, cx)
                        })),
                    )
                })
                .into_any_element(),
        )
    }

    /// Asked before a page or a number typed is lost.
    fn render_question(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let text = tr("The pages and numbers typed are not saved.");
        div()
            .id("document-unsaved")
            .role(Role::Alert)
            .aria_label(text.clone())
            .p_3()
            .rounded_md()
            .bg(rgb(theme::ACCENT_TINT))
            .flex()
            .flex_col()
            .gap_2()
            .text_sm()
            .child(text)
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        button("document-save-records", tr("Save"), true)
                            .on_click(cx.listener(|this, _, _, cx| this.save_records(cx))),
                    )
                    .child(
                        button("document-discard-records", tr("Discard"), false).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.fields.clear();
                                if let Some(event) = this.leaving.take() {
                                    cx.emit(event);
                                }
                                cx.notify();
                            }),
                        ),
                    ),
            )
    }

    /// "Take off this image", on a citation that has it.
    pub(super) fn render_take_off(
        &self,
        i: usize,
        citation: &DocCitation,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let handle = citation.handle.clone();
        let id = format!("document-take-off-{i}");
        let shown = self.writable && citation.has_image;
        shown.then(|| {
            link(id.clone(), tr("Take off this image"))
                .debug_selector(move || id)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.leave(DocumentEvent::TakeOff(handle.clone()), cx)
                }))
                .into_any_element()
        })
    }

    fn render_record(
        &self,
        i: usize,
        citation: &DocCitation,
        record: &DocRecord,
        several: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = |name: &str| SharedString::from(format!("document-record-{name}-{i}"));
        let frame = self.document.frame_of(i);
        let selected = several && frame.is_some() && frame == self.selected;
        let can_read = self.writable && self.document.image_path().is_some();
        let fields = self.fields.iter().find(|f| f.citation == citation.handle);
        let handle = citation.handle.clone();
        let field = |text: String, input: &Entity<InputState>| {
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_1()
                .child(label(text))
                .child(Input::new(input).disabled(!self.writable))
        };
        let targets = citation.subjects.iter().enumerate().map(|(j, card)| {
            let (key, handle) = card.target.clone();
            link(
                format!("document-subject-{i}-{j}"),
                format!("{} · {}", card.title, card.note),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.leave(DocumentEvent::Open(key, handle.clone()), cx)
            }))
        });
        div()
            .id(id("card"))
            .role(Role::Group)
            .aria_label(record.title.clone())
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .rounded(px(10.))
            .border_1()
            .border_color(rgb(if selected { theme::ACCENT } else { theme::LINE }))
            .bg(rgb(theme::PANEL))
            // The frame of the record is shown on the image.
            .on_click(cx.listener(move |this, _, _, cx| {
                if frame.is_some() {
                    this.selected = frame;
                    cx.notify();
                }
            }))
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(record.title.clone()),
            )
            .children(targets)
            .child(self.object_link(
                format!("document-citation-{i}"),
                citation.line.text.clone(),
                (ObjKey::Citation, handle.clone()),
                cx,
            ))
            .children(fields.map(|f| {
                div()
                    .flex()
                    .gap_2()
                    .child(field(tr("Page or view"), &f.place))
                    .child(field(tr("Record number"), &f.number))
            }))
            .when(record.page.number.is_none(), |d| {
                d.child(
                    div()
                        .id(id("no-number"))
                        .role(Role::Status)
                        .text_size(px(12.))
                        .text_color(rgb(0x8a5a00))
                        .child(tr("The number of this record is missing.")),
                )
            })
            .children(
                record
                    .transcription
                    .as_ref()
                    .map(|(_, text)| text_box(text.clone())),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x_4()
                    .gap_y_1()
                    .when(can_read && !record.people.is_empty(), |d| {
                        let text = if frame.is_some() {
                            tr("Redraw region")
                        } else {
                            tr("Frame the record")
                        };
                        d.child(link(id("frame"), text).on_click(cx.listener(
                            move |this, _, _, cx| this.start_drawing(DrawTarget::Frame(i), cx),
                        )))
                    })
                    .when(can_read, |d| {
                        d.child(
                            link(id("read"), tr("Read the handwriting")).on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.open_reading(Some(&handle), window, cx)
                                },
                            )),
                        )
                    })
                    .when_some(
                        record.transcription.clone().filter(|_| self.writable),
                        |d, (note, _)| {
                            d.child(link(id("edit"), tr("Edit the transcription")).on_click(
                                cx.listener(move |_, _, _, cx| {
                                    cx.emit(DocumentEvent::EditNote(note.clone()))
                                }),
                            ))
                        },
                    )
                    .children(self.render_take_off(i, citation, cx)),
            )
            .into_any_element()
    }
}
