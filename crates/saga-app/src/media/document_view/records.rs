//! The document view: "Records on this image", a card for each citation the media is the image of, with its page, its number, its link, its frame and its transcription. A Saga addition (`port/notes.md`): a register's view has several records, and Gramps shows neither on the media.

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, Role, SharedString, Stateful, Window, div, px,
    rgb,
};
use gpui_component::input::{Input, InputState};
use saga_db::dbconst::ObjKey;
use saga_model::baseobj::Handle;
use saga_usecases::edit::RecordFields;

use crate::i18n::tr;
use crate::media::document::{DocCitation, DocRecord};
use crate::media::document_view::aside::text_box;
use crate::media::document_view::{DocumentEvent, DocumentView, DrawTarget};
use crate::ui::form::{button, label, link, small_button, text_input, value};
use crate::ui::picture::icon;
use crate::ui::theme;

/// The page, the number and the link of a record, being typed.
pub(super) struct Fields {
    citation: Handle,
    /// The page of the citation when the fields were filled.
    written: String,
    place: Entity<InputState>,
    number: Entity<InputState>,
    /// The web address of a record that has none.
    address: Option<Entity<InputState>>,
    /// Whether its field is shown: after a click on "Add the link".
    adding: bool,
}

/// The width of an action of a record: four on a line of the card.
const TILE: f32 = 68.;

/// An action of a record: its icon and its name under it.
fn tile(id: SharedString, image: &str, text: String, color: u32) -> Stateful<gpui::Div> {
    let selector = id.to_string();
    div()
        .id(id)
        .debug_selector(move || selector.clone())
        .role(Role::Button)
        .aria_label(text.clone())
        .w(px(TILE))
        .flex_none()
        .py_2()
        .flex()
        .flex_col()
        .items_center()
        .gap_1()
        .rounded(px(9.))
        .border_1()
        .border_color(rgb(theme::LINE))
        .text_size(px(12.))
        .line_height(px(15.))
        .text_center()
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(color))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(theme::HOVER)))
        .child(icon(image, 19., color))
        .child(div().w_full().child(text))
}

