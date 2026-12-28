//! The full-screen document view of the D5 mockup, drawn: the image on a dark ground with zoom, fit and black and white, the previous and next documents of the person or family and their strip of thumbnails; on the right, the sources and citations, the people on the document with their regions, the transcription and what else uses the document.
//!
//! The regions of the people (`MediaRef` rectangles) are drawn on the image; a person's region can be drawn or redrawn with the mouse, with the rules of gramps/gui/widgets/selectionwidget.py (`crate::media::selection`), and the workspace saves it (`crate::media::document::save_region`). A click on a region selects its person, as the selection widget's click does. The picture can be turned by quarter turns, for the eye only (`DocumentView::rotate`); contrast, download and replacing the file of the mockup are not in this batch (`port/notes.md`, M7).

use std::cell::Cell;
use std::path::PathBuf;
use std::sync::Arc;

use gpui::{
    AnyElement, Bounds, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight,
    ImageSource, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ObjectFit, PinchEvent, Pixels, Point, RenderImage, Role, ScrollEvent, SharedString, Size,
    Window, div, img, point, prelude::*, px, rgb, rgba, size,
};
use image::{DynamicImage, Frame};
use saga_db::dbconst::ObjKey;
use saga_model::baseobj::Handle;
use saga_model::mediaref::Rect;
use saga_usecases::transcription::Known;

