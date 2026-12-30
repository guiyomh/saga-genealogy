//! The full-screen document view of the D5 mockup, drawn: the image on a dark ground with zoom, fit and black and white, the previous and next documents of the person or family and their strip of thumbnails; on the right, the sources and citations, the people on the document with their regions, the transcription and what else uses the document.
//!
//! The regions of the people (`MediaRef` rectangles) are drawn on the image; a person's region can be drawn or redrawn with the mouse, with the rules of gramps/gui/widgets/selectionwidget.py (`crate::media::selection`), and the workspace saves it (`crate::media::document::save_region`). A click on a region selects its person, as the selection widget's click does. The picture can be turned by quarter turns, for the eye only (`DocumentView::rotate`); contrast, download and replacing the file of the mockup are not in this batch (`port/notes.md`, M7).

mod aside;
mod header;
mod records;
mod stage;
mod text;
mod viewport;

use std::cell::Cell;
use std::path::PathBuf;
use std::sync::Arc;

use gpui::{
    Context, Entity, EventEmitter, FocusHandle, Focusable, KeyDownEvent, MouseButton,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, RenderImage, Role, Size, Window, div, prelude::*,
    px, rgb, size,
};
use image::{DynamicImage, Frame};
use saga_db::dbconst::ObjKey;
use saga_model::baseobj::Handle;
use saga_model::mediaref::Rect;
use saga_usecases::edit::RecordFields;
use saga_usecases::transcription::Known;

use crate::failure::Failure;
use crate::i18n::tr;
use crate::media::document::Document;
use crate::media::imageutil;
use crate::media::reading::{Reading, ReadingEvent};
use crate::media::record_cards::RecordCards;
use crate::media::record_text::RecordText;
use crate::records::lines::MediaLine;
use crate::ui::{fonts, theme};

/// The height of the header.
pub const HEADER: f32 = 60.;
/// The width of the information panel.
pub const ASIDE: f32 = 360.;
/// The width of the panel that reads the handwriting.
pub const READING: f32 = 500.;
/// The free margin around the fitted image, for the arrows and the strip.
const MARGIN: Size<f32> = Size {
    width: 90.,
    height: 80.,
};
/// The longest side of the picture kept in memory; larger scans are scaled down for the screen, their regions still in percent of the file.
const MAX_TEXTURE: u32 = 6000;

/// The dark ground of the mockup.
pub(crate) const GROUND: u32 = 0x16201f;
pub(crate) const GROUND_LINE: u32 = 0x26312f;
pub(crate) const GROUND_TEXT: u32 = 0xe7ecea;
pub(crate) const GROUND_MUTED: u32 = 0x9fb0ab;
/// What the document view asks of the workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocumentEvent {
    Close,
    /// Show the document at this index of the strip.
    Show(usize),
    OpenPerson(Handle),
    /// Open an object of the panel: a citation, what it proves, or another object that uses the document.
    Open(ObjKey, Handle),
    /// Save a person's region: on their reference at `ref_index`, or on a new reference.
    SaveRegion {
        person: Handle,
        ref_index: Option<usize>,
        rect: Rect,
    },
    /// Save a frame of the record of a citation on the image: the one at `part` of its own, drawn again or taken away without a rectangle; one more without a part, for the rest of the record.
    FrameRecord {
        citation: Handle,
        part: Option<usize>,
        rect: Option<Rect>,
    },
    /// The record of the citation goes on over these other images.
    GoesOn(Handle, Vec<PathBuf>),
    /// Show another image of the record of the citation.
    Page(Handle, Handle),
    /// Choose another portrait for the person whose portrait this is.
    ChangePortrait,
    /// Edit the transcription note.
    EditNote(Handle),
    /// Keep the text of the record of a citation, or of the image itself, and its translation; `note` is the note the text is in.
    CorrectText {
        citation: Option<Handle>,
        note: Handle,
        original: String,
        translation: Option<String>,
    },
    /// Give records of the image the page, the number and the link typed.
    SaveRecords(Vec<RecordFields>),
    /// Add another record of this image.
    AnotherRecord,
    /// Take the image off a citation it was put on by mistake.
    TakeOff(Handle),
    /// Put the transcriptions kept with the images with their records.
    TidyTranscriptions,
}

/// Whose region is being drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrawTarget {
    /// The person at this index of `Document::people`.
    Person(usize),
    /// A new reference for this person: "Frame a person".
    New(Handle),
    /// The record to read.
    Record,
    /// The record at this index of `Document::citations`: the frame of it that is selected.
    Frame(usize),
    /// The rest of that record: one more frame.
    Rest(usize),
}

