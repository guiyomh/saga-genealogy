//! What the card of a record is drawn with: its shell, its title, the way from the person to the image, its actions and its fields. The cards beside an image (`crate::media::record_cards`) and the record being added (`crate::media::add_record`) are the same card.

use gpui::prelude::*;
use gpui::{AnyElement, App, FontWeight, Role, SharedString, Stateful, div, px, rgb};
use gpui_component::input::Input;
use saga_model::mediaref::Rect;

use crate::i18n::tr;
use crate::media::document::RecordPart;
use crate::ui::form::{label, small_button};
use crate::ui::picture::icon;
use crate::ui::theme;

/// The width of an action of a record, four on a line of the card: in the document view, and in the editors, which are wider.
pub(crate) const TILE: f32 = 68.;
pub(crate) const WIDE_TILE: f32 = 84.;
/// What is missing: amber.
pub(crate) const MISSING: u32 = 0x7a4d00;
/// The frame of a person on the picture, or of the record whose card is open: an orange that shows on white paper as on the black edge of a scan.
pub(crate) const FRAME: u32 = 0xd9480f;
/// The frames of the other records: slate.
pub(crate) const OTHER_FRAME: u32 = 0x4f5f73;

/// The card of a record, with a green edge when it is the open one.
pub(crate) fn shell(id: SharedString, name: String, open: bool) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .role(Role::Group)
        .aria_label(name)
        .flex()
        .flex_col()
        .rounded(px(12.))
        .border_1()
        .border_color(rgb(if open { theme::ACCENT } else { theme::LINE }))
        .bg(rgb(theme::PANEL))
}

/// The title of a record, and what is said under it: in amber when something is missing.
pub(crate) fn heading(title: String, said: String, missing: bool) -> gpui::Div {
    div()
        .flex_1()
        .min_w_0()
        .child(
            div()
                .text_size(px(14.))
                .line_height(px(19.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(
            div()
                .pt_0p5()
                .text_size(px(12.))
                .line_height(px(17.))
                .text_color(rgb(if missing { MISSING } else { theme::MUTED }))
                .child(said),
        )
}

/// What is under the title of an open card.
pub(crate) fn body() -> gpui::Div {
    div()
        .px(px(14.))
        .pt_0p5()
        .pb(px(14.))
        .flex()
        .flex_col()
        .gap(px(14.))
}

/// An action of a record: its icon and its name under it.
pub(crate) fn tile(id: SharedString, image: &str, text: String, color: u32) -> Stateful<gpui::Div> {
    let selector = id.to_string();
    div()
        .id(id)
        .debug_selector(move || selector.clone())
        .role(Role::Button)
        .aria_label(text.clone())
        .flex_none()
        .px_1()
        .py_2()
        .flex()
        .flex_col()
        .items_center()
        .gap_1()
        .rounded(px(9.))
        .border_1()
        .border_color(rgb(theme::LINE))
        .text_size(px(12.))
        .line_height(px(15.))
        .text_center()
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(color))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(theme::HOVER)))
        .child(icon(image, 19., color))
        .child(div().w_full().child(text))
}

/// A line of the way from the person to the image: its dot, its name, and what is there.
pub(crate) fn step(name: String, last: bool, what: Vec<AnyElement>) -> impl IntoElement {
    step_at(name, last, 20., what)
}

/// The same line, whose first thing is a field or chips: the dot and the name are at its middle.
pub(crate) fn step_of_field(name: String, last: bool, what: Vec<AnyElement>) -> impl IntoElement {
    step_at(name, last, 36., what)
}

/// The line, `height` being that of the first thing there.
fn step_at(name: String, last: bool, height: f32, what: Vec<AnyElement>) -> impl IntoElement {
    let dot = height / 2. - 5.;
    div()
        .relative()
        .flex()
        .gap_3()
        .pl(px(20.))
        .when(!last, |d| {
            d.child(
                div()
                    .absolute()
                    .left(px(4.))
                    .top(px(dot + 9.))
                    .bottom(px(-12.))
                    .w(px(2.))
                    .bg(rgb(0xcfe0dc)),
            )
        })
        .child(
            div()
                .absolute()
                .left_0()
                .top(px(dot))
                .size(px(10.))
                .rounded_full()
                .border_2()
                .border_color(rgb(theme::ACCENT))
                .bg(rgb(if last { theme::ACCENT } else { theme::PANEL })),
        )
        .child(
            div()
                .w(px(74.))
                .flex_none()
                .text_size(px(12.))
                .line_height(px(height))
                .text_color(rgb(theme::MUTED))
                .child(name),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .items_start()
                .gap(px(3.))
                .text_size(px(13.))
                .line_height(px(20.))
                .children(what),
        )
}

