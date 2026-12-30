//! The images of a record beside the fields of the editor of its citation, or of one of its media, to read the number and the names while typing them: a Saga addition (`port/plans/record-image.md`, `port/notes.md`, M7).
//!
//! One image at a time, fitted to its frame, with zoom, drag and wheel. In the media editor it fills its side on a dark ground, in colour or in black and white, and a part of an image can be framed, for the reading of the handwriting; the full-screen document view (`crate::media::document_view`) keeps the regions, the strip and the transcription.

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, Bounds, Context, EventEmitter, ImageSource, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ObjectFit, PinchEvent, Pixels, Point, RenderImage, Role,
    ScrollEvent, Size, Window, canvas, div, img, point, prelude::*, px, rgb, rgba, size,
};

use saga_model::mediaref::Rect;

use crate::i18n::tr;
use crate::media::document_view::{GROUND, GROUND_LINE, GROUND_MUTED, GROUND_TEXT, render_image};
use crate::media::selection;
use crate::ui::form::button;
use crate::ui::theme;

/// The height of the frame.
const HEIGHT: f32 = 520.;
/// What one zoom step multiplies the scale by.
const STEP: f64 = 1.4;
/// The largest zoom, in screen pixels for one pixel of the image.
const MAX_SCALE: f32 = selection::MAX_SCALE as f32;

/// The frames of the other records of an image: grey.
const OTHER: u32 = 0x56627a;

/// What the images ask of the editor that shows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PictureEvent {
    /// A part of the image of this index was framed, in percent of it.
    Framed(usize, Rect),
    /// Show the image over the whole editor, or beside the fields again.
    Expand,
    /// The mark at this place was clicked.
    Picked(usize),
}

/// A frame drawn on an image, with a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Mark {
    /// The image it is on.
    pub(crate) image: usize,
    pub(crate) rect: Rect,
    pub(crate) label: String,
    pub(crate) color: u32,
    /// Whether it is the current one, which has a tint.
    pub(crate) current: bool,
}

/// The images of a record.
pub struct RecordPicture {
    files: Vec<PathBuf>,
    index: usize,
    image: Option<Arc<RenderImage>>,
    error: Option<String>,
    /// `None` fits the image to the frame.
    scale: Option<f32>,
    pan: Point<Pixels>,
    /// Where the drag started, and the pan then.
    drag: Option<(Point<Pixels>, Point<Pixels>)>,
    /// Whether the images fill the height they are given, on a dark ground.
    wide: bool,
    /// Whether they cover the editor.
    pub expanded: bool,
    pub black_and_white: bool,
    /// The parts framed, one for each image.
    areas: Vec<Option<Rect>>,
    /// The frames that have a name: the records of the images.
    marks: Vec<Mark>,
    /// Whether the next drag frames a part.
    framing: bool,
    /// The frame being drawn, from one window position to another.
    region: Option<(Point<Pixels>, Point<Pixels>)>,
    /// What is shown when there is no image.
    pub missing: String,
    /// The frame at the last draw.
    frame: Rc<Cell<Bounds<Pixels>>>,
}

/// The scale that shows the whole image in the frame, never larger than the image.
fn fit(image: (f32, f32), frame: (f32, f32)) -> f32 {
    (frame.0 / image.0.max(1.))
        .min(frame.1 / image.1.max(1.))
        .clamp(0.01, 1.)
}

/// The pan kept so that the image covers the frame, or is centred where it is smaller.
fn keep_in(pan: f32, image: f32, frame: f32) -> f32 {
    let room = ((image - frame) / 2.).max(0.);
    pan.clamp(-room, room)
}

impl EventEmitter<PictureEvent> for RecordPicture {}

