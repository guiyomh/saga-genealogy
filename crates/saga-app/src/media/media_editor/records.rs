//! The media editor: the cards of the records of the image, and their frames on it.

use gpui::{Context, Entity, Window};
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::mediaref::Rect;

use crate::media::document::Document;
use crate::media::media_editor::{Framing, MediaEditor, MediaRequest};
use crate::media::record_cards::{CardsEvent, RecordCards};
use crate::media::record_picture::Mark;
use crate::records::editor::choices::back_references;
use crate::records::editor::sections::SectionRequest;
use crate::ui::theme;

impl MediaEditor {
    /// The records of the media as the tree has them, and what refers to it beside them.
    pub(super) fn read_cards(&mut self, db: &DbGeneric, cx: &mut Context<Self>) {
        let handle = self.base.handle.as_deref();
        let document = handle.and_then(|h| Document::build(db, &self.paths, h));
        let on_a_card = |class: &str, handle: &Handle| {
            let Some(document) = &document else {
                return false;
            };
            match class {
                "Citation" => document.records().any(|(_, c, _)| c.handle == *handle),
                "Person" => (0..document.people.len())
                    .filter(|i| document.people[*i].person.handle == *handle)
                    .all(|i| document.on_a_record(i)),
                _ => false,
            }
        };
        let uses = handle.map(|h| back_references(db, h)).unwrap_or_default();
        let uses = uses
            .into_iter()
            .filter(|(class, h, _)| !on_a_card(class, h));
        self.backrefs = uses.collect();
        self.cards
            .update(cx, |cards, cx| cards.set_document(document, cx));
        self.follow_card(cx);
    }

    /// The images shown are those of the record whose card is open.
    fn follow_card(&mut self, cx: &mut Context<Self>) {
        let cards = self.cards.read(cx);
        let Some(open) = cards.opened_citation() else {
            return;
        };
        if let Some(at) = self.records.iter().position(|r| r.citation == *open) {
            self.record = at;
        }
    }

    /// The image shown is another one, or its frames have changed.
    pub(super) fn follow_picture(&mut self, cx: &mut Context<Self>) {
        let index = self.picture.read(cx).index();
        if let Some(media) = self.pages.get(index).and_then(|p| p.media.clone()) {
            self.cards.update(cx, |cards, cx| cards.show(&media, cx));
        }
        self.draw_marks(cx);
    }

    /// Draw the frames: those of the parts being read, else those of the records.
    pub(super) fn draw_marks(&mut self, cx: &mut Context<Self>) {
        let marks = match &self.reading {
            Some(reading) => {
                let areas = reading
                    .read(cx)
                    .areas()
                    .into_iter()
                    .zip(&self.reading_pages);
                areas
                    .filter_map(|(area, page)| {
                        Some(Mark {
                            image: *page,
                            rect: area?,
                            label: String::new(),
                            color: theme::ACCENT,
                            current: false,
                        })
                    })
                    .collect()
            }
            None => {
                let cards = self.cards.read(cx);
                let pages = self.pages.iter().enumerate();
                pages
                    .flat_map(|(image, page)| {
                        let marks = page.media.as_ref().map(|media| cards.marks(media, None));
                        marks.into_iter().flatten().map(move |mark| Mark {
                            image,
                            rect: mark.rect,
                            label: mark.label,
                            color: mark.color,
                            current: mark.current,
                        })
                    })
                    .collect()
            }
        };
        self.picture.update(cx, |p, cx| p.set_marks(marks, cx));
    }

    /// A frame was clicked: the card of its record opens.
    pub(super) fn on_picked(&mut self, mark: usize, cx: &mut Context<Self>) {
        if self.reading.is_some() {
            return;
        }
        let cards = self.cards.read(cx);
        let pages = self.pages.iter().filter_map(|page| page.media.as_ref());
        let mut marks = pages.flat_map(|media| cards.marks(media, None));
        if let Some((citation, part)) = marks.nth(mark).and_then(|mark| mark.record) {
            self.cards
                .update(cx, |cards, cx| cards.pick(&citation, part, cx));
        }
    }

