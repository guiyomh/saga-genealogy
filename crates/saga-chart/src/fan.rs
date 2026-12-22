//! The polar layout of the fan chart: rings of wedges around a centre, each wedge with its text turned along or across the ring and shrunk to fit it.
//!
//! The caller gives the geometry in ring units (a wedge's radii and angles) and the text of each wedge with its rotation; this module draws the wedges, sizes the text of each ring (the largest size at which every wedge of the ring holds its text, as Gramps' `get_optimized_style_sheet` does with its own metrics), and places the title above.
//!
//! Each ring's size is capped at the theme's name size only: Gramps caps every generation at the size of its first generation's style, not at the size of the generation inside it. Angles are in degrees, clockwise from the positive x axis, as y points down on the page.

use std::f32::consts::PI;

use crate::scene::{Align, Color, Fill, Item, Path, Point, Rect, Scene, Stroke, TextRun};
use crate::style::Theme;
use crate::text::{self, FontId};

/// The smallest text size, in points (Gramps stops shrinking at 1).
const MIN_PT: f32 = 1.0;

/// How a wedge's text is laid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextFlow {
    /// Lines across the ring, stacked from the outside in (the inner rings).
    Circular,
    /// Lines along the radius, stacked across the wedge (the outer rings).
    Radial,
    /// Lines centred on the centre of the fan (the centre person of a full circle).
    Centre,
}

/// A wedge: between radii `inner` and `outer` (ring units) and angles `start` and `end`.
#[derive(Debug, Clone, PartialEq)]
pub struct Wedge {
    /// A stable id (a person's), empty for none.
    pub id: String,
    /// The ring: wedges of a ring share a text size.
    pub ring: usize,
    pub inner: f32,
    pub outer: f32,
    pub start: f32,
    pub end: f32,
    /// Whether the wedge's shape is drawn (an empty wedge may be left out).
    pub drawn: bool,
    pub fill: Color,
    pub lines: Vec<String>,
    pub flow: TextFlow,
    /// The rotation of the text about its anchor, degrees clockwise (Gramps' `rotate_text` angle).
    pub rotation: f32,
}

/// A fan chart.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FanChart {
    pub wedges: Vec<Wedge>,
    /// The title, its lines separated by `\n`.
    pub title: Option<String>,
}

/// Where a wedge's text is anchored: the middle of the wedge, or the centre.
fn anchor(w: &Wedge, unit: f32) -> Point {
    if w.flow == TextFlow::Centre {
        return Point::new(0.0, 0.0);
    }
    let mid = ((w.start + w.end) / 2.0).to_radians();
    let r = (w.inner + w.outer) / 2.0 * unit;
    Point::new(r * mid.cos(), r * mid.sin())
}

/// The room a wedge gives its text, in millimetres: the length of a line, the height of the stack of lines.
fn room(w: &Wedge, unit: f32) -> (f32, f32) {
    let (inner, outer) = (w.inner * unit, w.outer * unit);
    let sweep = (w.end - w.start).abs().to_radians();
    match w.flow {
        TextFlow::Centre => (2.0 * outer * 0.8, 2.0 * outer * 0.6),
        TextFlow::Circular if inner == 0.0 && sweep >= PI => {
            // The disc or half disc of the centre person: the chord through the anchor.
            let mid = outer / 2.0;
            (
                2.0 * (outer * outer - mid * mid).sqrt() * 0.85,
                outer * 0.85,
            )
        }
        TextFlow::Circular => {
            let mid = (inner + outer) / 2.0;
            // The chord at the middle radius, at most the width of the ring's outer edge.
            let along = (2.0 * mid * (sweep / 2.0).min(PI / 2.0).sin()).min(2.0 * outer * 0.9);
            (along * 0.88, (outer - inner) * 0.85)
        }
        TextFlow::Radial => ((outer - inner) * 0.9, inner.max(unit * 0.5) * sweep * 0.9),
    }
}

/// The largest size, at most `max_pt`, at which `lines` fit in `room`.
fn fit(lines: &[String], font: FontId, max_pt: f32, room: (f32, f32)) -> f32 {
    let mut size = max_pt;
    for line in lines {
        size = size.min(text::fit_size(line, font, max_pt, MIN_PT, room.0));
    }
    let n = lines.len().max(1) as f32;
    let lh = text::metrics(font, max_pt).line_height;
    if lh > 0.0 {
        size = size.min(max_pt * room.1 / (n * lh));
    }
    size.max(MIN_PT)
}

/// The text size of each ring: the largest, at most the theme's name size, at which every wedge of the ring holds its text.
pub fn ring_sizes(chart: &FanChart, theme: &Theme, unit: f32) -> Vec<f32> {
    let (font, max_pt) = theme.typography.name;
    let rings = chart.wedges.iter().map(|w| w.ring + 1).max().unwrap_or(0);
    let mut sizes = vec![max_pt; rings];
    for w in chart.wedges.iter().filter(|w| !w.lines.is_empty()) {
        sizes[w.ring] = sizes[w.ring].min(fit(&w.lines, font, max_pt, room(w, unit)));
    }
    sizes
}

