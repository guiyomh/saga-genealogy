//! The pages a book can take, shown small: what a title page, a table of contents or a report looks like once printed, so that a page is chosen by eye. A page of a theme is a picture of the page itself (`crate::ui::assets::book_page`); one of the simple look is drawn here. A Saga addition: Gramps' book dialog lists the names of the reports.

use gpui::prelude::*;
use gpui::{div, px, rgb};
use saga_reports::registry::PluginData;
use saga_reports::themed::Theme;

use crate::i18n::tr;
use crate::ui::theme;

/// The width and height of a drawn page, in the units of its marks: an A4 sheet.
const PAGE: (f32, f32) = (100., 141.);

/// What a mark of a page stands for, which gives its colour.
#[derive(Clone, Copy, PartialEq)]
enum Ink {
    /// A title, or what stands out.
    Accent,
    /// A name in bold.
    Strong,
    /// Text.
    Text,
    /// A box or a picture.
    Tint,
}

/// A mark of a page: a rectangle, with round ends when it is as wide as it is high.
#[derive(Clone, Copy)]
struct Mark {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    ink: Ink,
}

fn mark(x: f32, y: f32, w: f32, h: f32, ink: Ink) -> Mark {
    Mark { x, y, w, h, ink }
}

/// `count` lines of text from (`x`, `y`), the last one shorter.
fn text(x: f32, y: f32, w: f32, count: usize) -> Vec<Mark> {
    (0..count)
        .map(|i| {
            let w = if count > 1 && i + 1 == count {
                w * 0.6
            } else {
                w
            };
            mark(x, y + i as f32 * 6., w, 2.5, Ink::Text)
        })
        .collect()
}

/// The title at the top of a report.
fn heading() -> Vec<Mark> {
    vec![
        mark(12., 14., 48., 6., Ink::Accent),
        mark(12., 24., 14., 1.5, Ink::Accent),
    ]
}

