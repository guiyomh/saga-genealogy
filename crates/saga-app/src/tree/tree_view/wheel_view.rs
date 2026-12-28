//! The wheel on the tree's surface: its picture, made away from the window at each zoom, the wedges marked over it, and the clicks on them.

use std::sync::Arc;

use gpui::{
    AnyElement, Bounds, Context, PathBuilder, Pixels, Point, RenderImage, Role, SharedString,
    Window, canvas, div, point, prelude::*, px, rgb, rgba,
};

use super::layout::{Slot, children_rows};
use super::wheel::Wheel;
use super::{CHEVRON, TreeEdit, TreeEvent, TreeView, chevron};
use crate::i18n::{gramps, tr};
use crate::tree::pedigree::Pedigree;
use crate::ui::theme;

/// The largest side of the picture, in pixels.
const MAX_PICTURE: f32 = 6000.;

/// The wheel and its picture.
pub(super) struct WheelState {
    pub(super) wheel: Wheel,
    svg: Arc<str>,
    /// The picture, with the device pixels it has for a pixel at zoom 1.
    picture: Option<(f32, Arc<RenderImage>)>,
    drawing: bool,
    /// The wedge under the pointer.
    pub(super) hover: Option<usize>,
}

impl TreeView {
    /// Make the wheel again, after a change of the pedigree or of the settings.
    pub(super) fn make_wheel(&mut self, cx: &mut Context<Self>) {
        let wheel = self
            .pedigree
            .as_ref()
            .filter(|_| self.settings.wheel)
            .map(|p| Wheel::build(p, &self.settings, |i| self.is_unknown(i)));
        if let (Some(state), Some(wheel)) = (&self.wheel, &wheel)
            && state.wheel == *wheel
        {
            return;
        }
        if let Some((_, picture)) = self.wheel.take().and_then(|w| w.picture) {
            cx.drop_image(picture, None);
        }
        self.wheel = wheel.map(|wheel| WheelState {
            svg: wheel.svg().into(),
            wheel,
            picture: None,
            drawing: false,
            hover: None,
        });
    }

    /// The wheel on show.
    pub fn wheel(&self) -> Option<&Wheel> {
        self.wheel.as_ref().map(|w| &w.wheel)
    }

    /// Whether the picture of the wheel is made.
    pub fn has_wheel_picture(&self) -> bool {
        self.wheel.as_ref().is_some_and(|w| w.picture.is_some())
    }

