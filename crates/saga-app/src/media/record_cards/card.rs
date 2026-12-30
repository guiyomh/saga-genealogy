//! The cards of the records of an image, drawn.

use gpui::prelude::*;
use gpui::{AnyElement, Context, Entity, FontWeight, Role, SharedString, Window, div, px, rgb};
use gpui_component::input::{Input, InputState};
use saga_db::dbconst::ObjKey;
use saga_model::baseobj::Handle;

use crate::i18n::tr;
use crate::media::document::{DocCitation, DocRecord, Document, RecordPart};
use crate::media::record_card::{
    TILE, WIDE_TILE, body, cancel_button, field, frame_tile, heading, open_tile, part as part_line,
    part_names, shell, step, tile, wide_button,
};
use crate::media::record_cards::{CardsEvent, RecordCards};
use crate::media::record_text;
use crate::ui::form::{button, link, small_button};
use crate::ui::picture::icon;
use crate::ui::theme;

/// What is said of a record under its title, and whether its number is missing: "page 3 · no. 6".
pub(crate) fn subtitle(record: &DocRecord, parts: &[RecordPart]) -> (String, bool) {
    let mut said = Vec::new();
    if !record.page.place.is_empty() {
        said.push(record.page.place.clone());
    }
    said.push(match &record.page.number {
        Some(number) => tr("no. %s").replace("%s", number),
        None => tr("the number is missing"),
    });
    let mut count = |text: String, n: usize| {
        if n > 1 {
            said.push(text.replace("%d", &n.to_string()));
        }
    };
    count(tr("used for %d events"), record.events.len());
    if record.pages.len() > 1 {
        count(tr("over %d images"), record.pages.len());
    } else {
        count(tr("%d frames"), parts.len());
    }
    (said.join(" · "), record.page.number.is_none())
}

impl RecordCards {
    /// What opens an object; plain text for a citation in a tree that cannot be written, which only has an editor.
    fn object(
        &self,
        id: String,
        text: String,
        key: ObjKey,
        handle: &Handle,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if !self.writable && key == ObjKey::Citation {
            return div().child(text).into_any_element();
        }
        let handle = handle.clone();
        link(id, text)
            .on_click(cx.listener(move |_, _, _, cx| {
                cx.emit(CardsEvent::Open(key, handle.clone()));
            }))
            .into_any_element()
    }

