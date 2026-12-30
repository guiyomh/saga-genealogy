//! The media editor: reading the handwriting of the record.

use gpui::prelude::*;
use gpui::{Context, FontWeight, Role, Window, div, px, rgb};
use saga_db::dbconst::ObjKey;

use crate::i18n::tr;
use crate::media::media_editor::{Framing, MediaEditor, MediaRequest, TRANSCRIPTION_LINES};
use crate::media::reading::{Reading, ReadingEvent};
use crate::records::editor::sections::SectionRequest;
use crate::ui::form::{button, link};
use crate::ui::theme;

impl MediaEditor {
    /// Read the handwriting of the images shown, in place of the fields.
    pub fn open_reading(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A media object that is not in the tree yet has nowhere to keep its transcription.
        if self.reading.is_some()
            || self.pages.is_empty()
            || self.pages.iter().any(|p| p.media.is_none())
        {
            return;
        }
        let citation = self.records.get(self.record).map(|r| r.citation.clone());
        // The frames of the record, on the pages shown; else each page whole.
        let parts = citation.as_deref().map(|c| self.cards.read(cx).parts_of(c));
        let parts = parts.unwrap_or_default().into_iter().filter_map(|part| {
            let mut pages = self.pages.iter();
            let page = pages.position(|p| p.media.as_ref() == Some(&part.media))?;
            Some((page, part.name, part.area))
        });
        let mut parts: Vec<_> = parts.collect();
        if parts.is_empty() {
            let pages = self.pages.iter().enumerate();
            parts = pages
                .map(|(i, page)| (i, page.name.clone(), None))
                .collect();
        }
        let files = parts
            .iter()
            .map(|(page, name, _)| (self.pages[*page].file.clone(), name.clone()));
        let files = files.collect();
        let known = self.known.get(self.record).cloned().unwrap_or_default();
        let reading = cx.new(|cx| Reading::new(files, &known, window, cx));
        reading.update(cx, |reading, cx| {
            for (i, (_, _, area)) in parts.iter().enumerate() {
                reading.set_area(i, *area, cx);
            }
        });
        self.reading_pages = parts.into_iter().map(|(page, _, _)| page).collect();
        cx.subscribe(&reading, move |this, _, event: &ReadingEvent, cx| {
            match event {
                ReadingEvent::Frame(index) => {
                    let page = this.reading_pages.get(*index).copied().unwrap_or_default();
                    this.framing = Some(Framing::Reading(*index));
                    this.picture.update(cx, |p, cx| p.start_framing(page, cx));
                }
                ReadingEvent::Close => this.close_reading(cx),
                ReadingEvent::Keep(texts) => {
                    cx.emit(MediaRequest::Keep(citation.clone(), texts.clone()));
                }
                ReadingEvent::Preferences => cx.emit(MediaRequest::Preferences),
            }
            cx.notify();
        })
        .detach();
        cx.observe(&reading, |this, _, cx| {
            this.draw_marks(cx);
            cx.notify();
        })
        .detach();
        self.reading = Some(reading);
        self.picture.update(cx, |p, _| p.expanded = false);
        self.draw_marks(cx);
        cx.notify();
    }

    /// The fields again.
    pub fn close_reading(&mut self, cx: &mut Context<Self>) {
        self.reading = None;
        self.framing = None;
        self.picture.update(cx, |p, cx| p.stop_framing(cx));
        self.draw_marks(cx);
        cx.notify();
    }

    /// The transcription, image after image, and "Read the handwriting"; none without an image.
    pub(super) fn render_transcription(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        // A record has its transcription on its card: only one kept with an image is left.
        let cards = !self.cards.read(cx).is_empty();
        let kept = self.pages.iter().any(|p| p.transcription.is_some());
        if self.pages.is_empty() || cards && !kept {
            return None;
        }
        let several = self.pages.len() > 1;
        let record = self.record_texts.get(self.record).filter(|_| !cards);
        let record = record.and_then(Option::as_ref);
        let own = self
            .pages
            .iter()
            .find(|p| p.media == self.base.handle)
            .and_then(|p| p.transcription.as_ref());
        let own = record.or(own).map(|(note, _)| note.clone());
        // The record's text over all its images, then those still with an image.
        let images = self
            .pages
            .iter()
            .filter_map(|p| Some((p.name.as_str(), p.transcription.as_ref()?.1.as_str())));
        let texts: Vec<(&str, &str)> = record
            .map(|(_, text)| ("", text.as_str()))
            .into_iter()
            .chain(images)
            .collect();
        let lines: usize = texts.iter().map(|(_, t)| t.lines().count()).sum();
        let long = lines > TRANSCRIPTION_LINES || texts.len() > 1;
        let mut body = div().flex().flex_col().gap_2().text_size(px(14.));
        let mut left = if self.whole_text {
            usize::MAX
        } else {
            TRANSCRIPTION_LINES
        };
        for (name, text) in &texts {
            if left == 0 {
                break;
            }
            let shown: Vec<&str> = text.lines().take(left).collect();
            left -= shown.len();
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .when(several && !name.is_empty(), |d| {
                        d.child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgb(theme::MUTED))
                                .child((*name).to_owned()),
                        )
                    })
                    .children(shown.into_iter().map(|line| div().child(line.to_owned()))),
            );
        }
        let new = self.base.handle.is_none();
        Some(
            div()
                .id("media-transcription")
                .role(Role::Group)
                .aria_label(tr("Transcription"))
                .p_3()
                .flex()
                .flex_col()
                .gap_3()
                .rounded(px(10.))
                .border_1()
                .border_color(rgb(theme::ACCENT_TINT))
                .bg(rgb(theme::PANEL))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .child(
                            div()
                                .flex_1()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(tr("Transcription")),
                        )
                        .children(own.map(|note| {
                            link("media-transcription-edit", tr("Correct")).on_click(cx.listener(
                                move |_, _, _, cx| {
                                    cx.emit(SectionRequest::Open(ObjKey::Note, note.clone()))
                                },
                            ))
                        })),
                )
                .child(if texts.is_empty() {
                    div()
                        .text_size(px(13.))
                        .text_color(rgb(theme::MUTED))
                        .child(if new {
                            tr("Save the media first: its transcription is kept with it.")
                        } else {
                            tr("No transcription.")
                        })
                } else {
                    body
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_4()
                        .when(!new && !cards, |d| {
                            d.child(
                                button("media-read", tr("Read the handwriting"), true).on_click(
                                    cx.listener(|this, _, window, cx| {
                                        this.open_reading(window, cx)
                                    }),
                                ),
                            )
                        })
                        .when(long, |d| {
                            let text = if self.whole_text {
                                tr("Show less")
                            } else {
                                tr("Show all")
                            };
                            d.child(link("media-transcription-all", text).on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.whole_text = !this.whole_text;
                                    cx.notify();
                                },
                            )))
                        }),
                )
                .into_any_element(),
        )
    }
}