#[derive(Debug, Clone, Copy)]
enum Drag {
    Pan {
        start: Point<Pixels>,
        pan: Point<Pixels>,
    },
    Region {
        start: Point<Pixels>,
        current: Point<Pixels>,
    },
}

/// The document view.
pub struct DocumentView {
    pub document: Document,
    /// The documents of the person or family it was opened from, and the position of this one.
    pub strip: Vec<MediaLine>,
    pub index: usize,
    /// The thumbnails of the strip.
    strip_thumbs: Vec<Option<PathBuf>>,
    /// The person whose sheet opened the view: "Frame a person" draws a region for them.
    pub context_person: Option<(Handle, String)>,
    /// The portrait of that person, which the view offers to change.
    pub portrait: Option<Handle>,
    pub writable: bool,
    focus: FocusHandle,
    image: Option<Arc<RenderImage>>,
    /// The picture being decoded.
    pub loading: bool,
    pub load_error: Option<String>,
    /// The zoom: `None` fits the image to the window, else the scale of the file's pixels.
    pub scale: Option<f64>,
    pan: Point<Pixels>,
    pub black_and_white: bool,
    /// The quarter turns clockwise the picture is shown with: for the eye only, the file and the regions stay as they are.
    pub turns: u8,
    /// What the button that leaves the view says: "Back to the sheet", or "Close" from a list.
    pub back_label: String,
    pub drawing: Option<DrawTarget>,
    drag: Option<Drag>,
    /// The reading of the handwriting, in place of the information panel.
    pub reading: Option<Entity<Reading>>,
    /// The citation of the record being read; the image itself when `None`.
    pub reading_of: Option<Handle>,
    /// The images the reading goes over, one for each of its parts; empty for an image without a record.
    reading_media: Vec<Handle>,
    /// The part of the reading being framed.
    reading_at: usize,
    /// The text of a record, in place of the information panel.
    pub text: Option<Entity<RecordText>>,
    /// The citation of that record; the image itself when `None`.
    pub text_of: Option<Handle>,
    /// The width the user gave the text, and its edge while it is pulled.
    wanted_width: f32,
    /// The width it has in the window, at the last frame.
    text_wide: Option<f32>,
    pull: Option<text::Pull>,
    /// The frame the image is kept on until the user moves it.
    on_frame: Option<Rect>,
    /// The records of the image.
    pub cards: Entity<RecordCards>,
    /// What the tree knows of the record shown, for the reading.
    pub known: Known,
    /// What the user asked before the question about a text that is not kept.
    leaving: Option<DocumentEvent>,
    /// Whether what the cards ask is listened to: it takes the window, which the view has once drawn.
    watching: bool,
    /// The person whose region is highlighted.
    pub selected: Option<usize>,
    /// The window size at the last frame, for the mouse.
    viewport: Cell<Size<Pixels>>,
}

/// The most thumbnails under the document.
const STRIP: usize = 11;

/// The documents whose thumbnails are shown, `count` in all: those beside the one at `index`.
pub(crate) fn strip_of(count: usize, index: usize) -> std::ops::Range<usize> {
    let start = index
        .saturating_sub(STRIP / 2)
        .min(count.saturating_sub(STRIP));
    start..count.min(start + STRIP)
}

impl EventEmitter<DocumentEvent> for DocumentView {}

/// The reading asks the workspace to keep a text and to open the Preferences.
impl EventEmitter<ReadingEvent> for DocumentView {}