/// The outline of a wedge.
fn wedge_path(w: &Wedge, unit: f32) -> Path {
    let c = Point::new(0.0, 0.0);
    let (a0, a1) = (w.start.to_radians(), w.end.to_radians());
    let full = (w.end - w.start).abs() >= 360.0;
    let mut p = Path::new();
    p.arc(c, w.outer * unit, a0, a1);
    if w.inner > 0.0 {
        if full {
            p.close();
            p.arc(c, w.inner * unit, a1, a0);
        } else {
            p.arc(c, w.inner * unit, a1, a0);
        }
    } else if !full {
        p.line_to(c);
    }
    p.close();
    p
}

/// Draw the chart, `unit` millimetres to a ring unit.
pub fn render(chart: &FanChart, theme: &Theme, unit: f32) -> Scene {
    let mut scene = Scene::new(0.0, 0.0);
    let sizes = ring_sizes(chart, theme, unit);
    let (font, _) = theme.typography.name;
    for w in chart.wedges.iter().filter(|w| w.drawn) {
        // Lines of the page's colour part tinted wedges; wedges of the page's colour are outlined.
        let line = if w.fill == theme.palette.background {
            theme.palette.box_stroke
        } else {
            theme.palette.background
        };
        scene.push(Item::Path {
            path: wedge_path(w, unit),
            fill: Some(Fill::solid(w.fill)),
            stroke: Some(Stroke::solid(line, theme.line_width)),
        });
    }
    for w in chart.wedges.iter().filter(|w| !w.lines.is_empty()) {
        let size = sizes[w.ring];
        let m = text::metrics(font, size);
        let at = anchor(w, unit);
        let n = w.lines.len() as f32;
        let top = at.y - n * m.line_height / 2.0;
        let items = w
            .lines
            .iter()
            .enumerate()
            .map(|(i, line)| {
                let baseline = top + i as f32 * m.line_height + m.ascent;
                Item::Text(TextRun::at(
                    Point::new(at.x, baseline),
                    text::shape(line, font, size),
                    theme.palette.text,
                    Align::Center,
                ))
            })
            .collect();
        scene.push(Item::Group {
            id: (!w.id.is_empty()).then(|| w.id.clone()),
            rotate: (w.rotation != 0.0).then_some((w.rotation, at)),
            items,
        });
    }
    if let Some(title) = &chart.title {
        let fan = scene
            .content_bounds()
            .unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0));
        let (tfont, tsize) = theme.typography.title;
        let m = text::metrics(tfont, tsize);
        let lines: Vec<&str> = title.split('\n').collect();
        let gap = 6.0;
        let top = fan.y - gap - lines.len() as f32 * m.line_height;
        for (i, line) in lines.iter().enumerate() {
            scene.push(Item::Text(TextRun::at(
                Point::new(fan.center().x, top + i as f32 * m.line_height + m.ascent),
                text::shape(line, tfont, tsize),
                theme.palette.text,
                Align::Center,
            )));
        }
    }
    scene.fit_to_content(2.0);
    scene
}

/// The fill of generation `g` of `n` in a fan coloured by generation: the theme's accent, lighter outwards.
pub fn generation_fill(theme: &Theme, g: usize, n: usize) -> Color {
    let t = if n > 1 {
        g as f32 / (n - 1) as f32
    } else {
        0.0
    };
    theme.palette.accent.tint(0.55 + 0.37 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wedge(ring: usize, inner: f32, outer: f32, start: f32, end: f32, flow: TextFlow) -> Wedge {
        Wedge {
            id: String::new(),
            ring,
            inner,
            outer,
            start,
            end,
            drawn: true,
            fill: Color::WHITE,
            lines: vec![
                "Lewis Anderson".into(),
                "Garner von Zieliński".into(),
                "1855 - 1911".into(),
            ],
            flow,
            rotation: 0.0,
        }
    }

    #[test]
    fn text_fits_its_wedge() {
        let theme = Theme::eventail();
        let chart = FanChart {
            wedges: vec![
                wedge(0, 0.0, 1.0, 180.0, 360.0, TextFlow::Circular),
                wedge(1, 1.0, 2.0, 180.0, 270.0, TextFlow::Circular),
                wedge(2, 3.0, 5.0, 180.0, 185.0, TextFlow::Radial),
            ],
            title: None,
        };
        let unit = 20.0;
        let sizes = ring_sizes(&chart, &theme, unit);
        assert!(
            sizes.iter().all(|s| *s <= theme.typography.name.1),
            "{sizes:?}"
        );
        for w in &chart.wedges {
            let (along, across) = room(w, unit);
            let size = sizes[w.ring];
            for line in &w.lines {
                assert!(text::width(line, theme.typography.name.0, size) <= along + 0.01);
            }
            let lh = text::metrics(theme.typography.name.0, size).line_height;
            assert!(lh * w.lines.len() as f32 <= across + 0.01);
        }
    }

    #[test]
    fn a_half_fan_is_drawn_above_its_centre() {
        let theme = Theme::eventail();
        let mut w = wedge(0, 0.0, 1.0, 180.0, 360.0, TextFlow::Circular);
        w.lines.clear();
        let chart = FanChart {
            wedges: vec![w],
            title: Some("Fan\nChart".into()),
        };
        let scene = render(&chart, &theme, 50.0);
        // A half disc of radius 50, its separator and the margins; two title lines above it.
        assert!((scene.width - 104.5).abs() < 0.5, "{}", scene.width);
        assert!(
            scene.height
                > 50.0
                    + 2.0
                        * text::metrics(theme.typography.title.0, theme.typography.title.1)
                            .line_height
        );
    }
}