    /// The way from the person to the image: person, event, citation, image.
    fn render_chain(
        &self,
        i: usize,
        citation: &DocCitation,
        record: &DocRecord,
        document: &Document,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let people = record.people.iter().zip(&record.names).enumerate();
        let people: Vec<_> = people
            .map(|(j, (person, name))| {
                let id = format!("document-subject-{i}-{j}");
                self.object(id, name.clone(), ObjKey::Person, person, cx)
            })
            .collect();
        let events = record.events.iter().enumerate();
        let events: Vec<_> = events
            .map(|(j, (event, text))| {
                let id = format!("document-event-{i}-{j}");
                self.object(id, text.clone(), ObjKey::Event, event, cx)
            })
            .collect();
        let named = |one: String, several: String, n: usize| if n > 1 { several } else { one };
        let cited = self.object(
            format!("document-citation-{i}"),
            citation.line.text.clone(),
            ObjKey::Citation,
            &citation.handle,
            cx,
        );
        let parts = document.parts_of(i);
        let images = if parts.len() > 1 {
            self.render_parts(i, citation, document, &parts, cx)
        } else {
            let text = tr("%s, this image").replace("%s", &document.saga_id);
            vec![div().child(text).into_any_element()]
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .when(!people.is_empty(), |d| {
                let name = named(tr("The person"), tr("People"), people.len());
                d.child(step(name, false, people))
            })
            .when(!events.is_empty(), |d| {
                let name = named(tr("Event"), tr("Events"), events.len());
                d.child(step(name, false, events))
            })
            .child(step(tr("Citation"), false, vec![cited]))
            .child(step(
                named(tr("Image"), tr("Images"), images.len()),
                true,
                images,
            ))
    }

    /// The parts of a record that has several, each shown by a click; the frames added can be taken away.
    fn render_parts(
        &self,
        i: usize,
        citation: &DocCitation,
        document: &Document,
        parts: &[RecordPart],
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut drawn = Vec::new();
        for (j, (part, (name, what))) in parts.iter().zip(part_names(parts)).enumerate() {
            // Its place among the frames of its image.
            let place = parts[..j].iter().filter(|p| p.media == part.media).count();
            let here = part.media == self.shown;
            let id = SharedString::from(format!("document-part-{i}-{j}"));
            let (cited, media) = (citation.handle.clone(), part.media.clone());
            let added = part.media == document.handle && place > 0;
            drawn.push(
                div()
                    .w_full()
                    .flex()
                    .items_baseline()
                    .gap_2()
                    .child(
                        part_line(id, name, here && place == self.part, what, false).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.pick(&cited, place, cx);
                                if media != this.shown {
                                    // The editor shows it itself; the document view, another document.
                                    if this.in_editor {
                                        this.shown.clone_from(&media);
                                    }
                                    cx.emit(CardsEvent::Page(cited.clone(), media.clone()));
                                }
                            }),
                        ),
                    )
                    .justify_between()
                    .when(added && self.writable, |d| {
                        d.child(
                            link(format!("document-unframe-{i}-{place}"), tr("Remove"))
                                .text_size(px(12.))
                                .text_color(rgb(theme::DANGER))
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.emit(CardsEvent::Unframe(i, place));
                                })),
                        )
                    })
                    .into_any_element(),
            );
        }
        drawn
    }

    /// The actions of a record: open it at the archives, or give it its link, frame it, read it, take the image off it.
    fn render_actions(
        &self,
        i: usize,
        citation: &DocCitation,
        record: &DocRecord,
        document: &Document,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let id = |name: &str| SharedString::from(format!("document-record-{name}-{i}"));
        let can_read = self.writable && document.image_path().is_some();
        let framed = self.frames_shown() > 0;
        let width = px(if self.in_editor { WIDE_TILE } else { TILE });
        let links = citation.line.links.iter().enumerate().map(|(j, url)| {
            let id = SharedString::from(format!("document-open-record-{i}-{j}"));
            open_tile(id, url.clone()).w(width)
        });
        let handle = citation.handle.clone();
        let actions = div()
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .children(links)
            .when(self.writable && citation.line.links.is_empty(), |d| {
                let handle = handle.clone();
                d.child(
                    tile(id("link"), "link", tr("Add the link"), theme::INK)
                        .w(width)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let mut fields = this.fields.iter_mut();
                            if let Some(field) = fields.find(|f| f.citation == handle) {
                                field.adding = true;
                                if let Some(address) = &field.address {
                                    address.update(cx, |state, cx| state.focus(window, cx));
                                }
                            }
                            cx.notify();
                        })),
                )
            })
            .when(can_read && !record.people.is_empty(), |d| {
                d.child(
                    frame_tile(id("frame"), framed)
                        .w(width)
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(CardsEvent::Frame(i)))),
                )
            })
            .when(can_read, |d| {
                let handle = handle.clone();
                let text = tr("Read the writing");
                d.child(
                    tile(id("read"), "handwriting", text, theme::INK)
                        .w(width)
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(CardsEvent::Read(handle.clone()))
                        })),
                )
            })
            .when(self.writable && citation.has_image, |d| {
                let handle = handle.clone();
                let id = SharedString::from(format!("document-take-off-{i}"));
                d.child(
                    tile(id, "take-off", tr("Take off the image"), theme::DANGER)
                        .w(width)
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(CardsEvent::TakeOff(handle.clone()))
                        })),
                )
            });
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(actions)
            .when(can_read && self.extending, |d| {
                d.child(
                    cancel_button(id("extend"), tr("Cancel the second frame"))
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(CardsEvent::StopExtending))),
                )
                // The document view has it over the image.
                .when(self.in_editor, |d| {
                    d.child(
                        link(id("other-image"), tr("It is on another image…"))
                            .text_size(px(13.))
                            .on_click(cx.listener(|this, _, _, cx| this.choose_other_images(cx))),
                    )
                })
            })
            .when(can_read && framed && !self.extending, |d| {
                d.child(
                    wide_button(id("extend"), tr("Extend the frame to another page"))
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(CardsEvent::Extend(i)))),
                )
            })
    }

    /// The page, the number and the link of a record.
    fn render_fields(&self, citation: &str) -> Option<impl IntoElement> {
        let fields = self.fields.iter().find(|f| f.citation == citation)?;
        let field = |text: String, input: &Entity<InputState>| {
            field(text, Input::new(input).disabled(!self.writable))
        };
        let address = fields.address.as_ref().filter(|_| fields.adding);
        Some(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(field(tr("Page or view"), &fields.place))
                        .child(field(tr("Record number"), &fields.number)),
                )
                .children(address.map(|a| div().flex().child(field(tr("Link of the record"), a)))),
        )
    }

    /// The first lines of the text of a record, and what opens the whole of it: a pane beside the image, or the card itself in the editor, which has no room for one.
    fn render_text(
        &self,
        i: usize,
        citation: &DocCitation,
        record: &DocRecord,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let text = record.transcription.as_ref()?;
        let id = |name: &str| SharedString::from(format!("document-record-{name}-{i}"));
        let handle = citation.handle.clone();
        let note = text.note.clone();
        let whole = self.in_editor && self.whole_text;
        let more = if whole {
            tr("Show less")
        } else {
            tr("Show all")
        };
        Some(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .pt_3()
                .border_t_1()
                .border_color(rgb(theme::LINE))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(record_text::preview_title(text)),
                )
                .child(record_text::preview(text, whole))
                .when(!self.in_editor, |d| {
                    d.child(record_text::open_button(id("text")).on_click(
                        cx.listener(move |_, _, _, cx| cx.emit(CardsEvent::Text(handle.clone()))),
                    ))
                })
                .when(self.in_editor, |d| {
                    d.child(
                        div()
                            .flex()
                            .gap_4()
                            .child(link(id("whole"), more).on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.whole_text = !this.whole_text;
                                    cx.notify();
                                },
                            )))
                            .when(self.writable, |d| {
                                let text = tr("Edit the transcription");
                                d.child(link(id("edit"), text).on_click(cx.listener(
                                    move |_, _, _, cx| cx.emit(CardsEvent::EditNote(note.clone())),
                                )))
                            }),
                    )
                }),
        )
    }

    fn render_card(
        &self,
        i: usize,
        citation: &DocCitation,
        record: &DocRecord,
        document: &Document,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = |name: &str| SharedString::from(format!("document-record-{name}-{i}"));
        let open = self.open.as_ref() == Some(&citation.handle);
        let (said, missing) = subtitle(record, &document.parts_of(i));
        let handle = citation.handle.clone();
        let head = id("head");
        let selector = head.to_string();
        let head = div()
            .id(head)
            .debug_selector(move || selector.clone())
            .role(Role::Button)
            .aria_label(record.title.clone())
            .aria_expanded(open)
            .flex()
            .items_center()
            .gap_2()
            .px(px(14.))
            .py_3()
            .rounded(px(12.))
            .cursor_pointer()
            .hover(|d| d.bg(rgb(theme::HOVER)))
            .on_click(cx.listener(move |this, _, _, cx| this.toggle(&handle, cx)))
            .child(heading(record.title.clone(), said, missing))
            .child(icon(
                if open { "chevron-up" } else { "chevron-down" },
                16.,
                theme::MUTED,
            ));
        shell(id("card"), record.title.clone(), open)
            .child(head)
            .when(open, |d| {
                d.child(
                    body()
                        .child(self.render_chain(i, citation, record, document, cx))
                        .child(self.render_actions(i, citation, record, document, cx))
                        .children(self.render_fields(&citation.handle))
                        .children(self.render_text(i, citation, record, cx)),
                )
            })
            .into_any_element()
    }

    /// Asked before a page, a number or a link typed is lost.
    fn render_question(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let text = tr("What you typed about the records is not saved.");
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
                            .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
                    )
                    .child(
                        button("document-discard-records", tr("Discard"), false).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.discard(cx);
                                cx.emit(CardsEvent::Discard);
                            }),
                        ),
                    ),
            )
    }
}

