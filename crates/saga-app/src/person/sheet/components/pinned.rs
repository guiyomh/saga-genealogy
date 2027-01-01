//! The bar that keeps the name and the chips of the person in sight once their name has left the top of the page (a Saga addition, asked by the user on 2027-01-01).

use std::cell::Cell;
use std::rc::Rc;

use gpui::{FontWeight, Pixels, ScrollHandle, canvas, div, prelude::*, px, rgb};

use crate::person::sheet::components::identity::{render_badges, render_marks, surname_line};
use crate::person::sheet::model::PersonSheet;
use crate::person::sheet::view::TWO_COLUMNS;
use crate::ui::selectable::{selectable, selection_page};
use crate::ui::tags::TagMarks;
use crate::ui::{fonts, theme};

/// The room to leave above what the page scrolls to, so that the bar does not cover it: two lines in a wide content, the name and three lines of chips in a narrow one.
pub(crate) fn pinned_room(width: f32) -> Pixels {
    px(if width >= TWO_COLUMNS { 90. } else { 170. })
}

/// Laid over the name: notes in `passed` whether it is above the top of the page, and has the sheet drawn again when that changes.
pub(crate) fn watch_name(scroll: &ScrollHandle, passed: &Rc<Cell<bool>>) -> impl IntoElement {
    let (scroll, passed) = (scroll.clone(), passed.clone());
    canvas(
        move |bounds, window, cx| {
            let now = bounds.bottom() <= scroll.bounds().top();
            if passed.replace(now) != now {
                window.defer(cx, |window, _| window.refresh());
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_full()
}

/// The bar: the names on one line, then the chips and the tags, which go to the next line when the window is narrow. The wheel over it still scrolls the page.
pub(crate) fn render_pinned(sheet: &PersonSheet) -> impl IntoElement {
    let name = [sheet.given.clone(), surname_line(sheet)]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let name = if name.is_empty() {
        sheet.card.name.clone()
    } else {
        name
    };
    let bar = div()
        .id("sheet-pinned")
        .debug_selector(|| "sheet-pinned".to_owned())
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .block_mouse_except_scroll()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x_4()
        .gap_y_2()
        // The margins of the page and of its panel: the bar's texts are under the sheet's.
        .px(px(60.))
        .py_2p5()
        .bg(rgb(theme::PANEL))
        .border_b_1()
        .border_color(rgb(theme::LINE))
        .shadow_sm()
        .child(
            div()
                .max_w_full()
                .font_family(fonts::TITLE)
                .text_size(px(18.))
                .line_height(px(26.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::INK))
                .child(selectable("name", name)),
        )
        .child(render_badges(sheet, "pinned"))
        .when(sheet.private || !sheet.tags.is_empty(), |d| {
            d.child(render_marks(sheet, TagMarks::default(), "pinned"))
        });
    selection_page("sheet-pinned-selection", bar)
}
