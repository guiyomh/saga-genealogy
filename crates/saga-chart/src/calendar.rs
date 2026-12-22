//! Saga's own month grids, for the calendar (gramps/plugins/drawreport/calendarreport.py chooses each day's texts, the titles and the first day of the week; Saga draws the page, as `port/plans/etape-8.md` decides).

use crate::scene::{Align, Fill, Item, Path, Point, Rect, Scene, Stroke, TextRun};
use crate::style::Theme;
use crate::text;

/// One month on one page.
#[derive(Debug, Clone, PartialEq)]
pub struct MonthGrid {
    pub title: String,
    /// The names of the days of the week, from the first column.
    pub weekdays: Vec<String>,
    /// The column of the month's first day (0 for the first column).
    pub first_column: usize,
    pub days_in_month: u32,
    /// Each day's texts, in order.
    pub days: Vec<(u32, Vec<DayText>)>,
    /// The lines at the foot of the page.
    pub footer: Vec<String>,
}

/// A text in a day's cell.
#[derive(Debug, Clone, PartialEq)]
pub struct DayText {
    pub text: String,
    /// A holiday, drawn in the accent colour; otherwise a birthday or anniversary.
    pub holiday: bool,
}

/// The smallest size, in points, the text of a crowded day is reduced to.
const MIN_PT: f32 = 4.5;

/// The month as a page of `width` by `height` millimetres: the title, the weekday names, a grid of weeks and the footer.
pub fn render(month: &MonthGrid, theme: &Theme, width: f32, height: f32) -> Scene {
    let p = &theme.palette;
    let mut scene = Scene::new(width, height);
    let (tfont, tsize) = theme.typography.title;
    let tm = text::metrics(tfont, tsize);
    let mut y = tm.ascent;
    scene.push(Item::Text(TextRun::at(
        Point::new(width / 2.0, y),
        text::shape(&month.title, tfont, tsize),
        p.accent,
        Align::Center,
    )));
    y += tm.descent + 4.0;
    let (dfont, dsize) = theme.typography.detail;
    let dm = text::metrics(dfont, dsize);
    let (nfont, nsize) = theme.typography.name;
    let nm = text::metrics(nfont, nsize);
    // The footer's height, kept free at the bottom.
    let footer_h = month.footer.iter().filter(|l| !l.trim().is_empty()).count() as f32
        * (dm.ascent + dm.descent + 1.0);
    let columns = month.weekdays.len().max(1);
    let cell_w = width / columns as f32;
    for (i, name) in month.weekdays.iter().enumerate() {
        scene.push(Item::Text(TextRun::at(
            Point::new((i as f32 + 0.5) * cell_w, y + nm.ascent),
            text::shape(name, nfont, nsize),
            p.muted,
            Align::Center,
        )));
    }
    y += nm.ascent + nm.descent + 2.0;
    let weeks = (month.first_column + month.days_in_month as usize).div_ceil(columns);
    let grid_h = (height - y - footer_h - 3.0).max(10.0);
    let cell_h = grid_h / weeks.max(1) as f32;
    for day in 1..=month.days_in_month {
        let k = month.first_column + day as usize - 1;
        let cell = Rect::new(
            (k % columns) as f32 * cell_w,
            y + (k / columns) as f32 * cell_h,
            cell_w,
            cell_h,
        );
        let texts = month
            .days
            .iter()
            .find(|(d, _)| *d == day)
            .map(|(_, t)| t.as_slice())
            .unwrap_or(&[]);
        let holiday = texts.iter().any(|t| t.holiday);
        let inner = cell.inflate(-0.6);
        let fill = if holiday {
            Fill {
                color: p.accent,
                opacity: 0.08,
            }
        } else {
            Fill::solid(p.box_fill)
        };
        scene.push(Item::fill(
            Path::rounded_rect(inner, theme.corner_radius.min(2.0)),
            fill,
        ));
        scene.push(Item::stroke(
            Path::rounded_rect(inner, theme.corner_radius.min(2.0)),
            Stroke::solid(p.box_stroke, theme.box_stroke_width),
        ));
        let mut items = vec![Item::Text(TextRun::at(
            Point::new(inner.right() - 1.5, inner.y + 1.0 + nm.ascent),
            text::shape(&day.to_string(), nfont, nsize),
            if holiday { p.accent } else { p.text },
            Align::End,
        ))];
        // The day's texts, wrapped to the cell and made smaller until they fit.
        let room_w = inner.width - 3.0;
        let top = inner.y + 1.0 + nm.ascent + nm.descent + 0.5;
        let room_h = inner.bottom() - 1.0 - top;
        let mut size = dsize;
        let lines = loop {
            let lines: Vec<(String, bool)> = texts
                .iter()
                .flat_map(|t| {
                    text::wrap(&t.text, dfont, size, room_w)
                        .into_iter()
                        .map(move |l| (l, t.holiday))
                })
                .collect();
            let m = text::metrics(dfont, size);
            if lines.len() as f32 * (m.ascent + m.descent) <= room_h || size <= MIN_PT {
                break lines;
            }
            size = (size - 0.5).max(MIN_PT);
        };
        let m = text::metrics(dfont, size);
        let mut ly = top;
        for (l, holiday) in lines {
            if ly + m.ascent + m.descent > inner.bottom() {
                break;
            }
            ly += m.ascent;
            items.push(Item::Text(TextRun::at(
                Point::new(inner.x + 1.5, ly),
                text::shape(&l, dfont, size),
                if holiday { p.accent } else { p.text },
                Align::Start,
            )));
            ly += m.descent;
        }
        scene.push(Item::group(format!("day-{day}"), items));
    }
    let mut fy = height - footer_h;
    for l in month.footer.iter().filter(|l| !l.trim().is_empty()) {
        fy += dm.ascent;
        scene.push(Item::Text(TextRun::at(
            Point::new(width / 2.0, fy),
            text::shape(l, dfont, dsize),
            p.muted,
            Align::Center,
        )));
        fy += dm.descent + 1.0;
    }
    scene
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_fall_in_their_weekday_column() {
        let month = MonthGrid {
            title: "January 2026".into(),
            weekdays: ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]
                .map(String::from)
                .to_vec(),
            first_column: 4,
            days_in_month: 31,
            days: vec![
                (
                    1,
                    vec![DayText {
                        text: "New Year's Day".into(),
                        holiday: true,
                    }],
                ),
                (
                    20,
                    (0..30)
                        .map(|i| DayText {
                            text: format!("Someone with a long name, {i}"),
                            holiday: false,
                        })
                        .collect(),
                ),
            ],
            footer: vec!["Line one".into(), String::new(), "Line three".into()],
        };
        let (w, h) = (277.0, 190.0);
        let scene = render(&month, &Theme::classique_saga(), w, h);
        let day = |d: u32| {
            scene
                .items
                .iter()
                .find(|i| matches!(i, Item::Group { id: Some(g), .. } if *g == format!("day-{d}")))
                .and_then(Item::bounds)
                .unwrap()
        };
        let cell = w / 7.0;
        // 1 January is a Thursday, the fifth column; the 4th a Sunday, the first.
        assert!(day(1).right() <= 5.0 * cell && day(1).x >= 4.0 * cell);
        assert!(day(4).right() <= cell);
        // A crowded day keeps to its cell.
        let crowded = day(20);
        assert!(
            crowded.bottom() <= h && crowded.right() <= 3.0 * cell + 0.01,
            "{crowded:?}"
        );
    }
}
