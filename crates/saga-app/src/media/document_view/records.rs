//! The document view: the cards of the records beside the image (`crate::media::record_cards`), and what they ask for.

use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Entity, Window};

use crate::i18n::tr;
use crate::media::document::DocCitation;
use crate::media::document_view::{DocumentEvent, DocumentView, DrawTarget};
use crate::media::record_cards::{CardsEvent, RecordCards};
use crate::ui::form::small_button;
use crate::ui::theme;

impl DocumentView {
    /// What a card asks: the frames are drawn here, the rest is the workspace's.
    pub(super) fn on_cards(
        &mut self,
        _: &Entity<RecordCards>,
        event: &CardsEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event.clone() {
            CardsEvent::Picked => {
                self.stop_extending();
                self.select_opened(cx);
            }
            CardsEvent::Open(key, handle) => self.leave(DocumentEvent::Open(key, handle), cx),
            CardsEvent::Save(records) => cx.emit(DocumentEvent::SaveRecords(records)),
            CardsEvent::Discard => {
                if let Some(event) = self.leaving.take() {
                    cx.emit(event);
                }
            }
            CardsEvent::Frame(i) => self.start_drawing(DrawTarget::Frame(i), cx),
            CardsEvent::Extend(i) => self.start_drawing(DrawTarget::Rest(i), cx),
            CardsEvent::StopExtending => self.stop_extending(),
            CardsEvent::Unframe(i, part) => {
                if let Some(citation) = self.document.citations.get(i) {
                    cx.emit(DocumentEvent::FrameRecord {
                        citation: citation.handle.clone(),
                        part: Some(part),
                        rect: None,
                    });
                }
            }
            CardsEvent::OtherImages(citation, files) => {
                self.stop_extending();
                self.leave(DocumentEvent::GoesOn(citation, files), cx);
            }
            CardsEvent::Page(citation, media) => {
                self.leave(DocumentEvent::Page(citation, media), cx)
            }
            CardsEvent::Read(citation) => self.open_reading(Some(&citation), window, cx),
            CardsEvent::TakeOff(citation) => self.leave(DocumentEvent::TakeOff(citation), cx),
            CardsEvent::Another => self.leave(DocumentEvent::AnotherRecord, cx),
            CardsEvent::Text(citation) => self.open_text(Some(&citation), window, cx),
            CardsEvent::EditNote(note) => cx.emit(DocumentEvent::EditNote(note)),
        }
        cx.notify();
    }

    fn stop_extending(&mut self) {
        if matches!(self.drawing, Some(DrawTarget::Rest(_))) {
            self.drawing = None;
        }
    }

    /// The person framed by the record whose card is open is the one selected.
    pub(super) fn select_opened(&mut self, cx: &App) {
        let opened = self.cards.read(cx).opened();
        self.selected = opened.and_then(|i| self.document.frame_of(i));
    }

    /// Open the card of the record of a citation.
    pub fn open_record(&mut self, citation: &str, cx: &mut Context<Self>) {
        self.cards
            .update(cx, |cards, cx| cards.pick(citation, 0, cx));
        self.select_opened(cx);
    }

    /// Whether leaving would lose a page, a number or a link.
    pub fn is_changed(&self, cx: &App) -> bool {
        !self.cards.read(cx).changes(cx).is_empty()
    }

    /// Keep the pages, numbers and links typed.
    pub fn save_records(&mut self, cx: &mut Context<Self>) {
        self.cards.update(cx, |cards, cx| cards.save(cx));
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
                .text_color(gpui::rgb(theme::DANGER))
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
                    .text_color(gpui::rgb(theme::ACCENT))
                    .on_click(move |_, _, cx: &mut App| cx.open_url(&url))
                    .into_any_element()
            })
            .collect()
    }
}