    /// A frame was drawn on the image at `index`.
    pub(super) fn on_framed(&mut self, index: usize, rect: Rect, cx: &mut Context<Self>) {
        match self.framing.take() {
            Some(Framing::Reading(part)) => {
                if let Some(reading) = &self.reading {
                    reading.update(cx, |r, cx| r.set_area(part, Some(rect), cx));
                }
            }
            Some(Framing::Record(citation, part)) => {
                let Some(media) = self.pages.get(index).and_then(|p| p.media.clone()) else {
                    return;
                };
                if part.is_none() {
                    self.cards.update(cx, |cards, _| cards.expect_frame());
                }
                cx.emit(MediaRequest::FrameRecord {
                    citation,
                    media,
                    part,
                    rect: Some(rect),
                });
            }
            None => {}
        }
    }

    fn frame_record(&mut self, citation: Handle, part: Option<usize>, cx: &mut Context<Self>) {
        let index = self.picture.read(cx).index();
        self.framing = Some(Framing::Record(citation, part));
        self.picture
            .update(cx, |picture, cx| picture.start_framing(index, cx));
    }

    /// The record of a citation goes on over an image just added, its last one: it is framed there.
    pub(crate) fn frame_last_page(&mut self, citation: &str, cx: &mut Context<Self>) {
        self.cards
            .update(cx, |cards, cx| cards.pick(citation, 0, cx));
        self.follow_card(cx);
        self.show_pages(cx);
        let last = self.pages.len().saturating_sub(1);
        self.picture
            .update(cx, |picture, cx| picture.show(last, cx));
        self.frame_record(citation.to_owned(), Some(0), cx);
    }

    pub(super) fn on_cards(
        &mut self,
        _: &Entity<RecordCards>,
        event: &CardsEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cited = |this: &Self, i: usize, cx: &Context<Self>| {
            let cards = this.cards.read(cx);
            let citation = cards
                .opened_citation()
                .filter(|_| cards.opened() == Some(i));
            citation.cloned()
        };
        match event.clone() {
            CardsEvent::Picked => {
                self.stop_framing(cx);
                self.follow_card(cx);
                self.show_pages(cx);
            }
            CardsEvent::Open(key, handle) => cx.emit(MediaRequest::Open(key, handle)),
            // What is typed is saved with the media.
            CardsEvent::Save(_) | CardsEvent::Discard => {}
            CardsEvent::Frame(i) => {
                if let Some(citation) = cited(self, i, cx) {
                    let part = self.cards.read(cx).part();
                    self.frame_record(citation, Some(part), cx);
                }
            }
            CardsEvent::Extend(i) => {
                if let Some(citation) = cited(self, i, cx) {
                    self.frame_record(citation, None, cx);
                }
            }
            CardsEvent::StopExtending => self.stop_framing(cx),
            CardsEvent::Unframe(i, part) => {
                if let (Some(citation), Some(media)) = (cited(self, i, cx), &self.base.handle) {
                    cx.emit(MediaRequest::FrameRecord {
                        citation,
                        media: media.clone(),
                        part: Some(part),
                        rect: None,
                    });
                }
            }
            CardsEvent::OtherImages(citation, files) => {
                self.stop_framing(cx);
                cx.emit(MediaRequest::GoesOn(citation, files));
            }
            CardsEvent::Page(_, media) => {
                let mut pages = self.pages.iter();
                if let Some(index) = pages.position(|p| p.media.as_ref() == Some(&media)) {
                    self.picture.update(cx, |p, cx| p.show(index, cx));
                }
            }
            CardsEvent::Read(_) => self.open_reading(window, cx),
            CardsEvent::TakeOff(citation) => cx.emit(MediaRequest::TakeOff(citation)),
            CardsEvent::Another => cx.emit(MediaRequest::AnotherRecord),
            // Its cards unfold the text themselves.
            CardsEvent::Text(_) => {}
            CardsEvent::EditNote(note) => cx.emit(SectionRequest::Open(ObjKey::Note, note)),
        }
        cx.notify();
    }

    fn stop_framing(&mut self, cx: &mut Context<Self>) {
        self.framing = None;
        self.picture.update(cx, |p, cx| p.stop_framing(cx));
    }
}