impl RecordPicture {
    /// The images in `files`; none when it is empty.
    pub fn new(files: Vec<PathBuf>, cx: &mut Context<Self>) -> Self {
        cx.on_release(|this, cx| {
            // The texture of a scan is large: it goes with the editor.
            if let Some(image) = this.image.take() {
                cx.drop_image(image, None);
            }
        })
        .detach();
        let mut picture = RecordPicture {
            files,
            index: 0,
            image: None,
            error: None,
            scale: None,
            pan: Point::default(),
            drag: None,
            wide: false,
            expanded: false,
            black_and_white: false,
            areas: Vec::new(),
            marks: Vec::new(),
            framing: false,
            region: None,
            missing: String::new(),
            frame: Rc::default(),
        };
        picture.load(cx);
        picture
    }

    /// The images filling their side of an editor, on a dark ground.
    pub fn wide(files: Vec<PathBuf>, cx: &mut Context<Self>) -> Self {
        RecordPicture {
            wide: true,
            ..Self::new(files, cx)
        }
    }

    /// Other images, the one at `index` shown; the zoom stays when it is the same file.
    pub fn set_files(&mut self, files: Vec<PathBuf>, index: usize, cx: &mut Context<Self>) {
        let same = files.get(index) == self.files.get(self.index);
        self.files = files;
        self.index = index;
        self.areas.clear();
        if !same {
            self.load(cx);
        }
        cx.notify();
    }

    /// Show the image at `index`.
    pub fn show(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.files.len() && index != self.index {
            self.index = index;
            self.load(cx);
            cx.notify();
        }
    }

    /// The parts framed, one for each image.
    pub fn set_areas(&mut self, areas: Vec<Option<Rect>>, cx: &mut Context<Self>) {
        self.areas = areas;
        cx.notify();
    }

    /// The frames of the other records the first image shows, in grey, each with its name.
    pub fn set_others(&mut self, others: Vec<(Rect, String)>, cx: &mut Context<Self>) {
        let marks = others.into_iter().map(|(rect, label)| Mark {
            image: 0,
            rect,
            label,
            color: OTHER,
            current: false,
        });
        self.set_marks(marks.collect(), cx);
    }

    /// The frames that have a name, or a colour of their own.
    pub(crate) fn set_marks(&mut self, marks: Vec<Mark>, cx: &mut Context<Self>) {
        if self.marks != marks {
            self.marks = marks;
            cx.notify();
        }
    }

    /// The smallest mark of the image shown at a window position.
    fn mark_at(&self, position: Point<Pixels>) -> Option<usize> {
        let (w, h) = self.image_size();
        let at = self.to_image(position);
        let (x, y) = selection::real_to_proportional((w as u32, h as u32), at);
        let marks = self.marks.iter().enumerate();
        let here: Vec<_> = marks.filter(|(_, m)| m.image == self.index).collect();
        let rects: Vec<Rect> = here.iter().map(|(_, m)| m.rect).collect();
        selection::find_region(&rects, x, y).map(|i| here[i].0)
    }

    /// Whether the next drag frames a part.
    pub fn is_framing(&self) -> bool {
        self.framing
    }

    /// The next drag frames a part of the image at `index`.
    pub fn start_framing(&mut self, index: usize, cx: &mut Context<Self>) {
        self.show(index, cx);
        self.framing = true;
        cx.notify();
    }

    /// No part is framed after all; whether one was being framed.
    pub fn stop_framing(&mut self, cx: &mut Context<Self>) -> bool {
        self.region = None;
        cx.notify();
        std::mem::take(&mut self.framing)
    }

    /// Black and white on or off: the image is decoded again, at the same place.
    pub fn toggle_black_and_white(&mut self, cx: &mut Context<Self>) {
        self.black_and_white = !self.black_and_white;
        self.decode(cx);
        cx.notify();
    }

    /// A window position in pixels of the image.
    fn to_image(&self, position: Point<Pixels>) -> (f64, f64) {
        let drawn = self.drawn();
        let at = position - self.frame.get().center() - self.pan
            + point(drawn.width / 2., drawn.height / 2.);
        let scale = f64::from(self.current_scale());
        (
            f64::from(f32::from(at.x)) / scale,
            f64::from(f32::from(at.y)) / scale,
        )
    }

