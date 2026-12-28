//! "Photos and records".

use std::path::PathBuf;

use gpui::{FontWeight, ObjectFit, Role, SharedString, div, img, prelude::*, px, rgb};

use crate::i18n::tr;
use crate::person::sheet::components::actions::SheetEdit;
use crate::person::sheet::components::layout::part;
use crate::person::sheet::model::PersonSheet;
use crate::records::lines::MediaLine;
use crate::ui::click::Navigate;
use crate::ui::picture::thumbnail;
use crate::ui::text::{caption, small_text, text_action};
use crate::ui::{colors, theme};

/// The media of a sheet or family: the cached thumbnail of a line (`crate::media::thumbnails`), and what a click on the line at an index does (open the document view, D5).
pub struct MediaNav<'a> {
    pub thumb: &'a dyn Fn(&MediaLine) -> Option<PathBuf>,
    pub open: &'a dyn Fn(usize) -> Navigate,
}

pub(crate) fn render_media(
    sheet: &PersonSheet,
    nav: Option<&MediaNav>,
    edit: Option<&SheetEdit>,
) -> Option<impl IntoElement> {
    if sheet.media.is_empty() && sheet.records.is_empty() && edit.is_none() {
        return None;
    }
    let add = edit.map(|edit| {
        text_action("sheet-add-media", tr("+ Document"), (edit.add_media)()).into_any_element()
    });
    let mut media = part(
        "sheet-media",
        tr("Photos and records"),
        add.into_iter().collect(),
    );
    if sheet.media.is_empty() && sheet.records.is_empty() {
        media = media.child(small_text(tr("No document yet.")));
    }
    let mut grid = div().flex().flex_wrap().gap_4();
    for (index, item) in sheet.media.iter().enumerate() {
        grid = grid.child(media_card(index, item, &item.path, nav));
    }
    media = media.child(grid);
    if !sheet.records.is_empty() {
        let mut grid = div().flex().flex_wrap().gap_4();
        for (i, record) in sheet.records.iter().enumerate() {
            // Their place in `PersonSheet::all_media`, after the person's own.
            let index = sheet.media.len() + i;
            grid = grid.child(media_card(index, &record.line, &record.note(), nav));
        }
        media = media.child(
            div()
                .id("sheet-records")
                .debug_selector(|| "sheet-records".to_owned())
                .flex()
                .flex_col()
                .gap_2()
                .child(caption(tr("Records")))
                .child(grid),
        );
    }
    Some(media)
}

/// The height of the pictures of "Photos and records".
const TILE: f32 = 150.;

/// A media of the sheet: its picture, as wide as its shape asks, its title and a note under it; a click opens it in the document view.
fn media_card(
    index: usize,
    item: &MediaLine,
    note: &str,
    nav: Option<&MediaNav>,
) -> impl IntoElement {
    let thumb = nav.and_then(|nav| (nav.thumb)(item));
    let selector = format!("sheet-media-{index}");
    // The text takes the width of the picture, without widening the card.
    let line = |size: f32, text: String| {
        div()
            .w_0()
            .min_w_full()
            .text_size(px(size))
            .line_clamp(2)
            .child(text)
    };
    let mut card = div()
        .id(SharedString::from(selector.clone()))
        .debug_selector(move || selector)
        .role(Role::Button)
        .aria_label(item.title.clone())
        .min_w(px(120.))
        .flex()
        .flex_col()
        .gap_1()
        .child(match thumb {
            Some(path) => div()
                .flex()
                .child(
                    img(path)
                        .h(px(TILE))
                        .max_w(px(280.))
                        .rounded(px(8.))
                        .object_fit(ObjectFit::Cover),
                )
                .into_any_element(),
            None => thumbnail(None, TILE, TILE),
        })
        // A media without a title of its own is titled by its path: it is written once.
        .when(item.title != note, |d| {
            d.child(
                line(14., item.title.clone())
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(theme::INK)),
            )
        })
        .child(line(12., note.to_owned()).text_color(rgb(colors::MUTED_2)));
    if let Some(nav) = nav {
        card = card.cursor_pointer().on_click((nav.open)(index));
    }
    card
}
