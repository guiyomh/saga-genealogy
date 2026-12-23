//! The images of a citation's record beside the fields of its editor, to read the number and the names while typing them: a Saga addition (`port/plans/record-image.md`, `port/notes.md`, M7).
//!
//! One image at a time, fitted to its frame, with zoom, drag and wheel; the full-screen document view (`crate::document_view`) keeps the regions, the strip and the transcription.

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, Bounds, Context, ImageSource, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ObjectFit, PinchEvent, Pixels, Point, RenderImage, Role, ScrollEvent, Size,
    Window, canvas, div, img, point, prelude::*, px, rgb, size,
};

use crate::document_view::render_image;
use crate::editor::button;
use crate::i18n::tr;
use crate::selection;
use crate::theme;

/// The height of the frame.
const HEIGHT: f32 = 520.;
/// What one zoom step multiplies the scale by.
const STEP: f64 = 1.4;
/// The largest zoom, in screen pixels for one pixel of the image.
const MAX_SCALE: f32 = selection::MAX_SCALE as f32;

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
            frame: Rc::default(),
        };
        picture.load(cx);
        picture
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

    /// Decode the image on a background thread.
    fn load(&mut self, cx: &mut Context<Self>) {
        if let Some(image) = self.image.take() {
            cx.drop_image(image, None);
        }
        self.error = None;
        self.scale = None;
        self.pan = Point::default();
        let Some(file) = self.files.get(self.index).cloned() else {
            return;
        };
        let path = file.to_string_lossy().into_owned();
        let task = cx
            .background_executor()
            .spawn(async move { render_image(&path, false) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                if this.files.get(this.index) != Some(&file) {
                    return;
                }
                match result {
                    Ok(image) => this.image = Some(image),
                    Err(error) => this.error = Some(error),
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
            .h(px(HEIGHT))
            .rounded(px(10.))
            .overflow_hidden()
            .bg(rgb(theme::BG))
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
            stage = stage
                .cursor_grab()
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
                        ),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, event: &MouseDownEvent, _, cx| {
                        if event.click_count == 2 {
                            this.zoom_about(STEP, event.position, cx);
                        } else {
                            this.drag = Some((event.position, this.pan));
                        }
                    }),
                )
                .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                    if let Some((start, pan)) = this.drag {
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
                    cx.listener(|this, _: &MouseUpEvent, _, _| this.drag = None),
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
                    .text_color(rgb(theme::MUTED))
                    .child(self.error.clone().unwrap_or_else(|| tr("Loading…"))),
            );
        }
        stage.into_any_element()
    }
}

impl Render for RecordPicture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