impl DocumentView {
    /// The fields of the records shown: those of a record whose page or link changed in the tree are filled again.
    pub(super) fn sync_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.document.records();
        let same = shown
            .map(|(_, c, r)| (&c.handle, &r.written, c.line.links.is_empty()))
            .eq(self
                .fields
                .iter()
                .map(|f| (&f.citation, &f.written, f.address.is_some())));
        if same {
            return;
        }
        let mut before = std::mem::take(&mut self.fields);
        let records: Vec<_> = self
            .document
            .records()
            .map(|(_, c, r)| {
                let no_link = c.line.links.is_empty();
                (c.handle.clone(), r.written.clone(), r.page.clone(), no_link)
            })
            .collect();
        for (citation, written, page, no_link) in records {
            let kept = before.iter().position(|f| {
                f.citation == citation && f.written == written && f.address.is_some() == no_link
            });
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
                    address: no_link.then(|| text_input(window, cx, "", "https://…".to_owned())),
                    adding: false,
                },
            });
        }
    }

    /// The pages, numbers and links typed that the tree does not have.
    pub(super) fn changes(&self, cx: &App) -> Vec<RecordFields> {
        let of = |f: &Fields| {
            let (place, number) = (value(&f.place, cx), value(&f.number, cx));
            let mut records = self.document.records();
            let (_, citation, record) = records.find(|(_, c, _)| c.handle == f.citation)?;
            let address = f
                .address
                .as_ref()
                .filter(|_| citation.line.links.is_empty());
            let address = address.map_or_else(String::new, |a| value(a, cx).trim().to_owned());
            let changed = record.written == f.written
                && (record.page.place != place.trim()
                    || record.page.number.as_deref().unwrap_or_default() != number.trim()
                    || !address.is_empty());
            changed.then(|| RecordFields {
                citation: f.citation.clone(),
                place,
                number,
                address,
            })
        };
        self.fields.iter().filter_map(of).collect()
    }

    /// Whether leaving would lose a page, a number or a link.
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

    /// Type the link of the record at `index` of the cards, which has none; for the tests.
    pub fn type_link(
        &mut self,
        index: usize,
        address: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sync_fields(window, cx);
        if let Some(field) = &self.fields[index].address {
            field.update(cx, |state, cx| {
                state.set_value(address.to_owned(), window, cx)
            });
        }
    }

    /// Keep the pages, numbers and links typed.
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
                        small_button(
                            "document-another-record",
                            format!("+ {}", tr("Another record on this view")),
                        )
                        .py_2()
                        .text_center()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.leave(DocumentEvent::AnotherRecord, cx)
                        })),
                    )
                })
                .into_any_element(),
        )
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

    /// "Take off this image", on a citation that has it and is not a record of the image.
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
            small_button(id, tr("Take off this image"))
                .text_color(rgb(theme::DANGER))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.leave(DocumentEvent::TakeOff(handle.clone()), cx)
                }))
                .into_any_element()
        })
    }

    /// "Open the record ↗": one button per web address of a citation that is not a record of the image, opened in the browser.
    pub(super) fn render_open(i: usize, citation: &DocCitation) -> Vec<AnyElement> {
        let links = citation.line.links.iter().enumerate();
        links
            .map(|(j, url)| {
                let url = url.clone();
                let id = format!("document-open-record-{i}-{j}");
                small_button(id, tr("Open the record ↗"))
                    .text_color(rgb(theme::ACCENT))
                    .on_click(move |_, _, cx: &mut App| cx.open_url(&url))
                    .into_any_element()
            })
            .collect()
    }

    /// The actions of a record: open it at the archives, or give it its link, frame it, read it, take the image off it.
    fn render_actions(
        &self,
        i: usize,
        citation: &DocCitation,
        record: &DocRecord,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let id = |name: &str| SharedString::from(format!("document-record-{name}-{i}"));
        let can_read = self.writable && self.document.image_path().is_some();
        let links = citation.line.links.iter().enumerate().map(|(j, url)| {
            let url = url.clone();
            let id = SharedString::from(format!("document-open-record-{i}-{j}"));
            tile(id, "open-outside", tr("Open record"), theme::ACCENT)
                .bg(rgb(theme::ACCENT_TINT))
                .border_color(rgb(theme::ACCENT_TINT))
                .on_click(move |_, _, cx: &mut App| cx.open_url(&url))
        });
        div()
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .children(links)
            .when(self.writable && citation.line.links.is_empty(), |d| {
                let handle = citation.handle.clone();
                d.child(
                    tile(id("link"), "link", tr("Add the link"), theme::INK).on_click(cx.listener(
                        move |this, _, window, cx| {
                            let mut fields = this.fields.iter_mut();
                            if let Some(field) = fields.find(|f| f.citation == handle) {
                                field.adding = true;
                                if let Some(address) = &field.address {
                                    address.update(cx, |state, cx| state.focus(window, cx));
                                }
                            }
                            cx.notify();
                        },
                    )),
                )
            })
            .when(can_read && !record.people.is_empty(), |d| {
                let text = if self.document.frame_of(i).is_some() {
                    tr("Redraw the frame")
                } else {
                    tr("Frame the record")
                };
                d.child(tile(id("frame"), "frame", text, theme::INK).on_click(
                    cx.listener(move |this, _, _, cx| this.start_drawing(DrawTarget::Frame(i), cx)),
                ))
            })
            .when(can_read, |d| {
                let handle = citation.handle.clone();
                d.child(
                    tile(
                        id("read"),
                        "handwriting",
                        tr("Read the writing"),
                        theme::INK,
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_reading(Some(&handle), window, cx)
                    })),
                )
            })
            .when(self.writable && citation.has_image, |d| {
                let handle = citation.handle.clone();
                let id = SharedString::from(format!("document-take-off-{i}"));
                d.child(
                    tile(id, "take-off", tr("Take off the image"), theme::DANGER).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.leave(DocumentEvent::TakeOff(handle.clone()), cx)
                        }),
                    ),
                )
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
        // The title says who, when there is one person: "1871 · See their sheet".
        let alone =
            matches!(citation.subjects.as_slice(), [card] if card.target.0 == ObjKey::Person);
        let year = record.year.filter(|_| alone);
        let targets = citation.subjects.iter().enumerate().map(|(j, card)| {
            let (key, handle) = card.target.clone();
            let text = if alone {
                tr("See their sheet")
            } else {
                format!("{} · {}", card.title, card.note)
            };
            link(format!("document-subject-{i}-{j}"), text).on_click(cx.listener(
                move |this, _, _, cx| this.leave(DocumentEvent::Open(key, handle.clone()), cx),
            ))
        });
        let who = div()
            .flex()
            .when(!alone, |d| d.flex_col().gap_1())
            .text_size(px(13.))
            .text_color(rgb(theme::MUTED))
            .children(year.map(|year| format!("{year} · ")))
            .children(targets);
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
            .child(who)
            .child(self.object_link(
                format!("document-citation-{i}"),
                citation.line.text.clone(),
                (ObjKey::Citation, handle.clone()),
                cx,
            ))
            .child(self.render_actions(i, citation, record, cx))
            .children(fields.map(|f| {
                div()
                    .flex()
                    .gap_2()
                    .child(field(tr("Page or view"), &f.place))
                    .child(field(tr("Record number"), &f.number))
            }))
            .children(
                fields
                    .filter(|f| f.adding)
                    .and_then(|f| f.address.as_ref())
                    .map(|address| div().flex().child(field(tr("Link of the record"), address))),
            )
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
            .when_some(record.transcription.clone(), |d, (note, text)| {
                d.child(text_box(text)).when(self.writable, |d| {
                    d.child(div().flex().child(
                        link(id("edit"), tr("Edit the transcription")).on_click(cx.listener(
                            move |_, _, _, cx| cx.emit(DocumentEvent::EditNote(note.clone())),
                        )),
                    ))
                })
            })
            .into_any_element()
    }
}