/// The marks of the page of a report; one this file does not know has a title and text.
fn marks(id: &str) -> Vec<Mark> {
    let mut page = Vec::new();
    match id {
        "simple_book_title" => {
            page.push(mark(18., 26., 64., 8., Ink::Accent));
            page.push(mark(30., 39., 40., 4., Ink::Text));
            page.push(mark(28., 54., 44., 44., Ink::Tint));
            page.push(mark(34., 120., 32., 3., Ink::Text));
        }
        "table_of_contents" => {
            page.extend(heading());
            for i in 0..9 {
                let y = 36. + i as f32 * 10.;
                let (x, w) = if i % 3 == 0 { (12., 44.) } else { (20., 30.) };
                let ink = if i % 3 == 0 { Ink::Strong } else { Ink::Text };
                page.push(mark(x, y, w, 2.5, ink));
                if i % 3 != 0 {
                    page.push(mark(82., y, 6., 2.5, ink));
                }
            }
        }
        "alphabetical_index" => {
            page.extend(heading());
            for x in [12., 54.] {
                for group in 0..3 {
                    let y = 34. + group as f32 * 32.;
                    page.push(mark(x, y, 6., 6., Ink::Accent));
                    for i in 0..3 {
                        let y = y + 10. + i as f32 * 6.;
                        page.push(mark(x, y, 22., 2.5, Ink::Text));
                        page.push(mark(x + 28., y, 5., 2.5, Ink::Text));
                    }
                }
            }
        }
        "custom_text" => {
            page.extend(text(24., 40., 52., 3));
            page.extend(text(24., 64., 52., 4));
            page.extend(text(24., 94., 52., 2));
        }
        "family_group" => {
            page.extend(heading());
            for y in [32., 62.] {
                page.push(mark(12., y, 76., 24., Ink::Tint));
                page.push(mark(17., y + 5., 34., 3., Ink::Strong));
                page.extend(text(17., y + 12., 60., 2));
            }
            for i in 0..3 {
                let y = 94. + i as f32 * 12.;
                page.push(mark(12., y, 5., 5., Ink::Accent));
                page.push(mark(22., y + 1., 50., 2.5, Ink::Text));
            }
        }
        "indiv_complete" => {
            page.extend(heading());
            page.push(mark(64., 14., 24., 30., Ink::Tint));
            page.extend(text(12., 32., 42., 3));
            for block in 0..3 {
                let y = 54. + block as f32 * 26.;
                page.push(mark(12., y, 26., 3., Ink::Strong));
                for i in 0..2 {
                    page.push(mark(12., y + 8. + i as f32 * 6., 20., 2.5, Ink::Text));
                    page.push(mark(40., y + 8. + i as f32 * 6., 48., 2.5, Ink::Text));
                }
            }
        }
        "ancestor_report" | "det_ancestor_report" | "det_descendant_report" => {
            let detailed = id != "ancestor_report";
            page.extend(heading());
            let step = if detailed { 34. } else { 17. };
            for i in 0..(if detailed { 3 } else { 6 }) {
                let y = 34. + i as f32 * step;
                page.push(mark(12., y, 5., 3., Ink::Accent));
                page.push(mark(24., y, 36., 3., Ink::Strong));
                page.extend(text(24., y + 7., 64., if detailed { 4 } else { 1 }));
            }
        }
        "descend_report" | "endofline_report" => {
            page.extend(heading());
            let depths: [usize; 9] = if id == "descend_report" {
                [0, 1, 2, 2, 1, 2, 3, 3, 1]
            } else {
                [0, 1, 1, 0, 1, 1, 0, 1, 1]
            };
            for (i, depth) in depths.into_iter().enumerate() {
                let y = 34. + i as f32 * 10.5;
                let x = 12. + depth as f32 * 10.;
                page.push(mark(x, y, 3., 3., Ink::Accent));
                let ink = if depth == 0 { Ink::Strong } else { Ink::Text };
                page.push(mark(x + 6., y, 44., 2.5, ink));
            }
        }
        "kinship_report" => {
            page.extend(heading());
            for block in 0..3 {
                let y = 34. + block as f32 * 32.;
                page.push(mark(12., y, 30., 3., Ink::Strong));
                for i in 0..3 {
                    page.push(mark(18., y + 8. + i as f32 * 6., 38., 2.5, Ink::Text));
                    page.push(mark(64., y + 8. + i as f32 * 6., 24., 2.5, Ink::Text));
                }
            }
        }
        "number_of_ancestors" => {
            page.extend(heading());
            for i in 0..8 {
                let y = 36. + i as f32 * 11.;
                page.push(mark(12., y, 14., 2.5, Ink::Text));
                page.push(mark(32., y - 1., 7. + i as f32 * 7., 5., Ink::Accent));
            }
        }
        "birthday_report" => {
            page.extend(heading());
            for day in 0..4 {
                let y = 34. + day as f32 * 24.;
                page.push(mark(12., y, 5., 5., Ink::Accent));
                for i in 0..3 {
                    let y = y + 1. + i as f32 * 6.;
                    page.push(mark(24., y, 34. - i as f32 * 5., 2.5, Ink::Text));
                    page.push(mark(76., y, 12., 2.5, Ink::Text));
                }
            }
        }
        "records" => {
            page.extend(heading());
            for block in 0..3 {
                let y = 34. + block as f32 * 32.;
                page.push(mark(12., y, 44., 3., Ink::Strong));
                for i in 0..3 {
                    page.push(mark(14., y + 8. + i as f32 * 7., 4., 4., Ink::Accent));
                    let w = 56. - i as f32 * 8.;
                    page.push(mark(24., y + 9. + i as f32 * 7., w, 2.5, Ink::Text));
                }
            }
        }
        "place_report" | "tag_report" | "notelinkreport" => {
            page.extend(heading());
            page.push(mark(12., 34., 76., 8., Ink::Tint));
            for x in [15., 45., 70.] {
                page.push(mark(x, 37., 14., 2.5, Ink::Strong));
                for i in 0..9 {
                    page.push(mark(x, 48. + i as f32 * 8.5, 16., 2.5, Ink::Text));
                }
            }
        }
        "summary" => {
            page.extend(heading());
            for (x, y) in [(12., 34.), (52., 34.), (12., 62.), (52., 62.)] {
                page.push(mark(x, y, 36., 23., Ink::Tint));
                page.push(mark(x + 5., y + 5., 14., 6., Ink::Accent));
                page.push(mark(x + 5., y + 15., 24., 2.5, Ink::Text));
            }
            page.extend(text(12., 96., 76., 4));
        }
        _ => {
            page.extend(heading());
            page.extend(text(12., 34., 76., 5));
            page.extend(text(12., 70., 76., 6));
        }
    }
    page
}

