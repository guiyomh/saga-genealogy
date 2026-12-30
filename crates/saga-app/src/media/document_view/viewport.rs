//! The document view: how large the image is drawn, and where.

use gpui::{Bounds, Context, Pixels, Point, point, px, size};

use crate::media::document_view::{DocumentView, HEADER, MARGIN};
use crate::media::selection;
use crate::media::selection::RESIZE_RATIO;

impl DocumentView {
    /// The area of the picture: the window under the header, left of the panel.
    pub(super) fn area(&self) -> Bounds<Pixels> {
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
        self.on_frame = None;
        cx.notify();
    }

    /// Fit the picture to the window again.
    pub fn fit(&mut self, cx: &mut Context<Self>) {
        self.scale = None;
        self.pan = Point::default();
        self.on_frame = None;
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
    pub(super) fn to_image(&self, position: Point<Pixels>) -> (f64, f64) {
        let frame = self.image_frame();
        let scale = self.current_scale();
        (
            f64::from(f32::from(position.x - frame.origin.x)) / scale,
            f64::from(f32::from(position.y - frame.origin.y)) / scale,
        )
    }

    /// A position in percent of the picture as a window position.
    pub(super) fn percent_to_window(&self, x: i32, y: i32) -> Point<Pixels> {
        let frame = self.image_frame();
        point(
            frame.origin.x + frame.size.width * (x as f32 / 100.),
            frame.origin.y + frame.size.height * (y as f32 / 100.),
        )
    }
}