/// "Open record": its page at the archives, in the browser.
pub(crate) fn open_tile(id: SharedString, url: String) -> Stateful<gpui::Div> {
    tile(id, "open-outside", tr("Open record"), theme::ACCENT)
        .bg(rgb(theme::ACCENT_TINT))
        .border_color(rgb(theme::ACCENT_TINT))
        .on_click(move |_, _, cx: &mut App| cx.open_url(&url))
}

/// "Frame the record", or "Redraw the frame" when it has one.
pub(crate) fn frame_tile(id: SharedString, framed: bool) -> Stateful<gpui::Div> {
    let text = if framed {
        tr("Redraw the frame")
    } else {
        tr("Frame the record")
    };
    tile(id, "frame", text, theme::INK)
}

/// A button under the actions, as wide as the card.
pub(crate) fn wide_button(id: SharedString, text: String) -> Stateful<gpui::Div> {
    small_button(id, text).py_2().text_center()
}

/// The same button while a frame is being drawn: it gives it up.
pub(crate) fn cancel_button(id: SharedString, text: String) -> Stateful<gpui::Div> {
    wide_button(id, text)
        .border_color(rgb(theme::ACCENT))
        .text_color(rgb(theme::ACCENT))
}

/// An image of a record, or a frame on it, which a click shows: its name, and what is said of it.
pub(crate) fn part(
    id: SharedString,
    name: String,
    current: bool,
    what: String,
    missing: bool,
) -> Stateful<gpui::Div> {
    let selector = id.to_string();
    div()
        .id(id)
        .debug_selector(move || selector.clone())
        .role(Role::Button)
        .aria_label(name.clone())
        .flex()
        .items_baseline()
        .gap(px(6.))
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(|d| d.underline())
        .child(
            div()
                .text_color(rgb(theme::ACCENT))
                .when(current, |d| d.font_weight(FontWeight::SEMIBOLD))
                .child(name),
        )
        .child(
            div()
                .text_size(px(12.))
                .text_color(rgb(if missing { MISSING } else { theme::MUTED }))
                .when(missing, |d| d.font_weight(FontWeight::MEDIUM))
                .child(what),
        )
}

/// A field of a record under its name.
pub(crate) fn field(text: String, input: Input) -> gpui::Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_1()
        .child(label(text))
        .child(input)
}

/// "Vue 3" of "vue 3".
pub(crate) fn capital(name: &str) -> String {
    let mut letters = name.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

/// The names of the parts of a record, and which each one is: "Frame 1", "left page" on one image; "View 3", "start of the record" over several.
pub(crate) fn part_names(parts: &[RecordPart]) -> Vec<(String, String)> {
    let one_image = parts.iter().all(|p| p.media == parts[0].media);
    let left = |rect: &Rect| rect[0] + rect[2] < 100;
    let sides: Vec<bool> = parts
        .iter()
        .filter_map(|p| p.area.as_ref())
        .map(left)
        .collect();
    let both = one_image && sides.contains(&true) && sides.contains(&false);
    let of = |(i, part): (usize, &RecordPart)| {
        let name = if one_image {
            tr("Frame %d").replace("%d", &(i + 1).to_string())
        } else {
            capital(&part.name)
        };
        let what = match &part.area {
            Some(rect) if both && left(rect) => tr("left page"),
            Some(_) if both => tr("right page"),
            _ if i == 0 => tr("start of the record"),
            _ => tr("continued"),
        };
        (name, what)
    };
    parts.iter().enumerate().map(of).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(media: &str, name: &str, area: Option<Rect>) -> RecordPart {
        RecordPart {
            media: media.into(),
            file: "a.jpg".into(),
            name: name.into(),
            area,
        }
    }

    /// The two pages of one image, one above the other on a page, and two images.
    #[test]
    fn the_parts_of_a_record_have_names() {
        let names = |parts: &[RecordPart]| {
            let names = part_names(parts).into_iter();
            names.map(|(a, b)| format!("{a}, {b}")).collect::<Vec<_>>()
        };
        let (left, right) = (Some([0, 60, 50, 100]), Some([50, 0, 100, 30]));
        assert_eq!(
            names(&[
                part("m", "view 3 · 1/2", left),
                part("m", "view 3 · 2/2", right)
            ]),
            ["Frame 1, left page", "Frame 2, right page"]
        );
        assert_eq!(
            names(&[
                part("m", "view 3 · 1/2", left),
                part("m", "view 3 · 2/2", left)
            ]),
            ["Frame 1, start of the record", "Frame 2, continued"]
        );
        assert_eq!(
            names(&[part("m", "view 3", right), part("n", "view 4", None)]),
            ["View 3, start of the record", "View 4, continued"]
        );
    }
}
