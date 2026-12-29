//! "Their places": the map and the list.

use gpui::{AnyElement, FontWeight, div, prelude::*, px, rgb};

use crate::i18n::tr;
use crate::person::sheet::components::layout::part;
use crate::person::sheet::model::PersonSheet;
use crate::ui::picture::icon;
use crate::ui::selectable::selectable;
use crate::ui::{colors, theme};

/// "Their places": the map of the person's places, after Gramps' Geography view of one person (gramps/plugins/view/geoperson.py), with the list of the places and what took place there.
pub(crate) fn render_places(
    sheet: &PersonSheet,
    map: Option<AnyElement>,
    wide: bool,
) -> Option<impl IntoElement> {
    if sheet.place_lines.is_empty() && sheet.places.is_empty() {
        return None;
    }
    let map = map.filter(|_| !sheet.places.is_empty()).map(|map| {
        div()
            .id("sheet-map")
            .debug_selector(|| "sheet-map".to_owned())
            .h(px(300.))
            .when(wide, |d| d.flex_1().min_w_0())
            .flex()
            .rounded(px(10.))
            .overflow_hidden()
            .border_1()
            .border_color(rgb(theme::LINE))
            .child(map)
    });
    let mut list = div()
        .id("sheet-places")
        .debug_selector(|| "sheet-places".to_owned())
        .flex()
        .flex_col()
        .when(wide && map.is_some(), |d| {
            d.w(px(280.))
                .flex_none()
                .max_h(px(300.))
                .overflow_y_scroll()
        });
    for (p, place) in sheet.place_lines.iter().enumerate() {
        list = list.child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .py_2()
                .when(p > 0, |d| d.border_t_1().border_color(rgb(0xeceeec)))
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::ACCENT))
                        .child(selectable(format!("place-{p}"), place.title.clone())),
                )
                .children(place.events.iter().map(|(name, kind, year)| {
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_size(px(13.))
                        .text_color(rgb(colors::TEXT_2))
                        .child(icon(name, 14., theme::ACCENT))
                        .child(format!("{kind} {year}"))
                })),
        );
    }
    Some(
        part("sheet-where", tr("Their places"), Vec::new()).child(
            div()
                .flex()
                .gap_6()
                .when(!wide, |d| d.flex_col())
                .children(map)
                .child(list),
        ),
    )
}
