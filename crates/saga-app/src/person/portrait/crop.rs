//! Framing the portrait on the face: the whole photo over the page, with a square frame to drag and a slider for its size.

use std::sync::Arc;

use gpui::{
    Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ObjectFit, Pixels, Point, Render, RenderImage,
    Role, Subscription, Window, div, img, prelude::*, px, rgb, rgba,
};
use gpui_component::slider::{Slider, SliderEvent, SliderState};
use saga_model::mediaref::Rect;

use crate::i18n::tr;
use crate::person::portrait::model::{Frame, SMALLEST};
use crate::ui::form::{button, link};
use crate::ui::text::muted;
use crate::ui::{fonts, theme};

/// The most room the photo takes.
const STAGE: (f32, f32) = (560., 380.);

/// What the user decided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CropEvent {
    /// This region, or the whole photo.
    Keep(Option<Rect>),
    Close,
}

pub struct PortraitCrop {
    picture: Arc<RenderImage>,
    /// Pixels of the screen for one of the picture.
    scale: f32,
    drawn: (f32, f32),
    pub frame: Frame,
    /// Where the drag started, and the frame then.
    drag: Option<(Point<Pixels>, Frame)>,
    slider: Entity<SliderState>,
    _slider: Subscription,
    focus: FocusHandle,
}

impl EventEmitter<CropEvent> for PortraitCrop {}

impl Focusable for PortraitCrop {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl PortraitCrop {
    pub fn new(picture: Arc<RenderImage>, rect: Option<Rect>, cx: &mut Context<Self>) -> Self {
        let size = picture.size(0);
        let size = (
            i32::from(size.width).max(1) as f32,
            i32::from(size.height).max(1) as f32,
        );
        let scale = (STAGE.0 / size.0).min(STAGE.1 / size.1);
        let frame = Frame::new(size, rect);
        let slider = cx.new(|_| {
            SliderState::new()
                .min(SMALLEST)
                .max(100.)
                .step(1.)
                .default_value(frame.percent())
        });
        let _slider = cx.subscribe(&slider, |this: &mut Self, _, event: &SliderEvent, cx| {
            if let SliderEvent::Change(value) = event {
                this.frame = this.frame.resized(value.end());
                cx.notify();
            }
        });
        cx.on_release(|this, cx| cx.drop_image(this.picture.clone(), None))
            .detach();
        PortraitCrop {
            picture,
            scale,
            drawn: (size.0 * scale, size.1 * scale),
            frame,
            drag: None,
            slider,
            _slider,
            focus: cx.focus_handle(),
        }
    }

    fn drag_to(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        if let Some((start, frame)) = self.drag {
            let by = position - start;
            self.frame = frame.moved(f32::from(by.x) / self.scale, f32::from(by.y) / self.scale);
            cx.notify();
        }
    }

    fn render_stage(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let at = |v: f32| px(v * self.scale);
        let Frame { x, y, side, .. } = self.frame;
        // The photo is dark around the frame: four veils.
        let veil = || div().absolute().bg(rgba(0x1d252180));
        let (width, height) = (px(self.drawn.0), px(self.drawn.1));
        div()
            .flex()
            .justify_center()
            .rounded(px(10.))
            .overflow_hidden()
            .bg(rgb(theme::BG))
            .child(
                div()
                    .id("portrait-crop-stage")
                    .relative()
                    .flex_none()
                    .w(width)
                    .h(height)
                    .overflow_hidden()
                    .child(
                        img(self.picture.clone())
                            .w(width)
                            .h(height)
                            .object_fit(ObjectFit::Fill),
                    )
                    .child(veil().top_0().left_0().w(width).h(at(y)))
                    .child(veil().top(at(y + side)).left_0().w(width).bottom_0())
                    .child(veil().top(at(y)).left_0().w(at(x)).h(at(side)))
                    .child(veil().top(at(y)).left(at(x + side)).right_0().h(at(side)))
                    .child(
                        div()
                            .id("portrait-crop-frame")
                            .debug_selector(|| "portrait-crop-frame".to_owned())
                            .absolute()
                            .left(at(x))
                            .top(at(y))
                            .size(at(side))
                            .border_2()
                            .border_color(rgb(theme::PANEL))
                            .rounded(px(4.))
                            .cursor_move()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                                    this.drag = Some((event.position, this.frame));
                                    cx.stop_propagation();
                                }),
                            ),
                    ),
            )
    }
}

impl Render for PortraitCrop {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("portrait-crop")
            .debug_selector(|| "portrait-crop".to_owned())
            .role(Role::Dialog)
            .aria_label(tr("Frame the portrait"))
            .track_focus(&self.focus)
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x16201f73))
            .text_color(rgb(theme::INK))
            // The keys of the page under it are not for it.
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                match event.keystroke.key.as_str() {
                    "escape" => cx.emit(CropEvent::Close),
                    "enter" => cx.emit(CropEvent::Keep(Some(this.frame.rect()))),
                    _ => {}
                }
                cx.stop_propagation();
            }))
            // The drag goes on outside the frame.
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                if event.dragging() {
                    this.drag_to(event.position, cx);
                } else {
                    this.drag = None;
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, _| this.drag = None),
            )
            .child(
                div()
                    .w(px(640.))
                    .max_w(gpui::relative(0.96))
                    .flex()
                    .flex_col()
                    .gap_4()
                    .p_6()
                    .rounded(px(14.))
                    .bg(rgb(theme::PANEL))
                    .shadow_lg()
                    .child(
                        div()
                            .font_family(fonts::TITLE)
                            .text_size(px(19.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr("Frame the portrait")),
                    )
                    .child(muted(tr(
                        "Drag the frame onto the face. The original photo is not changed.",
                    )))
                    .child(self.render_stage(cx))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(muted(tr("Size of the frame")))
                            .child(
                                div().flex_1().child(
                                    Slider::new(&self.slider)
                                        .accessibility_label(tr("Size of the frame"))
                                        .bg(rgb(theme::ACCENT))
                                        .text_color(rgb(theme::PANEL)),
                                ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                link("portrait-crop-whole", tr("Show the whole photo")).on_click(
                                    cx.listener(|_, _, _, cx| cx.emit(CropEvent::Keep(None))),
                                ),
                            )
                            .child(div().flex_1())
                            .child(
                                button("portrait-crop-cancel", tr("Cancel"), false)
                                    .on_click(cx.listener(|_, _, _, cx| cx.emit(CropEvent::Close))),
                            )
                            .child(
                                button("portrait-crop-keep", tr("Keep this frame"), true).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        cx.emit(CropEvent::Keep(Some(this.frame.rect())))
                                    }),
                                ),
                            ),
                    ),
            )
    }
}