impl Focusable for DocumentView {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

/// Decode an image for the screen, in BGRA as GPUI draws it, in grey when asked.
pub fn render_image(path: &str, black_and_white: bool) -> Result<Arc<RenderImage>, Failure> {
    render_turned(path, black_and_white, 0)
}

/// A region in percent of the picture, as it lies once the picture is turned `turns` quarter turns clockwise.
pub fn turned(rect: [i32; 4], turns: u8) -> [i32; 4] {
    (0..turns % 4).fold(rect, |[x1, y1, x2, y2], _| [100 - y2, x1, 100 - y1, x2])
}

/// `render_image`, the picture turned `turns` quarter turns clockwise.
pub fn render_turned(
    path: &str,
    black_and_white: bool,
    turns: u8,
) -> Result<Arc<RenderImage>, Failure> {
    let mut picture = imageutil::open(std::path::Path::new(path))?;
    picture = match turns % 4 {
        1 => picture.rotate90(),
        2 => picture.rotate180(),
        3 => picture.rotate270(),
        _ => picture,
    };
    picture = no_longer_than(picture, MAX_TEXTURE);
    if black_and_white {
        picture = DynamicImage::ImageLuma8(picture.to_luma8());
    }
    Ok(for_screen(&picture))
}

/// A region of an image, or the whole of it, for the screen, at most `longest` pixels wide and high.
pub fn render_part(
    path: &std::path::Path,
    rect: Option<Rect>,
    longest: u32,
) -> Result<Arc<RenderImage>, Failure> {
    let picture = imageutil::crop_image(imageutil::open(path)?, rect);
    Ok(for_screen(&no_longer_than(picture, longest)))
}

fn no_longer_than(picture: DynamicImage, longest: u32) -> DynamicImage {
    if picture.width().max(picture.height()) <= longest {
        return picture;
    }
    picture.resize(longest, longest, image::imageops::FilterType::Triangle)
}

fn for_screen(picture: &DynamicImage) -> Arc<RenderImage> {
    let mut pixels = picture.to_rgba8();
    for pixel in pixels.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    Arc::new(RenderImage::new(vec![Frame::new(pixels)]))
}

impl DocumentView {
    pub fn new(
        document: Document,
        strip: Vec<MediaLine>,
        index: usize,
        strip_thumbs: Vec<Option<PathBuf>>,
        context_person: Option<(Handle, String)>,
        writable: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let person = context_person.as_ref().map(|(person, _)| person.clone());
        let cards = cx.new(|_| RecordCards::new(writable, false, person));
        cards.update(cx, |cards, cx| {
            cards.set_document(Some(document.clone()), cx)
        });
        let mut view = DocumentView {
            document,
            strip,
            index,
            strip_thumbs,
            context_person,
            portrait: None,
            writable,
            focus: cx.focus_handle(),
            image: None,
            loading: false,
            load_error: None,
            scale: None,
            pan: Point::default(),
            black_and_white: false,
            turns: 0,
            back_label: tr("Back to the sheet"),
            drawing: None,
            drag: None,
            reading: None,
            reading_of: None,
            reading_media: Vec::new(),
            reading_at: 0,
            text: None,
            text_of: None,
            wanted_width: crate::settings::record_text_width() as f32,
            text_wide: None,
            pull: None,
            on_frame: None,
            cards,
            known: Known::default(),
            leaving: None,
            watching: false,
            selected: None,
            viewport: Cell::new(size(px(1280.), px(800.))),
        };
        view.select_opened(cx);
        view.load(cx);
        view
    }

    /// Show another document of the strip (or the same one, read again after a change).
    pub fn set_document(&mut self, document: Document, index: usize, cx: &mut Context<Self>) {
        let same = document.handle == self.document.handle
            && document.image_path() == self.document.image_path();
        self.index = index;
        // The text asked to be kept is in the tree: the reading is over.
        let kept = self.reading.as_ref().is_some_and(|reading| {
            let (text, whole) = match &self.reading_of {
                // The text of a record over several images has that of the others too.
                Some(citation) => {
                    let mut records = document.records();
                    let record = records.find(|(_, c, _)| c.handle == *citation);
                    (record.and_then(|(_, _, r)| r.transcription.clone()), false)
                }
                None => (document.transcription.clone(), true),
            };
            text.is_some_and(|text| {
                let text = text.original;
                reading.read(cx).texts(cx).iter().any(|read| {
                    let (read, _) = saga_calc::translation::split(read);
                    !read.is_empty()
                        && if whole {
                            text == read
                        } else {
                            text.contains(read)
                        }
                })
            })
        });
        if kept || !same {
            self.reading = None;
        }
        // The frame selected stays so: a change may put its person in another place of the list.
        let selected = self.selected.and_then(|i| self.document.people.get(i));
        self.selected = selected.and_then(|p| {
            let mut people = document.people.iter();
            people.position(|q| q.person.handle == p.person.handle && q.ref_index == p.ref_index)
        });
        self.document = document;
        let shown = self.document.clone();
        self.cards
            .update(cx, |cards, cx| cards.set_document(Some(shown), cx));
        self.drawing = None;
        self.drag = None;
        if !same {
            self.scale = None;
            self.pan = Point::default();
            self.turns = 0;
            self.on_frame = None;
            self.select_opened(cx);
            self.image = None;
            self.load(cx);
        }
        self.follow_text(same, cx);
        // What was asked before the question about pages and numbers, now saved.
        if self.reading.is_none()
            && !self.is_changed(cx)
            && !self.is_text_changed(cx)
            && let Some(event) = self.leaving.take()
        {
            cx.emit(event);
        }
        cx.notify();
    }