    /// The end of a drag that frames a part, between two window positions; a drag too short to be one leaves the framing on.
    fn finish_framing(&mut self, start: Point<Pixels>, end: Point<Pixels>, cx: &mut Context<Self>) {
        let screen = |p: Point<Pixels>| (f64::from(f32::from(p.x)), f64::from(f32::from(p.y)));
        let (w, h) = self.image_size();
        if let Some(rect) = selection::drag_region(
            (w as u32, h as u32),
            self.to_image(start),
            self.to_image(end),
            screen(start),
            screen(end),
        ) {
            self.framing = false;
            cx.emit(PictureEvent::Framed(self.index, rect));
        }
        cx.notify();
    }

    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }

    pub fn index(&self) -> usize {
        self.index
    }

    /// Whether the image is decoded and shown.
    pub fn is_shown(&self) -> bool {
        self.image.is_some()
    }

    /// Show the image of `index`, whole.
    fn load(&mut self, cx: &mut Context<Self>) {
        if let Some(image) = self.image.take() {
            cx.drop_image(image, None);
        }
        self.scale = None;
        self.pan = Point::default();
        self.drag = None;
        self.region = None;
        self.decode(cx);
    }

    /// Decode the image on a background thread.
    fn decode(&mut self, cx: &mut Context<Self>) {
        self.error = None;
        let gray = self.black_and_white;
        let Some(file) = self.files.get(self.index).cloned() else {
            return;
        };
        let path = saga_model::path::text(&file);
        let task = cx
            .background_executor()
            .spawn(async move { render_image(&path, gray) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                if this.files.get(this.index) != Some(&file) || this.black_and_white != gray {
                    return;
                }
                match result {
                    Ok(image) => {
                        if let Some(before) = this.image.replace(image) {
                            cx.drop_image(before, None);
                        }
                    }
                    Err(crate::failure::Failure(error)) => this.error = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The next image, or the previous one, in a circle.
    pub fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let len = self.files.len();
        if len > 1 {
            self.index = (self.index + if forward { 1 } else { len - 1 }) % len;
            self.load(cx);
            cx.notify();
        }
    }

    /// The size of the image, in its own pixels.
    fn image_size(&self) -> (f32, f32) {
        self.image.as_ref().map_or((1., 1.), |image| {
            let size = image.size(0);
            (i32::from(size.width) as f32, i32::from(size.height) as f32)
        })
    }

    fn fit_scale(&self) -> f32 {
        let frame = self.frame.get().size;
        fit(
            self.image_size(),
            (f32::from(frame.width), f32::from(frame.height)),
        )
    }

    /// The scale in use.
    pub fn current_scale(&self) -> f32 {
        self.scale.unwrap_or_else(|| self.fit_scale())
    }

    /// One zoom step, about the centre of the frame.
    pub fn zoom(&mut self, closer: bool, cx: &mut Context<Self>) {
        let ratio = if closer { STEP } else { 1. / STEP };
        self.zoom_about(ratio, self.frame.get().center(), cx);
    }

    /// Multiply the scale by `ratio`, the point of the image at `anchor` (a window position) staying in its place.
    pub fn zoom_about(&mut self, ratio: f64, anchor: Point<Pixels>, cx: &mut Context<Self>) {
        let (now, fit) = (self.current_scale(), self.fit_scale());
        let scale = (now * ratio as f32).min(MAX_SCALE);
        if scale <= fit {
            self.scale = None;
            self.pan = Point::default();
        } else {
            self.scale = Some(scale);
            let anchor = anchor - self.frame.get().center();
            let pan = |pan: Pixels, anchor: Pixels| {
                px(selection::pan_about(
                    pan.into(),
                    anchor.into(),
                    f64::from(scale / now),
                ))
            };
            self.pan = point(pan(self.pan.x, anchor.x), pan(self.pan.y, anchor.y));
            self.keep_pan();
        }
        cx.notify();
    }

    /// The whole image again.
    pub fn fit(&mut self, cx: &mut Context<Self>) {
        self.scale = None;
        self.pan = Point::default();
        cx.notify();
    }

    fn drawn(&self) -> Size<Pixels> {
        let (w, h) = self.image_size();
        let scale = self.current_scale();
        size(px(w * scale), px(h * scale))
    }

    fn keep_pan(&mut self) {
        let (drawn, frame) = (self.drawn(), self.frame.get().size);
        self.pan = point(
            px(keep_in(
                self.pan.x.into(),
                drawn.width.into(),
                frame.width.into(),
            )),
            px(keep_in(
                self.pan.y.into(),
                drawn.height.into(),
                frame.height.into(),
            )),
        );
    }

    fn render_stage(&self, cx: &mut Context<Self>) -> AnyElement {
        let frame = self.frame.clone();
        let entity = cx.entity().downgrade();
        let mut stage = div()
            .id("record-picture")
            .debug_selector(|| "record-picture".to_owned())
            .role(Role::Image)
            .aria_label(tr("Image of the record"))
            .relative()
            .w_full()
            .overflow_hidden()
            .map(|d| {
                if self.wide {
                    d.flex_1().min_h_0().bg(rgb(GROUND))
                } else {
                    d.h(px(HEIGHT)).rounded(px(10.)).bg(rgb(theme::BG))
                }
            })
            .child(
                canvas(
                    move |bounds, _, cx| {
                        // The size is known once drawn: the image is fitted to it then.
                        if frame.get() != bounds {
                            frame.set(bounds);
                            cx.defer(move |cx| {
                                let _ = entity.update(cx, |_, cx| cx.notify());
                            });
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            );
        if let Some(image) = &self.image {
            let (drawn, frame) = (self.drawn(), self.frame.get().size);
            let area = self.areas.get(self.index).copied().flatten().map(|r| {
                let part = |percent: i32, of: Pixels| of * (percent as f32 / 100.);
                div()
                    .id("record-picture-area")
                    .absolute()
                    .left(part(r[0], drawn.width))
                    .top(part(r[1], drawn.height))
                    .w(part(r[2] - r[0], drawn.width))
                    .h(part(r[3] - r[1], drawn.height))
                    .border_2()
                    .border_color(rgb(theme::ACCENT))
            });
            let marks = self.marks.iter().filter(|mark| mark.image == self.index);
            let marks = marks.map(|mark| {
                let r = mark.rect;
                let part = |percent: i32, of: Pixels| of * (percent as f32 / 100.);
                div()
                    .absolute()
                    .left(part(r[0], drawn.width))
                    .top(part(r[1], drawn.height))
                    .w(part(r[2] - r[0], drawn.width))
                    .h(part(r[3] - r[1], drawn.height))
                    .border(px(3.))
                    .rounded(px(4.))
                    .border_color(rgb(mark.color))
                    .when(mark.current, |d| d.bg(rgba((mark.color << 8) | 0x1c)))
                    .children((!mark.label.is_empty()).then(|| {
                        div()
                            .absolute()
                            .left_0()
                            .top(px(-20.))
                            .px_2()
                            .rounded(px(5.))
                            .text_size(px(11.))
                            .whitespace_nowrap()
                            .bg(rgb(mark.color))
                            .text_color(rgb(0xffffff))
                            .child(mark.label.clone())
                    }))
            });
            let region = self.region.map(|(start, end)| {
                let origin = self.frame.get().origin;
                let r = selection::order_coordinates(
                    (start.x - origin.x, start.y - origin.y),
                    (end.x - origin.x, end.y - origin.y),
                );
                div()
                    .absolute()
                    .left(r[0])
                    .top(r[1])
                    .w(r[2] - r[0])
                    .h(r[3] - r[1])
                    .border_2()
                    .border_color(rgb(theme::ACCENT))
                    .bg(rgba(0x0f6a6224))
            });
            let hint = self.framing.then(|| {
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
                            .child(tr(
                                "Drag over the picture to frame the record · Esc cancels",
                            )),
                    )
            });
            stage = stage
                .map(|d| {
                    if self.framing {
                        d.cursor_crosshair()
                    } else {
                        d.cursor_grab()
                    }
                })
                .child(
                    div()
                        .absolute()
                        .left((frame.width - drawn.width) / 2. + self.pan.x)
                        .top((frame.height - drawn.height) / 2. + self.pan.y)
                        .w(drawn.width)
                        .h(drawn.height)
                        .child(
                            img(ImageSource::Render(image.clone()))
                                .size_full()
                                .object_fit(ObjectFit::Fill),
                        )
                        .children(marks)
                        .children(area),
                )
                .children(region)
                .children(hint)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, event: &MouseDownEvent, _, cx| {
                        if this.framing {
                            this.region = Some((event.position, event.position));
                        } else if event.click_count == 2 {
                            this.zoom_about(STEP, event.position, cx);
                        } else {
                            this.drag = Some((event.position, this.pan));
                        }
                    }),
                )
                .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                    if let Some((_, end)) = &mut this.region {
                        if event.pressed_button == Some(MouseButton::Left) {
                            *end = event.position;
                        } else {
                            this.region = None;
                        }
                        cx.notify();
                    } else if let Some((start, pan)) = this.drag {
                        if event.pressed_button == Some(MouseButton::Left) {
                            this.pan = pan + (event.position - start);
                            this.keep_pan();
                            cx.notify();
                        } else {
                            this.drag = None;
                        }
                    }
                }))
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|this, event: &MouseUpEvent, _, cx| {
                        let drag = this.drag.take();
                        if let Some((start, _)) = this.region.take() {
                            this.finish_framing(start, event.position, cx);
                        } else if drag.is_some_and(|(start, _)| start == event.position)
                            && let Some(mark) = this.mark_at(event.position)
                        {
                            cx.emit(PictureEvent::Picked(mark));
                        }
                    }),
                )
                .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| {
                    let delta = event.delta.pixel_delta(px(20.));
                    if event.modifiers.platform || event.modifiers.control {
                        if delta.y != px(0.) {
                            let ratio = selection::wheel_ratio(delta.y.into());
                            this.zoom_about(ratio, event.position, cx);
                        }
                    } else if this.scale.is_some() {
                        this.pan += delta;
                        this.keep_pan();
                        cx.notify();
                    } else {
                        // Nothing to move: the editor scrolls.
                        return;
                    }
                    cx.stop_propagation();
                }))
                .on_pinch(cx.listener(|this, event: &PinchEvent, _, cx| {
                    if event.delta != 0. {
                        let ratio = selection::pinch_ratio(event.delta);
                        this.zoom_about(ratio, event.position, cx);
                    }
                    cx.stop_propagation();
                }));
        } else {
            stage = stage.child(
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .p_6()
                    .text_size(px(13.))
                    .text_color(rgb(if self.wide {
                        GROUND_MUTED
                    } else {
                        theme::MUTED
                    }))
                    .child(match &self.error {
                        Some(error) => error.clone(),
                        None if self.files.is_empty() => self.missing.clone(),
                        None => tr("Loading…"),
                    }),
            );
        }
        stage.into_any_element()
    }

    /// The tools over the images that fill their side.
    fn render_tools(&self, cx: &mut Context<Self>) -> AnyElement {
        let tool = |id: &'static str, text: String, name: String, on: bool| {
            div()
                .id(id)
                .debug_selector(move || id.to_owned())
                .role(Role::Button)
                .aria_label(name)
                .h(px(32.))
                .min_w(px(32.))
                .px_2()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(8.))
                .text_size(px(13.))
                .text_color(rgb(GROUND_TEXT))
                .cursor_pointer()
                .when(on, |d| d.bg(rgb(0x33403d)))
                .hover(|d| d.bg(rgb(0x33403d)))
                .child(text)
        };
        let shown = !self.files.is_empty();
        div()
            .id("record-picture-tools")
            .role(Role::Toolbar)
            .aria_label(tr("Image tools"))
            .flex_none()
            .h(px(48.))
            .px_3()
            .flex()
            .items_center()
            .gap_1()
            .bg(rgb(GROUND))
            .border_b_1()
            .border_color(rgb(GROUND_LINE))
            .when(shown, |d| {
                d.child(
                    tool("record-picture-out", "−".into(), tr("Zoom out"), false)
                        .on_click(cx.listener(|this, _, _, cx| this.zoom(false, cx))),
                )
                .child(
                    div()
                        .w(px(56.))
                        .text_center()
                        .text_size(px(13.))
                        .text_color(rgb(GROUND_TEXT))
                        .child(format!("{:.0} %", self.current_scale() * 100.)),
                )
                .child(
                    tool("record-picture-in", "+".into(), tr("Zoom in"), false)
                        .on_click(cx.listener(|this, _, _, cx| this.zoom(true, cx))),
                )
                .child(
                    tool(
                        "record-picture-fit",
                        tr("Whole image"),
                        tr("Whole image"),
                        self.scale.is_none(),
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.fit(cx))),
                )
                .child(
                    tool("record-picture-real", "100 %".into(), "100 %".into(), false).on_click(
                        cx.listener(|this, _, _, cx| {
                            let ratio = 1. / f64::from(this.current_scale());
                            this.zoom_about(ratio, this.frame.get().center(), cx);
                        }),
                    ),
                )
                .child(div().flex_1())
                .child(
                    tool(
                        "record-picture-bw",
                        tr("B/W"),
                        tr("Black and white"),
                        self.black_and_white,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_black_and_white(cx))),
                )
                .child({
                    let text = if self.expanded {
                        tr("Show the fields")
                    } else {
                        tr("Enlarge")
                    };
                    tool("record-picture-expand", text.clone(), text, self.expanded)
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(PictureEvent::Expand)))
                })
            })
            .into_any_element()
    }
}