use crate::failure::Failure;
use crate::i18n::{gramps, tr};
use crate::media::document::Document;
use crate::media::imageutil;
use crate::media::reading::{Reading, ReadingEvent};
use crate::media::selection::{self, RESIZE_RATIO};
use crate::person::sheet::model::MediaLine;
use crate::records::list::components::record_card::record_card;
use crate::ui::picture::thumbnail;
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
/// The frame of a person on the picture: an orange that shows on white paper as on the black edge of a scan.
const FRAME: u32 = 0xd9480f;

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
    /// Edit the transcription note.
    EditNote(Handle),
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
    /// What the tree knows of the record shown, for the reading.
    pub known: Known,
    /// What the user asked before the question about a text that is not kept.
    leaving: Option<DocumentEvent>,
    /// The person whose region is highlighted.
    pub selected: Option<usize>,
    /// The window size at the last frame, for the mouse.
    viewport: Cell<Size<Pixels>>,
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
    if picture.width().max(picture.height()) > MAX_TEXTURE {
        picture = picture.resize(
            MAX_TEXTURE,
            MAX_TEXTURE,
            image::imageops::FilterType::Triangle,
        );
    }
    if black_and_white {
        picture = DynamicImage::ImageLuma8(picture.to_luma8());
    }
    let mut pixels = picture.to_rgba8();
    for pixel in pixels.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    Ok(Arc::new(RenderImage::new(vec![Frame::new(pixels)])))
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
        let mut view = DocumentView {
            document,
            strip,
            index,
            strip_thumbs,
            context_person,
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
            known: Known::default(),
            leaving: None,
            selected: None,
            viewport: Cell::new(size(px(1280.), px(800.))),
        };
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
            document.transcription.as_ref().is_some_and(|(_, text)| {
                reading.read(cx).texts(cx).iter().any(|t| t.trim() == text)
            })
        });
        if kept || !same {
            self.reading = None;
        }
        self.document = document;
        self.drawing = None;
        self.drag = None;
        if self
            .selected
            .is_some_and(|i| i >= self.document.people.len())
        {
            self.selected = None;
        }
        if !same {
            self.scale = None;
            self.pan = Point::default();
            self.turns = 0;
            self.selected = None;
            self.image = None;
            self.load(cx);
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
            ASIDE
        }
    }

    /// Open the reading of the handwriting.
    pub fn open_reading(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(image) = self.document.image_path().map(PathBuf::from) else {
            return;
        };
        if !self.writable || self.reading.is_some() {
            return;
        }
        let reading =
            cx.new(|cx| Reading::new(vec![(image, String::new())], &self.known, window, cx));
        cx.subscribe(&reading, |this, _, event: &ReadingEvent, cx| match event {
            ReadingEvent::Frame(_) => this.start_drawing(DrawTarget::Record, cx),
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
            _ => cx.emit(event),
        }
    }

    /// The area of the picture: the window under the header, left of the panel.
    fn area(&self) -> Bounds<Pixels> {
        let viewport = self.viewport.get();
        Bounds::new(
            point(px(0.), px(HEADER)),
            size(
                (viewport.width - px(self.aside_width())).max(px(100.)),
                (viewport.height - px(HEADER)).max(px(100.)),
            ),
        )
    }

    /// The scale that fits the picture in its area.
    pub fn fit_scale(&self) -> f64 {
        let (w, h) = self.size();
        if w == 0 || h == 0 {
            return 1.0;
        }
        let area = self.area();
        let target_w =
            (f64::from(f32::from(area.size.width)) - 2. * f64::from(MARGIN.width)).max(50.);
        let target_h =
            (f64::from(f32::from(area.size.height)) - 2. * f64::from(MARGIN.height)).max(50.);
        selection::scale_to_fit(f64::from(w), f64::from(h), target_w, target_h)
    }

    /// The scale in use.
    pub fn current_scale(&self) -> f64 {
        self.scale.unwrap_or_else(|| self.fit_scale())
    }

    /// `zoom_in` of the selection widget: one step about the centre, up to `selection::MAX_SCALE`.
    pub fn zoom_in(&mut self, cx: &mut Context<Self>) {
        self.zoom_about(RESIZE_RATIO, self.area().center(), cx);
    }

    /// `zoom_out`.
    pub fn zoom_out(&mut self, cx: &mut Context<Self>) {
        self.zoom_about(1. / RESIZE_RATIO, self.area().center(), cx);
    }

    /// Multiply the scale by `ratio`, the point of the picture at `anchor` (a window position) staying in its place.
    pub fn zoom_about(&mut self, ratio: f64, anchor: Point<Pixels>, cx: &mut Context<Self>) {
        let now = self.current_scale();
        let allowed = if ratio > 1. {
            selection::can_zoom_in(now)
        } else {
            selection::can_zoom_out(self.size(), now)
        };
        if !allowed {
            return;
        }
        // A tiny picture may be fitted at more than the limit.
        let scale = (now * ratio).min(selection::MAX_SCALE.max(now));
        self.pan = if scale <= self.fit_scale() {
            Point::default()
        } else {
            let anchor = anchor - self.area().center();
            let pan = |pan: Pixels, anchor: Pixels| {
                px(selection::pan_about(pan.into(), anchor.into(), scale / now))
            };
            point(pan(self.pan.x, anchor.x), pan(self.pan.y, anchor.y))
        };
        self.scale = Some(scale);
        cx.notify();
    }

    /// Fit the picture to the window again.
    pub fn fit(&mut self, cx: &mut Context<Self>) {
        self.scale = None;
        self.pan = Point::default();
        cx.notify();
    }

    /// Where the picture is drawn, in window coordinates.
    pub fn image_frame(&self) -> Bounds<Pixels> {
        let (w, h) = self.size();
        let scale = self.current_scale() as f32;
        let image_size = size(px(w as f32 * scale), px(h as f32 * scale));
        let area = self.area();
        let origin =
            area.center() - point(image_size.width / 2., image_size.height / 2.) + self.pan;
        Bounds::new(origin, image_size)
    }

    /// A window position in pixels of the file.
    fn to_image(&self, position: Point<Pixels>) -> (f64, f64) {
        let frame = self.image_frame();
        let scale = self.current_scale();
        (
            f64::from(f32::from(position.x - frame.origin.x)) / scale,
            f64::from(f32::from(position.y - frame.origin.y)) / scale,
        )
    }

    /// A position in percent of the picture as a window position.
    fn percent_to_window(&self, x: i32, y: i32) -> Point<Pixels> {
        let frame = self.image_frame();
        point(
            frame.origin.x + frame.size.width * (x as f32 / 100.),
            frame.origin.y + frame.size.height * (y as f32 / 100.),
        )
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

    /// Start drawing a region.
    pub fn start_drawing(&mut self, target: DrawTarget, cx: &mut Context<Self>) {
        if !self.writable || self.document.image_path().is_none() {
            return;
        }
        if let DrawTarget::Person(i) = &target {
            self.selected = Some(*i);
        }
        if self.turns != 0 {
            self.turn_to(0, cx);
        }
        self.drawing = Some(target);
        cx.notify();
    }

    /// The end of a drag drawn from `start` to `end` (window positions): the region of the person drawn for, if the drag is a region (`selection::drag_region`); else a click, which selects the smallest region under it (`_find_region`).
    pub fn finish_drag(
        &mut self,
        start: Point<Pixels>,
        end: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let screen = |p: Point<Pixels>| (f64::from(f32::from(p.x)), f64::from(f32::from(p.y)));
        let region = selection::drag_region(
            self.size(),
            self.to_image(start),
            self.to_image(end),
            screen(start),
            screen(end),
        );
        match (region, self.drawing.take()) {
            (Some(rect), Some(target)) => {
                let (person, ref_index) = match target {
                    DrawTarget::Record => {
                        if let Some(reading) = &self.reading {
                            reading.update(cx, |reading, cx| reading.set_area(0, Some(rect), cx));
                        }
                        cx.notify();
                        return;
                    }
                    DrawTarget::Person(i) => {
                        let Some(p) = self.document.people.get(i) else {
                            return;
                        };
                        (p.person.handle.clone(), Some(p.ref_index))
                    }
                    DrawTarget::New(handle) => (handle, None),
                };
                cx.emit(DocumentEvent::SaveRegion {
                    person,
                    ref_index,
                    rect,
                });
            }
            (None, drawing) => {
                self.drawing = drawing;
                if self.drawing.is_none() {
                    self.select_at(end);
                }
            }
            (Some(_), None) => {}
        }
        cx.notify();
    }

    /// Select the person of the smallest region under a window position.
    fn select_at(&mut self, position: Point<Pixels>) {
        let (w, h) = self.size();
        if w == 0 || h == 0 {
            return;
        }
        let (x, y) = self.to_image(position);
        let (px_, py_) = selection::real_to_proportional((w, h), (x, y));
        let regions: Vec<(usize, [i32; 4])> = self
            .document
            .people
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                p.rect.map(|r| {
                    let r = turned(
                        selection::order_coordinates((r[0], r[1]), (r[2], r[3])),
                        self.turns,
                    );
                    (i, r)
                })
            })
            .collect();
        let rects: Vec<[i32; 4]> = regions.iter().map(|(_, r)| *r).collect();
        self.selected = selection::find_region(&rects, px_, py_).map(|i| regions[i].0);
    }

    /// Draw a region from one point of the picture to another, given in percent: what a drag with the mouse does; for the tests.
    pub fn drag_percent(&mut self, from: (i32, i32), to: (i32, i32), cx: &mut Context<Self>) {
        let start = self.percent_to_window(from.0, from.1);
        let end = self.percent_to_window(to.0, to.1);
        self.finish_drag(start, end, cx);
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
            "escape" => self.leave(DocumentEvent::Close, cx),
            "left" => self.step(false, cx),
            "right" => self.step(true, cx),
            "+" | "=" => self.zoom_in(cx),
            "-" => self.zoom_out(cx),
            "0" => self.fit(cx),
            _ => {}
        }
    }

    fn tool(
        id: &'static str,
        label: String,
        glyph: impl Into<SharedString>,
        on: bool,
    ) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(label)
            .h(px(36.))
            .min_w(px(36.))
            .px_2()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(9.))
            .text_color(rgb(GROUND_TEXT))
            .text_size(px(15.))
            .cursor_pointer()
            .when(on, |d| d.bg(rgb(0x2b3835)))
            .hover(|d| d.bg(rgb(0x2b3835)))
            .child(glyph.into())
    }

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let separator = || div().w(px(1.)).h(px(24.)).bg(rgb(0x33403d));
        let percent = format!("{} %", (self.current_scale() * 100.).round());
        div()
            .h(px(HEADER))
            .flex_none()
            .flex()
            .items_center()
            .gap_3()
            .px_5()
            .border_b_1()
            .border_color(rgb(GROUND_LINE))
            .text_color(rgb(GROUND_TEXT))
            .child(
                Self::tool("document-close", tr("Close"), "×", false)
                    .text_size(px(20.))
                    .on_click(cx.listener(|this, _, _, cx| this.leave(DocumentEvent::Close, cx))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(
                        div()
                            .font_family(fonts::TITLE)
                            .text_size(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.document.title.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(GROUND_MUTED))
                            .child(self.document.path.clone()),
                    ),
            )
            .child(div().flex_1())
            .when(self.strip.len() > 1, |d| {
                d.child(
                    div()
                        .text_size(px(13.))
                        .text_color(rgb(GROUND_MUTED))
                        .child(format!("{} / {}", self.index + 1, self.strip.len())),
                )
                .child(separator())
            })
            .child(
                div()
                    .id("document-tools")
                    .role(Role::Toolbar)
                    .aria_label(tr("Image tools"))
                    .flex()
                    .items_center()
                    .gap_0p5()
                    .child(
                        Self::tool("document-zoom-out", tr("Zoom out"), "−", false)
                            .on_click(cx.listener(|this, _, _, cx| this.zoom_out(cx))),
                    )
                    .child(
                        div()
                            .w(px(56.))
                            .text_center()
                            .text_size(px(13.))
                            .child(percent),
                    )
                    .child(
                        Self::tool("document-zoom-in", tr("Zoom in"), "+", false)
                            .on_click(cx.listener(|this, _, _, cx| this.zoom_in(cx))),
                    )
                    .child(
                        Self::tool(
                            "document-fit",
                            tr("Fit to window"),
                            "⤢",
                            self.scale.is_none(),
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.fit(cx))),
                    )
                    .child(
                        Self::tool("document-rotate", tr("Rotate"), "↻", self.turns != 0)
                            .on_click(cx.listener(|this, _, _, cx| this.rotate(cx))),
                    )
                    .child(
                        Self::tool(
                            "document-bw",
                            tr("Black and white"),
                            tr("B/W"),
                            self.black_and_white,
                        )
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_black_and_white(cx))),
                    ),
            )
    }

    fn render_stage(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut stage = div()
            .id("document-stage")
            .role(Role::Group)
            .aria_label(self.document.title.clone())
            .flex_1()
            .min_h_0()
            .relative()
            .overflow_hidden()
            .when(self.drawing.is_some(), |d| d.cursor_crosshair());
        if let Some(reason) = self
            .document
            .no_image_reason()
            .or_else(|| self.load_error.clone())
        {
            stage = stage.child(
                div()
                    .id("document-missing")
                    .role(Role::Status)
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .p_8()
                    .text_color(rgb(GROUND_MUTED))
                    .text_size(px(14.))
                    .child(reason),
            );
        } else if let Some(image) = &self.image {
            let frame = self.image_frame();
            let area = self.area();
            let local = |p: Point<Pixels>| p - area.origin;
            let origin = local(frame.origin);
            let mut picture = div()
                .absolute()
                .left(origin.x)
                .top(origin.y)
                .w(frame.size.width)
                .h(frame.size.height)
                .shadow_lg()
                .child(
                    img(ImageSource::Render(image.clone()))
                        .size_full()
                        .object_fit(ObjectFit::Fill),
                );
            for (i, person) in self.document.people.iter().enumerate() {
                let Some(r) = person.rect else {
                    continue;
                };
                let r = turned(
                    selection::order_coordinates((r[0], r[1]), (r[2], r[3])),
                    self.turns,
                );
                let selected = self.selected == Some(i);
                let left = frame.size.width * (r[0] as f32 / 100.);
                let top = frame.size.height * (r[1] as f32 / 100.);
                let width = frame.size.width * ((r[2] - r[0]) as f32 / 100.);
                let height = frame.size.height * ((r[3] - r[1]) as f32 / 100.);
                picture = picture
                    .child(
                        div()
                            .absolute()
                            .left(left)
                            .top(top)
                            .w(width)
                            .h(height)
                            .border(px(3.))
                            .rounded(px(4.))
                            .border_color(rgb(if selected { theme::ACCENT } else { FRAME }))
                            .when(selected, |d| d.bg(rgba(0x0f6a6224))),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(left)
                            .top(top - px(22.))
                            .px_2()
                            .rounded(px(5.))
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .bg(rgb(if selected { theme::ACCENT } else { FRAME }))
                            .text_color(rgb(0xffffff))
                            .child(person.label()),
                    );
            }
            if let Some(r) = self.reading.as_ref().and_then(|r| r.read(cx).area(0)) {
                let r = turned(r, self.turns);
                picture = picture.child(
                    div()
                        .id("document-record")
                        .absolute()
                        .left(frame.size.width * (r[0] as f32 / 100.))
                        .top(frame.size.height * (r[1] as f32 / 100.))
                        .w(frame.size.width * ((r[2] - r[0]) as f32 / 100.))
                        .h(frame.size.height * ((r[3] - r[1]) as f32 / 100.))
                        .border_2()
                        .border_color(rgb(theme::ACCENT)),
                );
            }
            if let Some(Drag::Region { start, current }) = self.drag {
                let rect = selection::order_coordinates(
                    (start.x - frame.origin.x, start.y - frame.origin.y),
                    (current.x - frame.origin.x, current.y - frame.origin.y),
                );
                picture = picture.child(
                    div()
                        .absolute()
                        .left(rect[0])
                        .top(rect[1])
                        .w(rect[2] - rect[0])
                        .h(rect[3] - rect[1])
                        .border_2()
                        .border_color(rgb(theme::ACCENT))
                        .bg(rgba(0x0f6a6224)),
                );
            }
            stage = stage.child(picture);
        } else if self.loading {
            stage = stage.child(
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(rgb(GROUND_MUTED))
                    .child(tr("Loading…")),
            );
        }
        if self.drawing.is_some() {
            stage = stage.child(
                div()
                    .absolute()
                    .top(px(14.))
                    .left_0()
                    .right_0()
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .px_3()
                            .py_1()
                            .rounded(px(8.))
                            .bg(rgb(theme::ACCENT))
                            .text_color(rgb(0xffffff))
                            .text_size(px(13.))
                            .child(if self.drawing == Some(DrawTarget::Record) {
                                tr("Drag over the picture to frame the record · Esc cancels")
                            } else {
                                tr("Drag over the picture to frame the person · Esc cancels")
                            }),
                    ),
            );
        }
        let arrow = |id: &'static str, label: String, glyph: &'static str, left: bool| {
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(label)
                .absolute()
                .top(px(0.))
                .bottom(px(0.))
                // Over the stage: a click on the arrow must not start a drag or pick a region.
                .occlude()
                .when(left, |d| d.left(px(18.)))
                .when(!left, |d| d.right(px(18.)))
                .flex()
                .items_center()
                .child(
                    div()
                        .size(px(44.))
                        .rounded_full()
                        .bg(rgb(GROUND_LINE))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(22.))
                        .text_color(rgb(GROUND_TEXT))
                        .cursor_pointer()
                        .child(glyph),
                )
        };
        if self.strip.len() > 1 {
            stage = stage
                .child(
                    arrow("document-previous", tr("Previous document"), "‹", true)
                        .on_click(cx.listener(|this, _, _, cx| this.step(false, cx))),
                )
                .child(
                    arrow("document-next", tr("Next document"), "›", false)
                        .on_click(cx.listener(|this, _, _, cx| this.step(true, cx))),
                )
                .child(self.render_strip(cx));
        }
        stage
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    window.focus(&this.focus, cx);
                    this.drag = Some(if this.drawing.is_some() {
                        Drag::Region {
                            start: event.position,
                            current: event.position,
                        }
                    } else {
                        Drag::Pan {
                            start: event.position,
                            pan: this.pan,
                        }
                    });
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                if event.pressed_button != Some(MouseButton::Left) {
                    return;
                }
                match &mut this.drag {
                    Some(Drag::Pan { start, pan }) => {
                        this.pan = *pan + (event.position - *start);
                        cx.notify();
                    }
                    Some(Drag::Region { current, .. }) => {
                        *current = event.position;
                        cx.notify();
                    }
                    None => {}
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, event: &MouseUpEvent, _, cx| match this.drag.take() {
                    Some(Drag::Region { start, .. }) => this.finish_drag(start, event.position, cx),
                    Some(Drag::Pan { start, .. }) => {
                        let moved = event.position - start;
                        if f32::from(moved.x).abs() < 3. && f32::from(moved.y).abs() < 3. {
                            this.select_at(event.position);
                            cx.notify();
                        }
                    }
                    None => {}
                }),
            )
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| {
                let delta = event.delta.pixel_delta(px(20.));
                if event.modifiers.platform || event.modifiers.control {
                    if delta.y != px(0.) {
                        let ratio = selection::wheel_ratio(delta.y.into());
                        this.zoom_about(ratio, event.position, cx);
                    }
                } else {
                    this.pan += delta;
                    cx.notify();
                }
            }))
            .on_pinch(cx.listener(|this, event: &PinchEvent, _, cx| {
                if event.delta != 0. {
                    let ratio = selection::pinch_ratio(event.delta);
                    this.zoom_about(ratio, event.position, cx);
                }
            }))
            .into_any_element()
    }

    fn render_strip(&self, cx: &mut Context<Self>) -> impl IntoElement {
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
        for (i, line) in self.strip.iter().enumerate() {
            let current = i == self.index;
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
                    )),
            );
        }
        strip = strip.child(row);
        strip
    }

    /// The name of an object, which a click opens. An object that only has an editor is plain text in a tree that cannot be written.
    fn object_link(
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

    fn render_aside(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let cap = |text: String| {
            div()
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::MUTED))
                .child(text.to_uppercase())
        };
        let small_link = |id: SharedString, text: String| {
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(text.clone())
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(theme::ACCENT))
                .cursor_pointer()
                .hover(|d| d.underline())
                .child(text)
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

        // Sources and citations.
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
        let levels = crate::records::editor::confidence_labels();
        for (i, citation) in doc.citations.iter().enumerate() {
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
        body = body.child(sources);

        // The people on the document.
        let frame_person = self.context_person.clone().filter(|(h, _)| {
            let mut there = doc.people.iter().flat_map(|p| p.cards());
            self.writable && !there.any(|card| &card.handle == h)
        });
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
                            small_link(
                                "document-frame".into(),
                                tr("+ Frame %s").replace("%s", &name),
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.start_drawing(DrawTarget::New(handle.clone()), cx)
                                },
                            )),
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
        for (i, person) in doc.people.iter().enumerate() {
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
                        d.child(
                            small_link(SharedString::from(format!("document-draw-{i}")), label)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.start_drawing(DrawTarget::Person(i), cx)
                                })),
                        )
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
        body = body.child(people);

        // The transcription.
        let note = doc.transcription.clone();
        body = body.child(
            div()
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
                        .when(self.writable && doc.image_path().is_some(), |d| {
                            d.child(
                                small_link("document-read".into(), tr("Read the handwriting"))
                                    .debug_selector(|| "document-read".to_owned())
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_reading(window, cx)
                                    })),
                            )
                        })
                        .when_some(note.clone().filter(|_| self.writable), |d, (handle, _)| {
                            d.child(
                                small_link("document-edit-note".into(), tr("Edit")).on_click(
                                    cx.listener(move |_, _, _, cx| {
                                        cx.emit(DocumentEvent::EditNote(handle.clone()))
                                    }),
                                ),
                            )
                        }),
                )
                .child(match note {
                    Some((_, text)) => div()
                        .text_size(px(13.))
                        .line_height(px(21.))
                        .text_color(rgb(0x3d474f))
                        .bg(rgb(theme::PANEL))
                        .rounded(px(10.))
                        .px_3()
                        .py_3()
                        .border_1()
                        .border_color(rgb(theme::LINE))
                        .child(text),
                    None => div()
                        .text_size(px(13.))
                        .text_color(rgb(theme::MUTED))
                        .child(tr("No transcription.")),
                }),
        );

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
                            crate::records::editor::button(
                                "document-edit-media",
                                tr("Edit the media"),
                                false,
                            )
                            .debug_selector(|| "document-edit-media".to_owned())
                            .on_click(cx.listener(
                                move |_, _, _, cx| {
                                    cx.emit(DocumentEvent::Open(ObjKey::Media, media.clone()))
                                },
                            )),
                        )
                    })
                    .child(
                        crate::records::editor::button(
                            "document-back",
                            self.back_label.clone(),
                            true,
                        )
                        .flex_1()
                        .text_center()
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(DocumentEvent::Close))),
                    ),
            )
    }
}

impl Render for DocumentView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.viewport.set(window.viewport_size());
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
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(self.render_header(cx))
                    .child(self.render_stage(cx)),
            )
            .child(match &self.reading {
                Some(reading) => div()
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
                None => self.render_aside(cx).into_any_element(),
            })
    }
}