    /// Whether the picture is shown.
    pub fn has_image(&self) -> bool {
        self.image.is_some()
    }

    /// Decode the picture on a background thread.
    fn load(&mut self, cx: &mut Context<Self>) {
        self.load_error = None;
        let Some(path) = self.document.image_path().map(str::to_owned) else {
            self.loading = false;
            return;
        };
        self.loading = true;
        let gray = self.black_and_white;
        let turns = self.turns;
        let handle = self.document.handle.clone();
        let task = cx
            .background_executor()
            .spawn(async move { render_turned(&path, gray, turns) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                if this.document.handle != handle
                    || this.black_and_white != gray
                    || this.turns != turns
                {
                    return;
                }
                this.loading = false;
                match result {
                    Ok(image) => this.image = Some(image),
                    Err(Failure(error)) => this.load_error = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Black and white on or off: the picture is decoded again.
    pub fn toggle_black_and_white(&mut self, cx: &mut Context<Self>) {
        self.black_and_white = !self.black_and_white;
        self.load(cx);
        cx.notify();
    }

    /// The size of the picture as it is shown: its sides change places at an odd quarter turn.
    pub fn size(&self) -> (u32, u32) {
        let (w, h) = self.document.size();
        if self.turns % 2 == 1 { (h, w) } else { (w, h) }
    }

    fn turn_to(&mut self, turns: u8, cx: &mut Context<Self>) {
        self.turns = turns % 4;
        self.scale = None;
        self.pan = Point::default();
        self.drag = None;
        self.image = None;
        self.load(cx);
        cx.notify();
    }

    /// Turn the picture a quarter turn clockwise, for a record scanned on its side: nothing is written, and a region is drawn on the picture as the file has it.
    pub fn rotate(&mut self, cx: &mut Context<Self>) {
        self.drawing = None;
        self.turn_to(self.turns + 1, cx);
    }

    /// The width of the panel on the right.
    fn aside_width(&self) -> f32 {
        if self.reading.is_some() {
            READING
        } else {
            self.text_wide.unwrap_or(ASIDE)
        }
    }

    /// Open the reading of the handwriting, for the record of `citation`: its frames only are read, on each of its images, in their order. Without one, for the only record of the image, or for the image when it has none; an image with several records is not read as one.
    pub fn open_reading(
        &mut self,
        citation: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(image) = self.document.image_path().map(PathBuf::from) else {
            return;
        };
        if !self.writable || self.reading.is_some() {
            return;
        }
        let several = self.document.records().count() > 1;
        let record = self
            .document
            .records()
            .find(|(_, c, _)| citation.map_or(!several, |handle| c.handle == handle))
            .map(|(i, c, r)| (self.document.parts_of(i), c.handle.clone(), r.known.clone()));
        if record.is_none() && several {
            return;
        }
        let known = record.as_ref().map_or(&self.known, |(_, _, known)| known);
        let parts = record.as_ref().map(|(parts, _, _)| parts.as_slice());
        let parts = parts.unwrap_or_default();
        let files = match parts {
            [] => vec![(image, String::new())],
            parts => parts
                .iter()
                .map(|p| (p.file.clone(), p.name.clone()))
                .collect(),
        };
        let reading = cx.new(|cx| Reading::new(files, known, window, cx));
        reading.update(cx, |reading, cx| {
            for (i, part) in parts.iter().enumerate() {
                reading.set_area(i, part.area, cx);
                if part.media != self.document.handle {
                    reading.keep_area(i);
                }
            }
        });
        self.text = None;
        self.on_frame = None;
        self.reading_media = parts.iter().map(|part| part.media.clone()).collect();
        self.reading_of = record.map(|(_, handle, _)| handle);
        cx.subscribe(&reading, |this, _, event: &ReadingEvent, cx| match event {
            ReadingEvent::Frame(index) => {
                this.reading_at = *index;
                this.start_drawing(DrawTarget::Record, cx);
            }
            ReadingEvent::Close => {
                this.reading = None;
                this.drawing = None;
                if let Some(event) = this.leaving.take() {
                    cx.emit(event);
                }
                cx.notify();
            }
            ReadingEvent::Keep(_) | ReadingEvent::Preferences => cx.emit(event.clone()),
        })
        .detach();
        cx.observe(&reading, |this, reading, cx| {
            // "Go on correcting".
            if !reading.read(cx).is_asking() {
                this.leaving = None;
            }
            cx.notify();
        })
        .detach();
        self.reading = Some(reading);
        cx.notify();
    }

    /// Close the view or show another document, after a question when a text that was read is not kept.
    pub fn leave(&mut self, event: DocumentEvent, cx: &mut Context<Self>) {
        match &self.reading {
            Some(reading) if reading.read(cx).has_text(cx) => {
                self.leaving = Some(event);
                reading
                    .clone()
                    .update(cx, |reading, cx| reading.ask_to_leave(cx));
            }
            _ if self.is_text_changed(cx) => {
                self.leaving = Some(event);
                if let Some(text) = self.text.clone() {
                    text.update(cx, |text, cx| text.ask_to_leave(cx));
                }
            }
            _ if self.is_changed(cx) => {
                self.leaving = Some(event);
                cx.notify();
            }
            _ => cx.emit(event),
        }
    }

    /// Previous or next document of the strip.
    pub fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let len = self.strip.len();
        if len < 2 {
            return;
        }
        let index = if forward {
            (self.index + 1) % len
        } else {
            (self.index + len - 1) % len
        };
        self.leave(DocumentEvent::Show(index), cx);
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &Window, cx: &mut Context<Self>) {
        // The keys of the picture are letters in a field of the reading.
        if !self.focus.is_focused(window) && event.keystroke.key != "escape" {
            return;
        }
        match event.keystroke.key.as_str() {
            "escape" if self.drawing.is_some() => {
                self.drawing = None;
                cx.notify();
            }
            "escape" => match self.text.clone() {
                Some(text) => text.update(cx, |text, cx| text.escape(cx)),
                None => self.leave(DocumentEvent::Close, cx),
            },
            "left" => self.step(false, cx),
            "right" => self.step(true, cx),
            "+" | "=" => self.zoom_in(cx),
            "-" => self.zoom_out(cx),
            "0" => self.fit(cx),
            _ => {}
        }
    }
}

impl Render for DocumentView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.viewport.set(window.viewport_size());
        let text = self.text.as_ref();
        self.text_wide = text.map(|text| self.text_width(text.read(cx)));
        self.keep_on_frame();
        let extending = matches!(self.drawing, Some(DrawTarget::Rest(_)));
        let asking = self.leaving.is_some();
        self.cards.update(cx, |cards, _| {
            cards.extending = extending;
            cards.asking = asking;
        });
        if !self.watching {
            self.watching = true;
            cx.subscribe_in(&self.cards.clone(), window, Self::on_cards)
                .detach();
        }
        div()
            .id("document-view")
            .role(Role::Dialog)
            .aria_label(self.document.title.clone())
            .track_focus(&self.focus)
            .absolute()
            .inset_0()
            // Over the window: a click on the document view must not reach the view under it.
            .occlude()
            .flex()
            .bg(rgb(GROUND))
            .font_family(fonts::TEXT)
            .on_key_down(
                cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    this.on_key(event, window, cx)
                }),
            )
            .on_mouse_move(
                cx.listener(|this, event: &MouseMoveEvent, _, cx| this.pull_edge(event, cx)),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, _| this.release_edge()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(self.render_header(cx))
                    .child(self.render_stage(cx)),
            )
            .child(match (&self.reading, &self.text) {
                (None, Some(text)) => self.render_text(text, cx).into_any_element(),
                (None, None) => self.render_aside(cx).into_any_element(),
                (Some(reading), _) => div()
                    .id("document-reading")
                    .role(Role::Complementary)
                    .aria_label(tr("Read the handwriting"))
                    .w(px(READING))
                    .flex_none()
                    .h_full()
                    .bg(rgb(0xfbfbf9))
                    .text_color(rgb(theme::INK))
                    .child(reading.clone())
                    .into_any_element(),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::strip_of;

    #[test]
    fn the_strip_stays_around_the_document() {
        assert_eq!(strip_of(3, 1), 0..3);
        assert_eq!(strip_of(100, 0), 0..11);
        assert_eq!(strip_of(100, 50), 45..56);
        assert_eq!(strip_of(100, 99), 89..100);
        assert_eq!(strip_of(0, 0), 0..0);
    }
}