impl Render for RecordCards {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_fields(window, cx);
        let Some(document) = &self.document else {
            return div().into_any_element();
        };
        let cards: Vec<_> = document
            .records()
            .map(|(i, citation, record)| self.render_card(i, citation, record, document, cx))
            .collect();
        if cards.is_empty() {
            return div().into_any_element();
        }
        let count = match cards.len() {
            1 => tr("1 record"),
            n => tr("%d records").replace("%d", &n.to_string()),
        };
        let changed = !self.in_editor && !self.changes(cx).is_empty();
        let asking = changed && self.asking;
        let another = self.writable && document.image_path().is_some();
        div()
            .id("document-records")
            .role(Role::Group)
            .aria_label(tr("Records on this image"))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .justify_between()
                    .text_color(rgb(theme::MUTED))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr("Records on this image").to_uppercase()),
                    )
                    .child(div().text_size(px(12.)).child(count)),
            )
            .when(asking, |d| d.child(self.render_question(cx)))
            .children(cards)
            .when(changed && !asking, |d| {
                d.child(
                    div().flex().child(
                        button("document-save-records", tr("Save"), true)
                            .debug_selector(|| "document-save-records".to_owned())
                            .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
                    ),
                )
            })
            .when(another, |d| {
                d.child(
                    small_button(
                        "document-another-record",
                        format!("+ {}", tr("Another record on this view")),
                    )
                    .py_2()
                    .text_center()
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(CardsEvent::Another))),
                )
            })
            .into_any_element()
    }
}