/// The page of a report in a theme, or in the simple look, `width` pixels wide.
pub(super) fn drawn_page(id: &str, theme: Option<Theme>, width: f32) -> gpui::Div {
    let scale = width / PAGE.0;
    let picture = theme.and_then(|t| crate::ui::assets::book_page(t.id(), id));
    let marks = match picture {
        Some(_) => Vec::new(),
        None => marks(id),
    };
    div()
        .relative()
        .flex_none()
        .w(px(width))
        .h(px(PAGE.1 * scale))
        .bg(rgb(theme::PANEL))
        .border_1()
        .border_color(rgb(theme::LINE))
        .rounded(px(3.))
        .overflow_hidden()
        .children(picture.map(|path| gpui::img(path).size_full()))
        .children(marks.into_iter().map(|m| {
            // A mark is never thinner than a pixel, or it would vanish on a small page.
            let (w, h) = ((m.w * scale).max(1.), (m.h * scale).max(1.));
            div()
                .absolute()
                .left(px(m.x * scale))
                .top(px(m.y * scale))
                .w(px(w))
                .h(px(h))
                .rounded(px(if m.w == m.h && m.w < 8. {
                    w / 2.
                } else {
                    scale.min(2.)
                }))
                .bg(rgb(match m.ink {
                    Ink::Accent => theme::ACCENT,
                    Ink::Strong => theme::MUTED,
                    Ink::Text => 0xcdd3ce,
                    Ink::Tint => theme::ACCENT_TINT,
                }))
        }))
}

/// The pages by kind, in the order they are shown: those that make a book, the reports on people, the others.
pub(super) fn kinds() -> Vec<(String, Vec<&'static PluginData>)> {
    let kind = |id: &str| match id {
        "simple_book_title" | "table_of_contents" | "custom_text" | "alphabetical_index" => 0,
        "family_group"
        | "indiv_complete"
        | "ancestor_report"
        | "det_ancestor_report"
        | "descend_report"
        | "det_descendant_report"
        | "kinship_report" => 1,
        _ => 2,
    };
    let mut kinds = vec![
        (tr("To put the book together"), Vec::new()),
        (tr("People and families"), Vec::new()),
        (tr("Lists and figures"), Vec::new()),
    ];
    for pdata in crate::reports::books::available() {
        kinds[kind(pdata.id)].1.push(pdata);
    }
    // The pages that make a book in the order of a book: the title first, the index last.
    let order = [
        "simple_book_title",
        "table_of_contents",
        "custom_text",
        "alphabetical_index",
    ];
    kinds[0]
        .1
        .sort_by_key(|p| order.iter().position(|id| *id == p.id));
    kinds
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each page has a drawing of its own kind that stays on its sheet, and each is in one kind.
    #[test]
    fn every_page_is_drawn_on_its_sheet() {
        crate::i18n::init_language("en_US");
        let other = marks("").len();
        let mut shown = 0;
        for (_, pages) in kinds() {
            assert!(!pages.is_empty());
            for pdata in pages {
                shown += 1;
                let marks = marks(pdata.id);
                assert_ne!(marks.len(), other, "{} has no drawing", pdata.id);
                for theme in Theme::ALL {
                    let picture = crate::ui::assets::book_page(theme.id(), pdata.id);
                    assert!(picture.is_some(), "{} has no picture", pdata.id);
                }
                for m in marks {
                    assert!(
                        m.x >= 0. && m.y >= 0. && m.x + m.w <= PAGE.0 && m.y + m.h <= PAGE.1,
                        "{}: a mark at {}, {} goes out of the page",
                        pdata.id,
                        m.x,
                        m.y
                    );
                }
            }
        }
        assert_eq!(shown, crate::reports::books::available().len());
    }
}
