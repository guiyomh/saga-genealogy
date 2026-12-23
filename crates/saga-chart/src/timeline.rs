//! Saga's own timeline: a year axis and a lane per person, for the timeline chart (gramps/plugins/drawreport/timeline.py chooses the people, their years and the axis; Saga draws them, as `port/plans/etape-8.md` decides).

use crate::light::{Legend, Light, legend, light};
use crate::scene::{Align, Fill, Item, Path, Point, Rect, Scene, Stroke, TextRun};
use crate::style::{Accent, TextRole, Theme};
use crate::text;

/// A timeline: its title lines, the years of its grid lines with their labels, and its rows.
#[derive(Debug, Clone, PartialEq)]
pub struct Timeline {
    pub title: Vec<String>,
    /// The axis runs from `low` to `high` (years).
    pub low: f32,
    pub high: f32,
    /// The grid lines: a year and its label.
    pub grid: Vec<(f32, String)>,
    /// A heading in place of the year labels when no one has a year (Gramps' "No Date Information").
    pub heading: Option<String>,
    pub rows: Vec<TimelineRow>,
    /// The legend of the lights, on every page, when they are shown.
    pub legend: Option<Legend>,
}

/// A person's lane: an id (for the preview), the name, the accent, and the years of birth and death when known.
#[derive(Debug, Clone, PartialEq)]
pub struct TimelineRow {
    pub id: String,
    pub name: String,
    pub accent: Accent,
    pub start: Option<f32>,
    pub end: Option<f32>,
    /// The person's light, before their name.
    pub light: Option<Light>,
}

/// The width of the axis, in millimetres, in [`render`].
const AXIS: f32 = 200.0;
/// The height of a lane.
const LANE: f32 = 6.0;
/// The width the lights take before the names, and their radius.
const LIGHTS: f32 = 4.0;
const LIGHT: f32 = 1.2;
/// The radius of a birth or death mark.
const MARK: f32 = 1.1;

/// The timeline drawn from the top left: names on the left, the axis to their right, [`AXIS`] wide.
pub fn render(chart: &Timeline, theme: &Theme) -> Scene {
    render_with(chart, theme, AXIS, names_width(chart, theme))
}

/// The width of the names' column.
fn names_width(chart: &Timeline, theme: &Theme) -> f32 {
    let (nfont, nsize) = theme.typography.of(TextRole::Detail);
    let names = chart
        .rows
        .iter()
        .map(|r| text::width(&r.name, nfont, nsize))
        .fold(20.0, f32::max)
        .min(70.0);
    if chart.legend.is_some() {
        names + LIGHTS
    } else {
        names
    }
}

/// The timeline over pages of `width` by `height` millimetres, as Gramps prints it: the axis fills the width beside the names, each page holds as many lanes as fit under the year labels, the title is on the first page only.
pub fn render_pages(chart: &Timeline, theme: &Theme, width: f32, height: f32) -> Vec<Scene> {
    // The year labels, centred on the axis's ends, stand out by half their width; the scene keeps a margin of 2 on each side.
    let (font, size) = theme.typography.of(TextRole::Detail);
    let label = chart
        .grid
        .iter()
        .map(|(_, l)| text::width(l, font, size))
        .fold(0.0, f32::max);
    let axis = (width - names_width(chart, theme) - 4.0 - 4.0 - label / 2.0 - 0.5).max(40.0);
    let mut pages = Vec::new();
    let mut rest: &[TimelineRow] = &chart.rows;
    loop {
        let first = pages.is_empty();
        let mut page = Timeline {
            rows: Vec::new(),
            ..chart.clone()
        };
        if !first {
            page.title.clear();
        }
        // The page's height without lanes: the title and the year labels, and one lane (the grid's least height).
        let header = render_with(&page, theme, axis, 0.0).height - LANE;
        let fit = (((height - 4.0 - header) / LANE).floor() as usize).max(1);
        let n = fit.min(rest.len());
        page.rows = rest[..n].to_vec();
        // The names' column keeps the width of the whole chart's.
        pages.push(render_with(&page, theme, axis, names_width(chart, theme)));
        rest = &rest[n..];
        if rest.is_empty() {
            break;
        }
    }
    pages
}