impl Render for RecordPicture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.wide {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .child(self.render_tools(cx))
                .child(self.render_stage(cx));
        }
        let several = self.files.len() > 1;
        let named = |id: &'static str, glyph: &str, name: String| {
            button(id, glyph.to_owned(), false).aria_label(name)
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(self.render_stage(cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        named("record-picture-out", "−", tr("Zoom out"))
                            .on_click(cx.listener(|this, _, _, cx| this.zoom(false, cx))),
                    )
                    .child(
                        named("record-picture-in", "+", tr("Zoom in"))
                            .on_click(cx.listener(|this, _, _, cx| this.zoom(true, cx))),
                    )
                    .child(
                        button("record-picture-fit", tr("Whole image"), false)
                            .on_click(cx.listener(|this, _, _, cx| this.fit(cx))),
                    )
                    .child(div().flex_1())
                    .when(several, |d| {
                        d.child(
                            named("record-picture-previous", "‹", tr("Previous image"))
                                .on_click(cx.listener(|this, _, _, cx| this.step(false, cx))),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgb(theme::MUTED))
                                .child(format!("{} / {}", self.index + 1, self.files.len())),
                        )
                        .child(
                            named("record-picture-next", "›", tr("Next image"))
                                .on_click(cx.listener(|this, _, _, cx| this.step(true, cx))),
                        )
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_image_is_fitted_and_stays_in_its_frame() {
        assert_eq!(fit((2000., 1000.), (500., 500.)), 0.25);
        // A small image is not enlarged.
        assert_eq!(fit((100., 100.), (500., 500.)), 1.);
        assert_eq!(keep_in(900., 1000., 500.), 250.);
        assert_eq!(keep_in(-900., 1000., 500.), -250.);
        assert_eq!(keep_in(40., 300., 500.), 0.);
    }
}
