//! Where the surface of the tree is looked at from: the zoom, the slide to a person, what fits the window.

use std::time::{Duration, Instant};

use gpui::{Context, PinchEvent, Pixels, Point, ScrollEvent, Window, point, px};

use crate::media::selection;
use crate::tree::tree_view::{HINT_H, MAX_ZOOM, MIN_ZOOM, Pending, TreeView};

/// The largest zoom that shows the whole tree by itself: the text keeps its size, the wheel's grows a little.
const FIT_ZOOM: f32 = 1.;

const FIT_ZOOM_WHEEL: f32 = 1.4;

/// The zoom at which a person searched for can be read.
const READING_ZOOM: f32 = 0.8;

/// How long the view takes to slide to a person.
const SLIDE: Duration = Duration::from_millis(350);

/// A slide of the view from one place to another.
#[derive(Debug, Clone, Copy)]
pub(super) struct Slide {
    from: Point<Pixels>,
    to: Point<Pixels>,
    since: Instant,
}

impl TreeView {
    /// Show the whole tree in the surface; when it is too large to be read, as much of it as the smallest zoom shows, with the person at the centre in sight.
    pub(super) fn fit(&mut self) {
        let size = self.surface.get().size;
        let (width, height) = (size.width.as_f32(), size.height.as_f32() - HINT_H);
        let Some((all, root)) = self.content() else {
            return;
        };
        if width <= 0. || height <= 0. {
            return;
        }
        let most = if self.wheel.is_some() {
            FIT_ZOOM_WHEEL
        } else {
            FIT_ZOOM
        };
        let z = (width / all.w).min(height / all.h).clamp(MIN_ZOOM, most);
        // Along each side: the middle when all fits, else the person's box as near the middle as leaves no empty room.
        let place = |start: f32, length: f32, person: f32, room: f32| {
            if length * z <= room {
                (room - length * z) / 2. - start * z
            } else {
                (room / 2. - person * z).clamp(room - (start + length) * z, -start * z)
            }
        };
        self.zoom = z;
        self.slide = None;
        self.pan = point(
            px(place(all.x, all.w, root.mid_x(), width)),
            px(place(all.y, all.h, root.mid_y(), height)),
        );
    }

    /// Do what waited for the size of the surface.
    pub(super) fn do_pending(&mut self, cx: &mut Context<Self>) {
        match self.pending.take() {
            Some(Pending::Fit) => self.fit(),
            Some(Pending::Show(index)) => self.show_slot(index),
            None => return,
        }
        cx.notify();
    }

    /// Slide to the person of a slot, at a zoom where they can be read.
    fn show_slot(&mut self, index: usize) {
        let middle = if let Some(state) = &self.wheel {
            state.wheel.middle_of(index)
        } else {
            self.slots().get(index).map(|s| (s.mid_x(), s.mid_y()))
        };
        let Some((x, y)) = middle else {
            return;
        };
        let size = self.surface.get().size;
        let centre = point(size.width / 2., size.height / 2.);
        let before = self.zoom;
        self.zoom = before.max(READING_ZOOM);
        // The zoom keeps the middle of the surface where it is.
        let from = centre - (centre - self.pan) * (self.zoom / before);
        let to = centre - point(px(x * self.zoom), px(y * self.zoom));
        self.pan = from;
        self.slide = Some(Slide {
            from,
            to,
            since: Instant::now(),
        });
    }

    /// Move the view along its slide, and ask for the next frame until it ends.
    pub(super) fn follow_slide(&mut self, window: &mut Window) {
        let Some(slide) = self.slide else {
            return;
        };
        let t = (slide.since.elapsed().as_secs_f32() / SLIDE.as_secs_f32()).min(1.);
        let eased = 1. - (1. - t).powi(3);
        self.pan = slide.from + (slide.to - slide.from) * eased;
        if t < 1. {
            window.request_animation_frame();
        } else {
            self.slide = None;
        }
    }

    /// Where the view is going, or is: the pan at the end of its slide.
    pub fn target(&self) -> Point<Pixels> {
        self.slide.map_or(self.pan, |s| s.to)
    }

    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    /// Zoom in (`factor` > 1) or out, about the middle of the surface.
    pub fn zoom_by(&mut self, factor: f32, cx: &mut Context<Self>) {
        self.zoom_about(factor, self.surface.get().center(), cx);
    }

    /// Zoom within [`MIN_ZOOM`] and [`MAX_ZOOM`]; what is drawn at `anchor`, a point of the window, stays there.
    fn zoom_about(&mut self, factor: f32, anchor: Point<Pixels>, cx: &mut Context<Self>) {
        let before = self.zoom;
        self.zoom = (before * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        let anchor = anchor - self.surface.get().origin;
        self.slide = None;
        // A drag under way would take the view back to where it started.
        self.drag = None;
        self.pan = anchor - (anchor - self.pan) * (self.zoom / before);
        cx.notify();
    }

    /// Two fingers sliding, or the mouse's wheel: move the view, or zoom with Ctrl or Cmd.
    pub(super) fn scroll(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let delta = event.delta.pixel_delta(px(20.));
        if event.modifiers.platform || event.modifiers.control {
            if delta.y != px(0.) {
                let ratio = selection::wheel_ratio(delta.y.into());
                self.zoom_about(ratio as f32, event.position, cx);
            }
        } else {
            self.slide = None;
            self.pan += delta;
            cx.notify();
        }
    }

    /// Two fingers spread or brought together on a trackpad.
    pub(super) fn pinch(&mut self, event: &PinchEvent, cx: &mut Context<Self>) {
        if event.delta != 0. {
            let ratio = selection::pinch_ratio(event.delta);
            self.zoom_about(ratio as f32, event.position, cx);
        }
    }

    /// Show the whole tree.
    pub fn reset_view(&mut self, cx: &mut Context<Self>) {
        self.pending = Some(Pending::Fit);
        cx.notify();
    }
}
