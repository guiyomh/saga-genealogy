//! The document view: the text of a record in place of the information panel (`crate::media::record_text`), and the image shown on the frame of the record.

use gpui::prelude::*;
use gpui::{
    Context, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Role, Window, div,
    point, px, rgb,
};
use saga_model::baseobj::Handle;
use saga_model::mediaref::Rect;
use saga_usecases::transcription::Text;

use crate::i18n::tr;
use crate::media::document_view::{DocumentEvent, DocumentView};
use crate::media::record_cards::subtitle;
use crate::media::record_text::model::Tab;
use crate::media::record_text::{Heading, RecordText, RecordTextEvent};
use crate::media::selection;
use crate::ui::selectable::no_selection;
use crate::ui::theme;

/// The least width of the text, of two texts side by side, and of the image beside them.
const LEAST: f32 = 420.;
const LEAST_BOTH: f32 = 760.;
const LEAST_IMAGE: f32 = 320.;
/// The edge that is pulled.
const EDGE: f32 = 10.;
/// How far an arrow key moves the edge.
const STEP: f32 = 40.;
/// The room around the frame of the record.
const AROUND: f32 = 20.;
/// The room over it, for its name.
const OVER: f32 = 34.;

/// The edge of the text being pulled: where from, and the width it had.
#[derive(Debug, Clone, Copy)]
pub(super) struct Pull {
    from: Pixels,
    width: f32,
}

impl DocumentView {
    /// The width of the text and its edge, in this window.
    pub(super) fn text_width(&self, text: &RecordText) -> f32 {
        let window = f32::from(self.viewport.get().width);
        let least = match text.tab() {
            Tab::Both => LEAST_BOTH,
            _ => LEAST,
        };
        let most = (window - LEAST_IMAGE).max(LEAST);
        self.wanted_width.max(least).min(most) + EDGE
    }

    /// The text of the record of `citation`, or of the image itself, and what it is of.
    fn text_of(&self, citation: Option<&str>) -> Option<(Text, Heading)> {
        let Some(citation) = citation else {
            let heading = Heading {
                title: self.document.title.clone(),
                ..Heading::default()
            };
            return Some((self.document.transcription.clone()?, heading));
        };
        let mut records = self.document.records();
        let (at, _, record) = records.find(|(_, c, _)| c.handle == citation)?;
        let parts = self.document.parts_of(at);
        let (details, _) = subtitle(record, &parts);
        let several = parts.len() > 1;
        let names = crate::media::record_card::part_names(&parts);
        let parts = parts.iter().zip(names).filter(|_| several);
        let heading = Heading {
            title: record.title.clone(),
            details,
            parts: parts
                .map(|(part, (name, _))| (name, part.media == self.document.handle))
                .collect(),
        };
        Some((record.transcription.clone()?, heading))
    }

    /// Open the text of the record of `citation`, or of the image itself, and show the image on its frame.
    pub fn open_text(
        &mut self,
        citation: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((text, heading)) = self.text_of(citation).filter(|_| self.reading.is_none())
        else {
            return;
        };
        let writable = self.writable;
        let pane = cx.new(|cx| RecordText::new(text, heading, writable, window, cx));
        cx.subscribe(&pane, |this, _, event: &RecordTextEvent, cx| {
            this.on_text(event, cx)
        })
        .detach();
        cx.observe(&pane, |this, pane, cx| {
            // "Go on correcting".
            if !pane.read(cx).is_asking() {
                this.leaving = None;
            }
            cx.notify();
        })
        .detach();
        self.text_of = citation.map(str::to_owned);
        self.text = Some(pane);
        let part = self.first_part();
        self.show_part(part);
        cx.notify();
    }

    fn on_text(&mut self, event: &RecordTextEvent, cx: &mut Context<Self>) {
        match event {
            RecordTextEvent::Close => {
                self.text = None;
                self.fit(cx);
            }
            RecordTextEvent::Discarded => {
                if let Some(event) = self.leaving.take() {
                    cx.emit(event);
                }
            }
            RecordTextEvent::Correct {
                original,
                translation,
            } => {
                if let Some((text, _)) = self.text_of(self.text_of.as_deref()) {
                    cx.emit(DocumentEvent::CorrectText {
                        citation: self.text_of.clone(),
                        note: text.note,
                        original: original.clone(),
                        translation: translation.clone(),
                    });
                }
            }
            RecordTextEvent::Part(index) => {
                let Some(citation) = self.text_of.clone() else {
                    return;
                };
                let parts = self.parts_of(&citation);
                match parts.get(*index) {
                    Some((media, _)) if *media != self.document.handle => {
                        let media = media.clone();
                        self.leave(DocumentEvent::Page(citation, media), cx);
                    }
                    Some((_, area)) => self.show_part(*area),
                    None => {}
                }
            }
        }
        cx.notify();
    }

    /// The parts of the record of a citation: their image and their frame.
    fn parts_of(&self, citation: &str) -> Vec<(Handle, Option<Rect>)> {
        let mut records = self.document.records();
        let at = records.find(|(_, c, _)| c.handle == citation);
        let parts = at.map(|(at, _, _)| self.document.parts_of(at));
        let parts = parts.unwrap_or_default().into_iter();
        parts.map(|part| (part.media, part.area)).collect()
    }

