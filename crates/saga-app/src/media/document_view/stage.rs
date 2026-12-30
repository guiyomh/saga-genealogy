//! The document view: the image, its frames, and drawing a frame on it.

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, FontWeight, ImageSource, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ObjectFit, PinchEvent, Pixels, Point, Role, ScrollEvent, div, img, px, rgb, rgba,
};

use crate::i18n::tr;
use crate::media::document_view::{
    DocumentEvent, DocumentView, Drag, DrawTarget, GROUND_LINE, GROUND_MUTED, GROUND_TEXT, turned,
};
use crate::media::selection;
use crate::ui::theme;

impl DocumentView {
    /// Start drawing a region.
    pub fn start_drawing(&mut self, target: DrawTarget, cx: &mut Context<Self>) {
        if !self.writable || self.document.image_path().is_none() {
            return;
        }
        match &target {
            DrawTarget::Person(i) => self.selected = Some(*i),
            DrawTarget::Frame(i) | DrawTarget::Rest(i) => {
                self.selected = self.document.frame_of(*i);
                // The card of the record is the open one, on the frame it has selected.
                if let Some(citation) = self.document.citations.get(*i)
                    && self.cards.read(cx).opened() != Some(*i)
                {
                    let handle = citation.handle.clone();
                    self.cards
                        .update(cx, |cards, cx| cards.pick(&handle, 0, cx));
                }
            }
            DrawTarget::New(_) | DrawTarget::Record => {}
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
                let part = match target {
                    DrawTarget::Frame(i) => Some((i, Some(self.cards.read(cx).part()))),
                    DrawTarget::Rest(i) => Some((i, None)),
                    _ => None,
                };
                if let Some((i, part)) = part {
                    if part.is_none() {
                        self.cards.update(cx, |cards, _| cards.expect_frame());
                    }
                    if let Some(citation) = self.document.citations.get(i) {
                        cx.emit(DocumentEvent::FrameRecord {
                            citation: citation.handle.clone(),
                            part,
                            rect: Some(rect),
                        });
                    }
                    cx.notify();
                    return;
                }
                let (person, ref_index) = match target {
                    DrawTarget::Record => {
                        if let Some(reading) = &self.reading {
                            let at = self.reading_at;
                            reading.update(cx, |reading, cx| reading.set_area(at, Some(rect), cx));
                        }
                        cx.notify();
                        return;
                    }
                    DrawTarget::Frame(_) | DrawTarget::Rest(_) => return,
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
                    self.select_at(end, cx);
                }
            }
            (Some(_), None) => {}
        }
        cx.notify();
    }

    /// Select the smallest frame under a window position: its person, and the card of its record.
    fn select_at(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let (w, h) = self.size();
        if w == 0 || h == 0 {
            return;
        }
        let (x, y) = self.to_image(position);
        let (px_, py_) = selection::real_to_proportional((w, h), (x, y));
        let frames = self.cards.read(cx).marks(&self.document.handle, None);
        let rects = frames.iter().map(|frame| self.lies(frame.rect));
        let rects: Vec<[i32; 4]> = rects.collect();
        let found = selection::find_region(&rects, px_, py_).map(|i| &frames[i]);
        self.selected = found.and_then(|frame| frame.person);
        if let Some((citation, part)) = found.and_then(|frame| frame.record.as_ref()) {
            self.cards
                .update(cx, |cards, cx| cards.pick(citation, *part, cx));
        }
    }

    /// A region as it lies on the picture shown, turned or not.
    pub(super) fn lies(&self, r: [i32; 4]) -> [i32; 4] {
        turned(
            selection::order_coordinates((r[0], r[1]), (r[2], r[3])),
            self.turns,
        )
    }

    /// Draw a region from one point of the picture to another, given in percent: what a drag with the mouse does; for the tests.
    pub fn drag_percent(&mut self, from: (i32, i32), to: (i32, i32), cx: &mut Context<Self>) {
        let start = self.percent_to_window(from.0, from.1);
        let end = self.percent_to_window(to.0, to.1);
        self.finish_drag(start, end, cx);
    }

    pub(super) fn render_stage(&self, cx: &mut Context<Self>) -> AnyElement {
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
            for mark in self
                .cards
                .read(cx)
                .marks(&self.document.handle, self.selected)
            {
                let r = self.lies(mark.rect);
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
                            .border_color(rgb(mark.color))
                            .when(mark.current, |d| d.bg(rgba((mark.color << 8) | 0x1c))),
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
                            .whitespace_nowrap()
                            .bg(rgb(mark.color))
                            .text_color(rgb(0xffffff))
                            .child(mark.label),
                    );
            }
            let areas = self.reading.as_ref().map(|r| r.read(cx).areas());
            let here = |i: &usize| {
                let media = self.reading_media.get(*i);
                media.is_none_or(|media| *media == self.document.handle)
            };
            let areas = areas.into_iter().flatten().enumerate();
            for r in areas.filter(|(i, _)| here(i)).filter_map(|(_, r)| r) {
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
                            .child(
                                if matches!(self.drawing, Some(DrawTarget::Rest(_))) {
                                    tr("Drag over the picture to frame the rest of the record · Esc cancels")
                                } else if matches!(
                                    self.drawing,
                                    Some(
                                        DrawTarget::Record
                                            | DrawTarget::Frame(_)
                                    )
                                ) {
                                    tr("Drag over the picture to frame the record · Esc cancels")
                                } else {
                                    tr("Drag over the picture to frame the person · Esc cancels")
                                },
                            ),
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
                        this.on_frame = None;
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
                            this.select_at(event.position, cx);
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
                    this.on_frame = None;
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
}
