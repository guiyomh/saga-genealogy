//! The bar that keeps the name and the chips of the person in sight once their name has left the top of the page (a Saga addition, asked by the user on 2027-01-01).

use std::cell::Cell;
use std::rc::Rc;

use gpui::{Bounds, FontWeight, Pixels, ScrollHandle, canvas, div, prelude::*, px, rgb};

use crate::person::sheet::components::actions::Pinned;
use crate::person::sheet::components::identity::{marks, render_badges, surname_line};
use crate::person::sheet::model::PersonSheet;
use crate::ui::selectable::{selectable, selection_page};
use crate::ui::tags::TagMarks;
use crate::ui::{fonts, theme};

/// Laid over the name: notes whether it is above the top of the page, and has the sheet drawn again when that changes.
pub(crate) fn watch_name(scroll: &ScrollHandle, pinned: &Rc<Pinned>) -> impl IntoElement {
    let (scroll, pinned) = (scroll.clone(), pinned.clone());
    canvas(
        move |bounds, window, cx| {
            let now = bounds.bottom() <= scroll.bounds().top();
            if !now {
                pinned.clear_associations.set(false);
            }
            if pinned.passed.replace(now) != now {
                window.defer(cx, |window, _| window.refresh());
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_full()
}

/// Laid over the bar: its height depends on the name, the chips and the tags, so the associations just scrolled to are moved from under it once it is measured.
fn clear_associations(
    scroll: &ScrollHandle,
    pinned: &Rc<Pinned>,
    associations: &Rc<Cell<Bounds<Pixels>>>,
) -> impl IntoElement {
    let (scroll, pinned, associations) = (scroll.clone(), pinned.clone(), associations.clone());
    canvas(
        move |bar, window, cx| {
            let hidden = bar.bottom() + px(20.) - associations.get().top();
            if pinned.clear_associations.take() && hidden > px(0.) {
                let mut offset = scroll.offset();
                offset.y += hidden;
                scroll.set_offset(offset);
                window.defer(cx, |window, _| window.refresh());
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_full()
}

/// The names on one line, the surname in capitals; or what the lists call someone without a name.
pub fn pinned_name(sheet: &PersonSheet) -> String {
    let name = [sheet.given.clone(), surname_line(sheet)]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if name.is_empty() {
        sheet.card.name.clone()
    } else {
        name
    }
}

/// The bar: the names, then the chips and the tags, which go to the next line when the window is narrow. The wheel over it still scrolls the page.
pub(crate) fn render_pinned(
    sheet: &PersonSheet,
    scroll: &ScrollHandle,
    pinned: &Rc<Pinned>,
    associations: &Rc<Cell<Bounds<Pixels>>>,
) -> impl IntoElement {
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
        .child(clear_associations(scroll, pinned, associations))
        .child(
            div()
                .debug_selector(|| "pinned-name".to_owned())
                .max_w_full()
                .font_family(fonts::TITLE)
                .text_size(px(18.))
                .line_height(px(26.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::INK))
                .child(selectable("name", pinned_name(sheet))),
        )
        .child(render_badges(sheet, "pinned").children(marks(
            sheet,
            TagMarks::default(),
            "pinned",
        )));
    selection_page("sheet-pinned-selection", bar)
}