    /// The first frame of the record read on the image shown.
    fn first_part(&self) -> Option<Rect> {
        let parts = self.parts_of(self.text_of.as_deref()?);
        let mut here = parts.iter().filter(|(m, _)| *m == self.document.handle);
        here.find_map(|(_, area)| *area)
    }

    fn show_part(&mut self, area: Option<Rect>) {
        self.scale = None;
        self.pan = gpui::Point::default();
        self.on_frame = area;
    }

    /// The document was read again, or is another one: the text follows it, and is left when it is not that of this image.
    pub(super) fn follow_text(&mut self, same: bool, cx: &mut Context<Self>) {
        let Some(pane) = self.text.clone() else {
            return;
        };
        // Another image has the same text only for the same record.
        let found = self
            .text_of(self.text_of.as_deref())
            .filter(|_| same || self.text_of.is_some());
        match found {
            Some((text, heading)) => {
                pane.update(cx, |pane, cx| pane.set_text(text, heading, cx));
                if !same {
                    let part = self.first_part();
                    self.show_part(part);
                }
            }
            None => {
                self.text = None;
                self.on_frame = None;
            }
        }
    }

    /// Whether the text shown has something typed that is not kept.
    pub(super) fn is_text_changed(&self, cx: &gpui::App) -> bool {
        let text = self.text.as_ref();
        text.is_some_and(|text| text.read(cx).is_changed(cx))
    }

    /// While the user has not moved the image, it stays on the frame of the record, as wide as there is room for: the window and the text may change their width.
    pub(super) fn keep_on_frame(&mut self) {
        let Some(rect) = self.on_frame else {
            return;
        };
        let (w, h) = self.size();
        if w == 0 || h == 0 {
            return;
        }
        let [x1, y1, x2, y2] = self.lies(rect).map(|n| n as f32 / 100.);
        let (w, h) = (w as f32, h as f32);
        let area = self.area();
        let (wide, high) = (f32::from(area.size.width), f32::from(area.size.height));
        let framed = ((x2 - x1) * w).max(1.);
        let scale = f64::from((wide - 2. * AROUND) / framed);
        let scale = scale.min(selection::MAX_SCALE).max(self.fit_scale());
        let s = scale as f32;
        // From the centre of the area to where the picture is put.
        let left = (wide - framed * s) / 2. - x1 * w * s;
        let tall = (y2 - y1) * h * s;
        let top = if tall < high - 2. * OVER {
            (high - tall) / 2.
        } else {
            OVER
        };
        let top = top - y1 * h * s;
        self.pan = point(
            px(left - (wide - w * s) / 2.),
            px(top - (high - h * s) / 2.),
        );
        self.scale = Some(scale);
    }

    /// The pointer moves while the edge of the text is pulled.
    pub(super) fn pull_edge(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(pull) = self.pull else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            return self.release_edge();
        }
        let most = f32::from(self.viewport.get().width) - LEAST_IMAGE;
        let width = pull.width + f32::from(pull.from - event.position.x);
        self.wanted_width = width.min(most).max(LEAST);
        cx.notify();
    }

    /// The width chosen is the one the next text opens with.
    pub(super) fn release_edge(&mut self) {
        if self.pull.take().is_some() {
            crate::settings::set_record_text_width(self.wanted_width as i64);
        }
    }

    pub(super) fn render_text(
        &self,
        text: &gpui::Entity<RecordText>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let width = self.text_width(text.read(cx)) - EDGE;
        div()
            .id("document-text")
            .role(Role::Complementary)
            .aria_label(tr("Transcription"))
            .w(px(width + EDGE))
            .flex_none()
            .h_full()
            .flex()
            .bg(rgb(theme::PANEL))
            .text_color(rgb(theme::INK))
            .child(
                div()
                    .id("document-text-edge")
                    .debug_selector(|| "document-text-edge".to_owned())
                    .role(Role::Splitter)
                    .aria_label(tr("Width of the text"))
                    .tab_index(0)
                    .w(px(EDGE))
                    .flex_none()
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(rgb(theme::HOVER))
                    .hover(|d| d.bg(rgb(theme::ACCENT_TINT)))
                    .focus(|d| d.bg(rgb(theme::ACCENT_TINT)))
                    .cursor_col_resize()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                            no_selection(cx);
                            this.pull = Some(Pull {
                                from: event.position.x,
                                width,
                            });
                        }),
                    )
                    .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                        let by = match event.keystroke.key.as_str() {
                            "left" => STEP,
                            "right" => -STEP,
                            _ => return,
                        };
                        this.wanted_width = width + by;
                        cx.stop_propagation();
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w(px(4.))
                            .h(px(44.))
                            .rounded_full()
                            .bg(rgb(theme::MUTED)),
                    ),
            )
            .child(div().flex_1().min_w_0().h_full().child(text.clone()))
    }
}
