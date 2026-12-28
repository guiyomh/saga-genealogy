//! The pictures and icons of the pages.

use std::path::PathBuf;

use gpui::{AnimationExt, AnyElement, ObjectFit, div, img, prelude::*, px, rgb, svg};

/// A media thumbnail: the cached picture, cropped to the reference's region and shown whole in the frame, or a blank card while it is being made or when there is none.
pub(crate) fn thumbnail(path: Option<PathBuf>, width: f32, height: f32) -> AnyElement {
    let frame = div()
        .w(px(width))
        .h(px(height))
        .flex_none()
        .rounded(px(10.))
        .overflow_hidden()
        .bg(rgb(0xefe8da));
    match path {
        Some(path) => frame
            .child(img(path).size_full().object_fit(ObjectFit::Contain))
            .into_any_element(),
        None => frame.into_any_element(),
    }
}

pub(crate) fn icon(name: &str, size: f32, color: u32) -> impl IntoElement {
    svg()
        .path(crate::ui::assets::icon(name))
        .size(px(size))
        .flex_none()
        .text_color(rgb(color))
}

/// A ring that turns while something is being made.
pub(crate) fn spinner(id: &'static str, size: f32) -> impl IntoElement {
    svg()
        .path(crate::ui::assets::icon("spinner"))
        .size(px(size))
        .flex_none()
        .text_color(rgb(crate::ui::theme::ACCENT))
        .with_animation(
            id,
            gpui::Animation::new(std::time::Duration::from_millis(900)).repeat(),
            |svg, delta| {
                svg.with_transformation(gpui::Transformation::rotate(gpui::percentage(delta)))
            },
        )
}