    /// Ask for the picture of the wheel when there is none at this zoom. One is made at a time: while the zoom changes, the last one is stretched.
    fn draw_wheel(&mut self, window: &Window, cx: &mut Context<Self>) {
        let zoom = self.zoom;
        let Some(state) = self.wheel.as_mut().filter(|w| !w.drawing) else {
            return;
        };
        let place = state.wheel.picture_bounds();
        let scale = (zoom * window.scale_factor()).min(MAX_PICTURE / place.w.max(place.h).max(1.));
        if state
            .picture
            .as_ref()
            .is_some_and(|(at, _)| (at / scale - 1.).abs() < 0.01)
        {
            return;
        }
        state.drawing = true;
        let svg = state.svg.clone();
        let renderer = cx.svg_renderer();
        let task = cx.background_executor().spawn({
            let svg = svg.clone();
            // GPUI draws an SVG picture at twice the size asked for.
            async move {
                renderer.render_single_frame(svg.as_bytes(), scale / gpui::SMOOTH_SVG_SCALE_FACTOR)
            }
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                // Another wheel took its place meanwhile.
                let Some(state) = this.wheel.as_mut().filter(|w| Arc::ptr_eq(&w.svg, &svg)) else {
                    return;
                };
                match result {
                    Ok(picture) => {
                        state.drawing = false;
                        if let Some((_, before)) = state.picture.replace((scale, picture)) {
                            cx.drop_image(before, None);
                        }
                        cx.notify();
                    }
                    // Left as being drawn: the same picture would fail again.
                    Err(error) => log::error!("the wheel is not drawn: {error}"),
                }
            });
        })
        .detach();
    }

    /// The slot of the wheel under a point of the window.
    pub(super) fn wedge_at(&self, at: Point<Pixels>) -> Option<usize> {
        let state = self.wheel.as_ref()?;
        let from = at - self.surface.get().origin - self.pan;
        state
            .wheel
            .slot_at(from.x.as_f32() / self.zoom, from.y.as_f32() / self.zoom)
    }

    /// Note the wedge under the pointer.
    pub(super) fn hover_wedge(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let hover = self.wedge_at(at);
        if let Some(state) = self.wheel.as_mut()
            && state.hover != hover
        {
            state.hover = hover;
            cx.notify();
        }
    }

    /// A click on a wedge: as on a box of the tree, or on the place of an unknown parent.
    pub(super) fn click_wedge(&mut self, at: Point<Pixels>, clicks: usize, cx: &mut Context<Self>) {
        let Some(index) = self.wedge_at(at) else {
            return;
        };
        let handle_at = |i: usize| {
            self.pedigree
                .as_ref()
                .and_then(|p| p.boxes.get(i)?.as_ref())
                .map(|b| b.card.handle.clone())
        };
        if let Some(handle) = handle_at(index) {
            self.click_box(&handle, clicks, cx);
        } else if self.writable
            && index > 0
            && let Some(child) = handle_at((index - 1) / 2)
        {
            cx.emit(TreeEvent::Edit(child, TreeEdit::parent_at(index)));
        }
    }

    /// Where the wheel's children are listed: under it.
    pub(super) fn wheel_children(&self, wheel: &Wheel, count: usize) -> Slot {
        children_rows(0., wheel.bounds().bottom() + 20., count)
    }

    /// The wheel, its marks, and the places that name each wedge to a screen reader.
    pub(super) fn render_wheel(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        self.draw_wheel(window, cx);
        let (Some(state), Some(pedigree)) = (&self.wheel, &self.pedigree) else {
            return Vec::new();
        };
        let z = self.zoom;
        let place = state.wheel.picture_bounds();
        let mut out = Vec::new();
        if let Some((_, picture)) = &state.picture {
            out.push(
                gpui::img(picture.clone())
                    .absolute()
                    .left(px(place.x * z))
                    .top(px(place.y * z))
                    .w(px(place.w * z))
                    .h(px(place.h * z))
                    .object_fit(gpui::ObjectFit::Fill)
                    .into_any_element(),
            );
        }

        // The marks: the line of the person searched for, the person of the preview, the wedge under the pointer.
        let marked = self.marked_line();
        let selected = self
            .preview
            .as_ref()
            .and_then(|p| self.slot_of(&p.card.handle));
        let line: Vec<_> = marked.iter().map(|&i| state.wheel.outline_of(i)).collect();
        let chosen: Vec<_> = selected
            .into_iter()
            .chain(marked.first().copied())
            .map(|i| state.wheel.outline_of(i))
            .collect();
        let hover = state.hover.map(|i| state.wheel.outline_of(i));
        out.push(
            canvas(
                |_, _, _| {},
                move |bounds: Bounds<Pixels>, _, window, _| {
                    let draw = |points: &[(f32, f32)], mut path: PathBuilder| {
                        for (i, (x, y)) in points.iter().enumerate() {
                            let at = bounds.origin + point(px(x * z), px(y * z));
                            if i == 0 {
                                path.move_to(at);
                            } else {
                                path.line_to(at);
                            }
                        }
                        path.close();
                        path.build().ok()
                    };
                    if let Some(path) = hover
                        .as_ref()
                        .and_then(|points| draw(points, PathBuilder::fill()))
                    {
                        window.paint_path(path, rgba(0xffffff38));
                    }
                    for (outlines, width) in [(&line, 2.), (&chosen, 3.5)] {
                        for points in outlines {
                            if let Some(path) = draw(points, PathBuilder::stroke(px(width))) {
                                window.paint_path(path, rgb(theme::INK));
                            }
                        }
                    }
                },
            )
            .absolute()
            .left_0()
            .top_0()
            .size(px(1.))
            .into_any_element(),
        );

        for &index in state.wheel.slots() {
            let Some((x, y)) = state.wheel.middle_of(index) else {
                continue;
            };
            let label = match pedigree.boxes[index].as_ref() {
                Some(item) => format!("{} {}", item.card.name, item.card.years),
                None => gramps("Unknown"),
            };
            out.push(
                div()
                    .id(SharedString::from(format!("wedge-{index}")))
                    .debug_selector(move || format!("wedge-{index}"))
                    .role(Role::Button)
                    .aria_label(label)
                    .absolute()
                    .left(px((x - 8.) * z))
                    .top(px((y - 8.) * z))
                    .size(px(16. * z))
                    .into_any_element(),
            );
        }

        let last = pedigree.generations - 1;
        for &index in state.wheel.slots() {
            let Some(item) = pedigree.boxes[index]
                .as_ref()
                .filter(|b| b.has_parents && Pedigree::generation_of(index) == last)
            else {
                continue;
            };
            let Some((x, y, angle)) = state.wheel.outside_of(index, 13.) else {
                continue;
            };
            let glyph = match angle {
                a if !(45. ..315.).contains(&a) => "▸",
                a if a < 135. => "▾",
                a if a < 225. => "◂",
                _ => "▴",
            };
            let handle = item.card.handle.clone();
            out.push(
                chevron(
                    SharedString::from(format!("more-ancestors-{index}")),
                    tr("Show the ancestors of %s").replace("%s", &item.card.name),
                    glyph,
                    z,
                )
                .left(px((x - CHEVRON / 2.) * z))
                .top(px((y - CHEVRON / 2.) * z))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.click_box(&handle, 2, cx);
                }))
                .into_any_element(),
            );
        }
        out
    }
}