fn render_with(chart: &Timeline, theme: &Theme, axis: f32, names_w: f32) -> Scene {
    let p = &theme.palette;
    let (nfont, nsize) = theme.typography.of(TextRole::Detail);
    let nm = text::metrics(nfont, nsize);
    let x0 = names_w + 4.0;
    let mut scene = Scene::new(x0 + axis, 10.0);
    let span = (chart.high - chart.low).max(1.0);
    let x_of = |year: f32| x0 + (year - chart.low) / span * axis;
    // Title.
    let mut y = 0.0;
    for (i, l) in chart.title.iter().enumerate() {
        let role = if i == 0 {
            TextRole::Title
        } else {
            TextRole::Detail
        };
        let (font, size) = theme.typography.of(role);
        let m = text::metrics(font, size);
        y += m.ascent;
        let color = if i == 0 { p.text } else { p.muted };
        scene.push(Item::Text(TextRun::at(
            Point::new(x0 + axis / 2.0, y),
            text::shape(l, font, size),
            color,
            Align::Center,
        )));
        y += m.descent + theme.typography.line_gap + 1.0;
    }
    if let Some(words) = &chart.legend {
        for item in legend(words, theme, x0 + axis / 2.0, y, axis, nsize) {
            scene.push(item);
        }
        y += nm.line_height;
    }
    y += 3.0;
    // Year labels above the grid.
    y += nm.ascent;
    for (year, label) in &chart.grid {
        scene.push(Item::Text(TextRun::at(
            Point::new(x_of(*year), y),
            text::shape(label, nfont, nsize),
            p.muted,
            Align::Center,
        )));
    }
    if let Some(heading) = &chart.heading {
        scene.push(Item::Text(TextRun::at(
            Point::new(x0 + axis / 2.0, y),
            text::shape(heading, nfont, nsize),
            p.muted,
            Align::Center,
        )));
    }
    y += nm.descent + 2.0;
    let top = y;
    let bottom = top + chart.rows.len().max(1) as f32 * LANE;
    // Every other lane lightly shaded, then the grid over them.
    for k in (1..chart.rows.len()).step_by(2) {
        let r = Rect::new(0.0, top + k as f32 * LANE, x0 + axis, LANE);
        scene.push(Item::fill(
            Path::rect(r),
            Fill {
                color: p.accent,
                opacity: 0.05,
            },
        ));
    }
    for (year, _) in &chart.grid {
        let mut g = Path::new();
        g.move_to(Point::new(x_of(*year), top - 1.0))
            .line_to(Point::new(x_of(*year), bottom));
        scene.push(Item::stroke(g, Stroke::solid(p.box_stroke, 0.2)));
    }
    for (k, row) in chart.rows.iter().enumerate() {
        let mid = top + k as f32 * LANE + LANE / 2.0;
        let mut items = vec![Item::Text(TextRun::at(
            Point::new(names_w, mid + (nm.ascent - nm.descent) / 2.0),
            text::shape(&row.name, nfont, nsize),
            p.text,
            Align::End,
        ))];
        if let Some(which) = row.light {
            light(
                &mut items,
                which,
                Point::new(
                    names_w - text::width(&row.name, nfont, nsize) - LIGHTS / 2.0,
                    mid,
                ),
                LIGHT,
                theme.mono,
            );
        }
        let color = p.accent_color(row.accent);
        if let (Some(a), Some(b)) = (row.start, row.end) {
            let r = Rect::new(x_of(a), mid - 1.2, (x_of(b) - x_of(a)).max(0.0), 2.4);
            items.push(Item::fill(
                Path::rounded_rect(r, 1.2),
                Fill {
                    color,
                    opacity: 0.35,
                },
            ));
        }
        // Birth an open mark, death a filled one, as Gramps draws them.
        for (year, filled) in [(row.start, false), (row.end, true)] {
            let Some(year) = year else { continue };
            let c = Point::new(x_of(year), mid);
            let dot = Path::ellipse(Rect::new(c.x - MARK, c.y - MARK, 2.0 * MARK, 2.0 * MARK));
            if filled {
                items.push(Item::fill(dot, Fill::solid(color)));
            } else {
                items.push(Item::fill(dot.clone(), Fill::solid(p.background)));
                items.push(Item::stroke(dot, Stroke::solid(color, 0.5)));
            }
        }
        scene.push(Item::group(&row.id, items));
    }
    scene.fit_to_content(2.0);
    scene
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_timelines_go_over_pages() {
        let rows = (0..100)
            .map(|k| TimelineRow {
                id: format!("I{k}"),
                name: format!("Person {k}"),
                accent: Accent::Female,
                start: Some(1800.0 + k as f32),
                end: Some(1850.0 + k as f32),
                light: None,
            })
            .collect();
        let chart = Timeline {
            legend: None,
            title: vec!["Timeline".into()],
            low: 1800.0,
            high: 1950.0,
            grid: vec![(1800.0, "1800".into()), (1950.0, "1950".into())],
            heading: None,
            rows,
        };
        let pages = render_pages(&chart, &Theme::classique_saga(), 190.0, 277.0);
        assert!(pages.len() > 1);
        let mut seen = 0;
        for page in &pages {
            assert!(
                page.height <= 277.0 && page.width <= 190.0 + 0.01,
                "{} x {}",
                page.width,
                page.height
            );
            seen += page
                .items
                .iter()
                .filter(|i| matches!(i, Item::Group { .. }))
                .count();
        }
        assert_eq!(seen, 100, "every person once");
    }

    #[test]
    fn lives_span_their_years_on_the_axis() {
        let row = |id: &str, s: Option<f32>, e: Option<f32>| TimelineRow {
            id: id.into(),
            name: format!("Person {id}"),
            accent: Accent::Male,
            start: s,
            end: e,
            light: None,
        };
        let chart = Timeline {
            legend: None,
            title: vec!["Timeline".into()],
            low: 1800.0,
            high: 1900.0,
            grid: (0..=10)
                .map(|k| (1800.0 + 10.0 * k as f32, format!("{}", 1800 + 10 * k)))
                .collect(),
            heading: None,
            rows: vec![
                row("a", Some(1800.0), Some(1850.0)),
                row("b", Some(1850.0), None),
                row("c", None, Some(1900.0)),
            ],
        };
        let scene = render(&chart, &Theme::classique_saga());
        let group = |id: &str| {
            scene
                .items
                .iter()
                .find(|i| matches!(i, Item::Group { id: Some(g), .. } if g == id))
                .and_then(Item::bounds)
                .unwrap()
        };
        let (a, b, c) = (group("a"), group("b"), group("c"));
        // The life of a ends where b's begins, and c dies at the end of the axis, half an axis further (a birth ring's stroke adds a quarter millimetre).
        assert!((b.right() - a.right() - 0.25).abs() < 0.01, "{a:?} {b:?}");
        assert!(
            (c.right() - b.right() - AXIS / 2.0 + 0.25).abs() < 0.01,
            "{b:?} {c:?}"
        );
    }
}
