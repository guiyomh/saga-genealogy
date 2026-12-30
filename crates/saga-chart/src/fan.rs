//! The polar layout of the fan chart: rings of wedges around a centre, each wedge with its text turned along or across the ring and shrunk to fit it.
//!
//! The caller gives the geometry in ring units (a wedge's radii and angles) and the text of each wedge with its rotation; this module colours the wedges ([`FanStyle`]), sizes the text of each ring, draws the light of each person when there is one, and places the title above and the legend of the lights below.
//!
//! Gramps' `get_optimized_style_sheet` gives a ring the largest size at which every wedge holds its text: one long name makes a whole ring unreadable. Here a long name is cut over several lines where its wedge has the room, and the few wedges that still hold less than the others are the only ones written smaller ([`text_layouts`]).
//!
//! Each ring's size is capped at the theme's name size only: Gramps caps every generation at the size of its first generation's style, not at the size of the generation inside it. On a poster, whose rings are wider than [`SHEET_UNIT`], the cap, the title and the lines grow with the rings. Angles are in degrees, clockwise from the positive x axis, as y points down on the page.

use std::f32::consts::PI;

use crate::light::{Legend, Light, legend, light};
use crate::scene::{Align, Color, Fill, Item, Path, Point, Rect, Scene, Stroke, TextRun};
use crate::style::{Accent, Theme};
use crate::text::{self, FontId};

/// The smallest text size, in points (Gramps stops shrinking at 1).
const MIN_PT: f32 = 1.0;

/// The width of a ring, in millimetres, for which the theme's sizes and the widths of lines are given: about that of a fan of seven generations on an A4 sheet.
pub const SHEET_UNIT: f32 = 20.0;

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

/// The look of a fan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FanStyle {
    /// A colour for each grandparent's line, lighter outwards.
    #[default]
    Lignees,
    /// Tans and sepia ink, a double rule around the fan, dashed places for the missing ancestors.
    Parchemin,
    /// A colour for each generation, from fir green to coral.
    Degrade,
    /// No fills: names in the colour of the gender, under thin arcs.
    Epure,
    /// The light tints of men and women of the application's tree; only its wheel offers it.
    Genres,
}

/// What a line of a wedge's text says, which chooses its font.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineRole {
    /// A given name, or a line that holds all the text of a person.
    Name,
    /// A surname, or a full name.
    Surname,
    Dates,
}

/// A wedge: between radii `inner` and `outer` (ring units) and angles `start` and `end`.
#[derive(Debug, Clone, PartialEq)]
pub struct Wedge {
    /// A stable id (a person's), empty for a wedge without a person.
    pub id: String,
    /// The ring: wedges of a ring share a text size.
    pub ring: usize,
    /// The place in the ring, from 0: the father of place `n` is at `2n` in the next ring, the mother at `2n + 1`.
    pub place: usize,
    pub inner: f32,
    pub outer: f32,
    pub start: f32,
    pub end: f32,
    /// Whether the wedge's shape is drawn (an empty wedge may be left out).
    pub drawn: bool,
    /// The gender of the person.
    pub accent: Accent,
    pub lines: Vec<(String, LineRole)>,
    pub flow: TextFlow,
    /// The rotation of the text about its anchor, degrees clockwise (Gramps' `rotate_text` angle).
    pub rotation: f32,
    pub light: Option<Light>,
}

/// A fan chart.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FanChart {
    pub wedges: Vec<Wedge>,
    /// The title, its lines separated by `\n`.
    pub title: Option<String>,
    pub style: FanStyle,
    /// Whether the wedges are white, their colours on their outlines only.
    pub white: bool,
    /// The fill of the wedges without a person, in place of the style's.
    pub empty: Option<Color>,
    /// The legend of the lights, when they are shown.
    pub legend: Option<Legend>,
}

/// How a wedge is painted.
#[derive(Debug, Clone, PartialEq)]
struct Paint {
    fill: Option<Color>,
    /// The outline, with its width on a sheet, and whether it is dashed.
    outline: Option<(Color, f32, bool)>,
    /// An arc along the inside of the wedge, in place of an outline.
    arc: Option<(Color, f32)>,
    name: Color,
    dates: Color,
}

const INK: Color = Color::hex(0x1d2521);
const SEPIA_INK: Color = Color::hex(0x3e2813);
const SEPIA: Color = Color::hex(0x8a6237);
/// The four lines of the grandparents: the father's father and mother, the mother's father and mother.
const LINES: [Color; 4] = [
    Color::hex(0x2f6fa3),
    Color::hex(0x277a5b),
    Color::hex(0xa8650f),
    Color::hex(0xb8476a),
];
/// How much lighter each generation is in Lignées.
const LINE_TINTS: [f32; 11] = [
    0.0, 0.0, 0.0, 0.42, 0.60, 0.72, 0.80, 0.85, 0.89, 0.92, 0.94,
];
/// The colours of Dégradé and Parchemin, from the centre outwards.
const DEGRADE: [Color; 7] = [
    Color::hex(0x0b3b45),
    Color::hex(0x0f6a62),
    Color::hex(0x3a8558),
    Color::hex(0x8fb354),
    Color::hex(0xd9c24f),
    Color::hex(0xeda744),
    Color::hex(0xe98350),
];
const PARCHEMIN: [Color; 7] = [
    Color::hex(0xc9a26b),
    Color::hex(0xdcbd8b),
    Color::hex(0xe6cda3),
    Color::hex(0xeddbb9),
    Color::hex(0xf2e4c9),
    Color::hex(0xf6ecd8),
    Color::hex(0xfaf4e6),
];

/// The colour of ring `ring` of `rings` in a scale: one colour a ring, the scale stretched when there are more rings than colours.
fn on_scale(scale: &[Color; 7], ring: usize, rings: usize) -> Color {
    let t = if rings <= scale.len() {
        ring as f32
    } else {
        ring as f32 * (scale.len() - 1) as f32 / (rings - 1) as f32
    };
    let i = (t.floor() as usize).min(scale.len() - 1);
    let next = (i + 1).min(scale.len() - 1);
    scale[i].mix(scale[next], t - i as f32)
}

/// The colour of the line a wedge belongs to: fir green for the centre person, between their parents' colours for the father and the mother, then a colour for each grandparent and all their ancestors.
fn line_color(w: &Wedge) -> Color {
    match w.ring {
        0 => Color::hex(0x26413c),
        1 => {
            let i = 2 * (w.place & 1);
            LINES[i].mix(LINES[i + 1], 0.5)
        }
        g => LINES[(w.place >> (g - 2)) & 3],
    }
}

/// White or ink, whichever reads better on `fill`, and the same a little softer where it still reads.
fn inks(fill: Color, ink: Color) -> (Color, Color) {
    let (name, soft) = if Color::WHITE.contrast(fill) > ink.contrast(fill) {
        (Color::WHITE, 0.08)
    } else {
        (ink, 0.2)
    };
    let dates = name.mix(fill, soft);
    if dates.contrast(fill) < 4.5 {
        return (name, name);
    }
    (name, dates)
}

/// The paint of a wedge.
fn paint(chart: &FanChart, w: &Wedge, rings: usize, mono: bool) -> Paint {
    let person = !w.id.is_empty();
    let plain = |outline: (Color, f32, bool)| Paint {
        fill: Some(Color::WHITE),
        outline: Some(outline),
        arc: None,
        name: INK,
        dates: INK,
    };
    let mut paint = match chart.style {
        FanStyle::Epure => {
            let color = match w.accent {
                Accent::Male => Color::hex(0x2b5d94),
                Accent::Female => Color::hex(0xa23a62),
                Accent::Unknown | Accent::Neutral => INK,
            };
            let width = (0.9 - 0.11 * w.ring as f32).max(0.25);
            Paint {
                fill: None,
                outline: None,
                arc: (w.ring > 0).then_some(if person {
                    (color, width)
                } else {
                    (Color::hex(0xd5dad6), 0.2)
                }),
                name: if w.ring == 0 { INK } else { color },
                dates: Color::hex(0x5d6670),
            }
        }
        FanStyle::Parchemin if !person => Paint {
            fill: None,
            ..plain((Color::hex(0xc9b48f), 0.18, true))
        },
        _ if !person => Paint {
            fill: Some(if chart.white {
                Color::WHITE
            } else {
                chart.empty.unwrap_or(Color::hex(0xf4f6f4))
            }),
            ..plain((
                if chart.white {
                    Color::hex(0xdfe3de)
                } else {
                    Color::WHITE
                },
                0.3,
                false,
            ))
        },
        FanStyle::Parchemin => {
            let fill = if chart.white {
                Color::WHITE
            } else {
                on_scale(&PARCHEMIN, w.ring, rings)
            };
            Paint {
                fill: Some(fill),
                name: SEPIA_INK,
                dates: SEPIA_INK.mix(fill, 0.15),
                ..plain((SEPIA, 0.28, false))
            }
        }
        FanStyle::Lignees => {
            let line = line_color(w);
            if chart.white {
                let name = line.mix(Color::BLACK, 0.25);
                Paint {
                    name,
                    dates: INK,
                    ..plain((line, 0.35, false))
                }
            } else {
                let fill = line.tint(LINE_TINTS[w.ring.min(LINE_TINTS.len() - 1)]);
                let (name, dates) = inks(fill, line.mix(Color::hex(0x101010), 0.75));
                Paint {
                    fill: Some(fill),
                    name,
                    dates,
                    ..plain((Color::WHITE, 0.6, false))
                }
            }
        }
        FanStyle::Genres => {
            let color = Color::hex(match w.accent {
                Accent::Male => 0xcfd6e4,
                Accent::Female => 0xf0d6c3,
                Accent::Unknown | Accent::Neutral => 0xdde0da,
            });
            if chart.white {
                plain((color, 0.5, false))
            } else {
                Paint {
                    fill: Some(color),
                    ..plain((Color::WHITE, 0.5, false))
                }
            }
        }
        FanStyle::Degrade => {
            let color = on_scale(&DEGRADE, w.ring, rings);
            if chart.white {
                plain((color, 0.5, false))
            } else {
                let (name, dates) = inks(color, INK);
                Paint {
                    fill: Some(color),
                    name,
                    dates,
                    ..plain((Color::WHITE, 0.5, false))
                }
            }
        }
    };
    if mono {
        let line = if person {
            Color::BLACK
        } else {
            Color::hex(0xb8b8b8)
        };
        paint.fill = paint.fill.map(|_| Color::WHITE);
        paint.outline = paint.outline.map(|(_, width, dash)| (line, width, dash));
        paint.arc = paint.arc.map(|(_, width)| (line, width));
        paint.name = Color::BLACK;
        paint.dates = Color::BLACK;
    }
    paint
}

/// The font of a line and its size beside the ring's.
fn font_of(style: FanStyle, role: LineRole) -> (FontId, f32) {
    match (style, role) {
        (_, LineRole::Dates) => (FontId::InterRegular, 0.8),
        (FanStyle::Parchemin, LineRole::Name) => (FontId::InterRegular, 1.0),
        (FanStyle::Parchemin, LineRole::Surname) => (FontId::InterSemiBold, 1.0),
        (_, LineRole::Name) => (FontId::PoppinsMedium, 1.0),
        (_, LineRole::Surname) => (FontId::PoppinsSemiBold, 1.0),
    }
}

/// How much larger than on a sheet the texts and lines are drawn.
fn growth(unit: f32) -> f32 {
    (unit / SHEET_UNIT).max(1.0)
}

/// The radius of a wedge's light: a small part of the ring, less in a narrow wedge.
fn light_radius(w: &Wedge, unit: f32) -> f32 {
    let sweep = (w.end - w.start).abs().to_radians().min(PI);
    (0.065 * unit).min(0.2 * w.outer * unit * sweep)
}

/// The band along the outside of a wedge that its light takes: none without a light.
fn light_band(w: &Wedge, unit: f32) -> f32 {
    if w.light.is_some() {
        3.2 * light_radius(w, unit)
    } else {
        0.0
    }
}

/// The point at `radius` in the middle of a wedge.
fn at_radius(w: &Wedge, radius: f32) -> Point {
    let mid = ((w.start + w.end) / 2.0).to_radians();
    Point::new(radius * mid.cos(), radius * mid.sin())
}

/// Where a wedge's text is anchored: the middle of the wedge, inside its light, or the centre.
fn anchor(w: &Wedge, unit: f32) -> Point {
    let band = light_band(w, unit);
    if w.flow == TextFlow::Centre {
        return Point::new(0.0, band / 2.0);
    }
    at_radius(w, ((w.inner + w.outer) * unit - band) / 2.0)
}

/// Where a wedge's light is: in the middle of its outer edge; above the text of the centre person of a full circle.
fn light_at(w: &Wedge, unit: f32) -> Point {
    let radius = w.outer * unit - 1.7 * light_radius(w, unit);
    if w.flow == TextFlow::Centre {
        return Point::new(0.0, -radius);
    }
    at_radius(w, radius)
}

/// The words that open a surname: a name is not cut after one of them.
const PARTICLES: [&str; 9] = ["de", "du", "des", "la", "le", "les", "van", "von", "der"];

/// The lines of a wedge's text.
pub type Lines = Vec<(String, LineRole)>;

/// The most lines added to a wedge's text by cutting its long names.
const MAX_CUTS: usize = 2;

/// Whether a wedge holds `lines` at `size` points.
fn holds(w: &Wedge, lines: &Lines, style: FanStyle, size: f32, unit: f32) -> bool {
    let (inner, outer) = (w.inner * unit, w.outer * unit - light_band(w, unit));
    let sweep = (w.end - w.start).abs().to_radians().min(PI);
    let lines: Vec<(f32, f32)> = lines
        .iter()
        .map(|(line, role)| {
            let (font, share) = font_of(style, *role);
            (
                text::width(line, font, size * share),
                text::metrics(font, size * share).line_height,
            )
        })
        .collect();
    let widest = lines.iter().map(|l| l.0).fold(0.0, f32::max);
    let height: f32 = lines.iter().map(|l| l.1).sum();
    match w.flow {
        TextFlow::Centre => widest <= 1.6 * outer && height <= 1.2 * outer,
        TextFlow::Radial => {
            widest <= (outer - inner) * 0.9 && height <= inner.max(unit * 0.5) * sweep * 0.9
        }
        TextFlow::Circular => {
            // Each line is straight in a curved place: its far corners stay inside the outer arc, its near ones between the sides.
            let margin = (outer - inner) * 0.05;
            // Text turned upside down, in the lower half of a circle, has its first line towards the centre.
            let turn = w.rotation.to_radians();
            let mid = at_radius(w, 1.0);
            let outwards = turn.sin() * mid.x - turn.cos() * mid.y >= 0.0;
            let mut near = (inner + outer + height) / 2.0;
            let mut stack: Vec<_> = lines.iter().collect();
            if !outwards {
                stack.reverse();
            }
            stack.into_iter().all(|(width, line)| {
                let far = near;
                near -= line;
                let half = width / 2.0;
                half.hypot(far) <= outer - margin
                    && near >= inner + margin
                    && (sweep >= PI || half <= near * (sweep / 2.0).tan() - margin)
            })
        }
    }
}

/// The largest size, from [`MIN_PT`] to `max_pt`, at which a wedge holds `lines`.
fn fit(w: &Wedge, lines: &Lines, style: FanStyle, max_pt: f32, unit: f32) -> f32 {
    if holds(w, lines, style, max_pt, unit) {
        return max_pt;
    }
    let (mut low, mut high) = (MIN_PT, max_pt);
    for _ in 0..12 {
        let size = (low + high) / 2.0;
        if holds(w, lines, style, size, unit) {
            low = size;
        } else {
            high = size;
        }
    }
    low
}

/// `lines` with the widest one cut in two at the space nearest its middle; none when it is not a name of several words. A cut never comes before a date or a sign, nor after a particle ("DE LA FONTAINE" stays whole).
fn cut_widest(lines: &Lines, style: FanStyle) -> Option<Lines> {
    let width = |(line, role): &(String, LineRole)| {
        let (font, share) = font_of(style, *role);
        text::width(line, font, share)
    };
    let widest = (0..lines.len()).max_by(|&a, &b| width(&lines[a]).total_cmp(&width(&lines[b])))?;
    let (line, role) = &lines[widest];
    if *role == LineRole::Dates {
        return None;
    }
    let (first, second) = line
        .match_indices(' ')
        .map(|(at, _)| (&line[..at], &line[at + 1..]))
        .filter(|(first, second)| {
            let last = first.rsplit(' ').next().unwrap_or_default().to_lowercase();
            second.starts_with(char::is_alphabetic) && !PARTICLES.contains(&last.as_str())
        })
        .min_by_key(|(first, second)| first.chars().count().abs_diff(second.chars().count()))?;
    let mut cut = lines.clone();
    cut.splice(
        widest..=widest,
        [(first.to_owned(), *role), (second.to_owned(), *role)],
    );
    Some(cut)
}

/// The lines and the text size of each wedge, in the order of the wedges.
///
/// The size of a ring, at most the theme's name size (more on a poster), is one that three quarters of its wedges hold, their long names cut if need be. A wedge cuts its names only when it must to hold that size; one that cannot hold it takes the largest size it holds.
pub fn text_layouts(chart: &FanChart, theme: &Theme, unit: f32) -> Vec<(Lines, f32)> {
    let max_pt = theme.typography.name.1 * growth(unit);
    // For each wedge, its text with no cut, then one, then two, each with the size it fits at.
    let choices: Vec<Vec<(Lines, f32)>> = chart
        .wedges
        .iter()
        .map(|w| {
            std::iter::successors(Some(w.lines.clone()), |lines| {
                cut_widest(lines, chart.style)
            })
            .take(MAX_CUTS + 1)
            .map(|lines| {
                let size = fit(w, &lines, chart.style, max_pt, unit);
                (lines, size)
            })
            .collect()
        })
        .collect();
    let mut fits = vec![Vec::new(); rings(chart)];
    for (w, choices) in chart.wedges.iter().zip(&choices) {
        if !w.lines.is_empty() {
            fits[w.ring].push(choices.iter().map(|c| c.1).fold(MIN_PT, f32::max));
        }
    }
    let sizes: Vec<f32> = fits
        .into_iter()
        .map(|mut fits| {
            fits.sort_by(f32::total_cmp);
            fits.get(fits.len() / 4).copied().unwrap_or(max_pt)
        })
        .collect();
    chart
        .wedges
        .iter()
        .zip(choices)
        .map(|(w, choices)| {
            let ring = sizes[w.ring];
            let mut best = (Vec::new(), 0.0);
            for (lines, size) in choices {
                if size >= ring {
                    return (lines, ring);
                }
                if size > best.1 {
                    best = (lines, size);
                }
            }
            best
        })
        .collect()
}

fn rings(chart: &FanChart) -> usize {
    chart.wedges.iter().map(|w| w.ring + 1).max().unwrap_or(0)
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

/// The arc of `radius` from angle `start` to `end`, in degrees.
fn arc_path(radius: f32, start: f32, end: f32) -> Path {
    let mut p = Path::new();
    p.arc(
        Point::new(0.0, 0.0),
        radius,
        start.to_radians(),
        end.to_radians(),
    );
    p
}

/// Draw the chart, `unit` millimetres to a ring unit, on a scene of its size.
pub fn render(chart: &FanChart, theme: &Theme, unit: f32) -> Scene {
    let mut scene = draw(chart, theme, unit);
    scene.fit_to_content(2.0);
    scene
}

/// [`render`] with the centre of the fan left at the origin, for a caller that places the scene itself.
pub fn draw(chart: &FanChart, theme: &Theme, unit: f32) -> Scene {
    let mut scene = Scene::new(0.0, 0.0);
    let layouts = text_layouts(chart, theme, unit);
    let rings = rings(chart);
    let scale = (unit / SHEET_UNIT).max(0.4);
    let grown = growth(unit);
    // The wedges without a person first, so that their outlines never cover a person's.
    let mut drawn: Vec<&Wedge> = chart.wedges.iter().filter(|w| w.drawn).collect();
    drawn.sort_by_key(|w| !w.id.is_empty());
    for w in &drawn {
        let paint = paint(chart, w, rings, theme.mono);
        if paint.fill.is_some() || paint.outline.is_some() {
            scene.push(Item::Path {
                path: wedge_path(w, unit),
                fill: paint.fill.map(Fill::solid),
                stroke: paint.outline.map(|(color, width, dashed)| {
                    if dashed {
                        Stroke::dashed(color, width * scale, &[scale, scale])
                    } else {
                        Stroke::solid(color, width * scale)
                    }
                }),
            });
        }
        if let Some((color, width)) = paint.arc {
            let gap = (w.end - w.start) * 0.05;
            scene.push(Item::stroke(
                arc_path(w.inner * unit, w.start + gap, w.end - gap),
                Stroke::solid(color, width * scale),
            ));
        }
    }
    let radius = drawn.iter().map(|w| w.outer).fold(0.0, f32::max) * unit;
    let start = drawn.iter().map(|w| w.start).fold(f32::MAX, f32::min);
    let end = drawn.iter().map(|w| w.end).fold(f32::MIN, f32::max);
    if chart.style == FanStyle::Parchemin && radius > 0.0 {
        let color = if theme.mono { Color::BLACK } else { SEPIA };
        for (gap, width) in [(1.6, 0.25), (3.0, 0.8)] {
            scene.push(Item::stroke(
                arc_path(radius + gap * scale, start, end),
                Stroke::solid(color, width * scale),
            ));
        }
    }
    for (w, (lines, size)) in chart.wedges.iter().zip(&layouts) {
        if lines.is_empty() {
            continue;
        }
        let paint = paint(chart, w, rings, theme.mono);
        let at = anchor(w, unit);
        let lines: Vec<_> = lines
            .iter()
            .map(|(line, role)| {
                let (font, share) = font_of(chart.style, *role);
                let size = size * share;
                (line, *role, font, size, text::metrics(font, size))
            })
            .collect();
        let mut top = at.y - lines.iter().map(|l| l.4.line_height).sum::<f32>() / 2.0;
        let mut items = Vec::new();
        for (line, role, font, size, m) in lines {
            items.push(Item::Text(TextRun::at(
                Point::new(at.x, top + m.ascent),
                text::shape(line, font, size),
                if role == LineRole::Dates {
                    paint.dates
                } else {
                    paint.name
                },
                Align::Center,
            )));
            top += m.line_height;
        }
        scene.push(Item::Group {
            id: (!w.id.is_empty()).then(|| w.id.clone()),
            rotate: (w.rotation != 0.0).then_some((w.rotation, at)),
            items,
        });
    }
    let mut lights = Vec::new();
    for w in &chart.wedges {
        if let Some(which) = w.light {
            light(
                &mut lights,
                which,
                light_at(w, unit),
                light_radius(w, unit),
                theme.mono,
            );
        }
    }
    for item in lights {
        scene.push(item);
    }
    // The room of the fan itself: the title and the legend are fitted to its width.
    let fan = scene
        .content_bounds()
        .unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0));
    let x = fan.center().x;
    if let Some(title) = &chart.title {
        let (font, size) = theme.typography.title;
        let lines: Vec<&str> = title.split('\n').collect();
        let size = lines.iter().fold(size * grown, |size, line| {
            text::fit_size(line, font, size, MIN_PT, fan.width.max(1.0))
        });
        let m = text::metrics(font, size);
        let top = fan.y - 0.3 * unit.min(SHEET_UNIT * grown) - lines.len() as f32 * m.line_height;
        for (i, line) in lines.iter().enumerate() {
            scene.push(Item::Text(TextRun::at(
                Point::new(x, top + i as f32 * m.line_height + m.ascent),
                text::shape(line, font, size),
                theme.palette.text,
                Align::Center,
            )));
        }
    }
    if let Some(words) = &chart.legend {
        let size = 9.0 * grown;
        let height = text::metrics(FontId::InterRegular, size).line_height;
        // A fan that goes below its centre without closing leaves an empty corner there, wide enough at the bottom.
        let notch = end - start < 360.0 && start < 180.0 && end > 360.0;
        let top = if notch && fan.bottom() - height > 0.35 * unit {
            fan.bottom() - height
        } else {
            fan.bottom() + 0.25 * unit.min(SHEET_UNIT * grown)
        };
        let max_width = if notch {
            fan.width * 0.6
        } else {
            fan.width.max(1.0)
        };
        for item in legend(words, theme, x, top, max_width, size) {
            scene.push(item);
        }
    }
    scene
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wedge(ring: usize, inner: f32, outer: f32, start: f32, end: f32, flow: TextFlow) -> Wedge {
        Wedge {
            id: "I0001".into(),
            ring,
            place: 0,
            inner,
            outer,
            start,
            end,
            drawn: true,
            accent: Accent::Male,
            lines: vec![
                ("Lewis Anderson".into(), LineRole::Name),
                ("Garner von Zieliński".into(), LineRole::Surname),
                ("1855 - 1911".into(), LineRole::Dates),
            ],
            flow,
            rotation: 0.0,
            light: None,
        }
    }

    /// Three rings of a half fan, every wedge with a person.
    fn fan(style: FanStyle) -> FanChart {
        let mut wedges = Vec::new();
        for ring in 0..3usize {
            let n = 1 << ring;
            for place in 0..n {
                let step = 180.0 / n as f32;
                let start = 180.0 + place as f32 * step;
                let r = ring as f32;
                let mut w = wedge(ring, r, r + 1.0, start, start + step, TextFlow::Circular);
                w.place = place;
                if place % 2 == 1 {
                    w.accent = Accent::Female;
                }
                wedges.push(w);
            }
        }
        FanChart {
            wedges,
            style,
            ..FanChart::default()
        }
    }

    const STYLES: [FanStyle; 5] = [
        FanStyle::Lignees,
        FanStyle::Parchemin,
        FanStyle::Degrade,
        FanStyle::Epure,
        FanStyle::Genres,
    ];

    #[test]
    fn text_fits_its_wedge() {
        let theme = Theme::eventail();
        for light in [None, Some(Light::Green)] {
            let mut chart = FanChart {
                wedges: vec![
                    wedge(0, 0.0, 1.0, 180.0, 360.0, TextFlow::Circular),
                    wedge(1, 1.0, 2.0, 180.0, 270.0, TextFlow::Circular),
                    wedge(2, 3.0, 5.0, 180.0, 185.0, TextFlow::Radial),
                ],
                ..FanChart::default()
            };
            for w in &mut chart.wedges {
                w.light = light;
            }
            let unit = 20.0;
            for (w, (lines, size)) in chart.wedges.iter().zip(text_layouts(&chart, &theme, unit)) {
                assert!(size <= theme.typography.name.1, "{size}");
                assert!(size > 3.0, "{size}");
                assert!(holds(w, &lines, chart.style, size, unit));
                assert!(!holds(w, &lines, chart.style, size + 0.1, unit));
            }
        }
    }

    /// The fourth ring of the application's half wheel, with a given name for each person.
    fn great_grandparents(givens: [&str; 8]) -> FanChart {
        let mut chart = FanChart::default();
        for (place, given) in givens.into_iter().enumerate() {
            let start = 180.0 + place as f32 * 22.5;
            let mut w = wedge(0, 3.15, 4.5, start, start + 22.5, TextFlow::Radial);
            w.lines = vec![
                (given.into(), LineRole::Name),
                ("MOREAU".into(), LineRole::Surname),
                ("* 1901 - 1988".into(), LineRole::Dates),
            ];
            chart.wedges.push(w);
        }
        chart
    }

    #[test]
    fn a_long_name_does_not_shrink_its_ring() {
        let theme = Theme::eventail();
        let sizes = |givens| -> Vec<f32> {
            let chart = great_grandparents(givens);
            let layouts = text_layouts(&chart, &theme, SHEET_UNIT);
            for (w, (lines, size)) in chart.wedges.iter().zip(&layouts) {
                assert!(holds(w, lines, chart.style, *size, SHEET_UNIT));
            }
            layouts.into_iter().map(|l| l.1).collect()
        };
        let short = sizes(["Louis"; 8]);
        // Several words are cut over the lines the wedge has room for.
        let mut givens = ["Louis"; 8];
        givens[3] = "Marie-Louise Clémentine Joséphine Henriette";
        let long = sizes(givens);
        assert_eq!(long[0], short[0]);
        let w = &great_grandparents(givens).wedges[3];
        let uncut = fit(w, &w.lines, FanStyle::Lignees, short[3], SHEET_UNIT);
        assert!(long[3] > 1.5 * uncut, "{long:?}, {uncut} uncut");
        // A single word cannot be cut: only its own wedge is smaller.
        givens[3] = "Marie-Louise-Clémentine-Joséphine-Henriette";
        let long = sizes(givens);
        assert!(long[3] < short[3], "{long:?}");
        assert!((0..8).all(|i| i == 3 || long[i] == short[i]), "{long:?}");
    }

    #[test]
    fn a_name_is_cut_only_when_it_must_and_where_it_reads_well() {
        let theme = Theme::eventail();
        let chart = great_grandparents(["Louis Jean"; 8]);
        for (w, (lines, _)) in chart.wedges.iter().zip(text_layouts(&chart, &theme, 20.0)) {
            assert_eq!(lines, w.lines);
        }
        let line = |text: &str| vec![(text.to_owned(), LineRole::Name)];
        assert_eq!(cut_widest(&line("MOREAU * 1901 - 1988"), chart.style), None);
        let cut = cut_widest(&line("Louis MOREAU * 1901 - 1988"), chart.style);
        let cut: Vec<_> = cut.into_iter().flatten().map(|l| l.0).collect();
        assert_eq!(cut, ["Louis", "MOREAU * 1901 - 1988"]);
        let cut = cut_widest(&line("Anne DE LA FONTAINE"), chart.style);
        let cut: Vec<_> = cut.into_iter().flatten().map(|l| l.0).collect();
        assert_eq!(cut, ["Anne", "DE LA FONTAINE"]);
    }

    #[test]
    fn a_half_fan_is_drawn_above_its_centre() {
        let theme = Theme::eventail();
        let mut w = wedge(0, 0.0, 1.0, 180.0, 360.0, TextFlow::Circular);
        w.lines.clear();
        let chart = FanChart {
            wedges: vec![w],
            title: Some("Fan\nChart".into()),
            ..FanChart::default()
        };
        let scene = render(&chart, &theme, 50.0);
        // A half disc of radius 50, its outline and the margins; two title lines above it.
        assert!((scene.width - 105.5).abs() < 1.0, "{}", scene.width);
        let (font, size) = theme.typography.title;
        assert!(scene.height > 50.0 + 2.0 * text::metrics(font, size).line_height);
    }

    #[test]
    fn the_styles_paint_the_same_fan_differently() {
        for white in [false, true] {
            let paints: Vec<Vec<Paint>> = STYLES
                .iter()
                .map(|style| {
                    let mut chart = fan(*style);
                    chart.white = white;
                    chart
                        .wedges
                        .iter()
                        .map(|w| paint(&chart, w, 3, false))
                        .collect()
                })
                .collect();
            for a in 0..paints.len() {
                for b in 0..a {
                    // Every ring differs, not a wedge here and there.
                    for (pa, pb) in paints[a].iter().zip(&paints[b]) {
                        assert_ne!(pa, pb, "{:?} and {:?}", STYLES[a], STYLES[b]);
                    }
                }
            }
        }
    }

    #[test]
    fn a_grandparents_line_keeps_its_colour() {
        let mut w = wedge(2, 2.0, 3.0, 180.0, 225.0, TextFlow::Circular);
        for (grandparent, color) in LINES.iter().enumerate() {
            for ring in 2..11 {
                // The first and the last ancestor of that line in the ring.
                let line = 1usize << (ring - 2);
                for place in [grandparent * line, (grandparent + 1) * line - 1] {
                    (w.ring, w.place) = (ring, place);
                    assert_eq!(line_color(&w), *color, "ring {ring}, place {place}");
                }
            }
        }
    }

    #[test]
    fn names_and_dates_read_on_every_wedge() {
        for style in STYLES {
            for white in [false, true] {
                let mut chart = fan(style);
                chart.white = white;
                let mut w = chart.wedges[0].clone();
                for rings in [3, 7, 11] {
                    for ring in 0..rings {
                        for quarter in 0..4usize {
                            w.ring = ring;
                            w.place = if ring < 2 {
                                quarter & ring
                            } else {
                                quarter << (ring - 2)
                            };
                            let p = paint(&chart, &w, rings, false);
                            let fill = p.fill.unwrap_or(Color::WHITE);
                            for ink in [p.name, p.dates] {
                                assert!(
                                    ink.contrast(fill) >= 3.8,
                                    "{style:?} white {white} ring {ring} of {rings}: {}",
                                    ink.contrast(fill)
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn black_and_white_has_no_colour() {
        for style in STYLES {
            let mut chart = fan(style);
            chart.legend = Some(words());
            for (w, l) in chart
                .wedges
                .iter_mut()
                .zip([Light::Green, Light::Yellow, Light::Red].iter().cycle())
            {
                w.light = Some(*l);
            }
            let scene = render(&chart, &Theme::eventail().monochrome(), 20.0);
            let grey = |c: Color| c.r == c.g && c.g == c.b;
            fn check(items: &[Item], grey: &dyn Fn(Color) -> bool) {
                for item in items {
                    match item {
                        Item::Path { fill, stroke, .. } => {
                            assert!(fill.as_ref().is_none_or(|f| grey(f.color)));
                            assert!(stroke.as_ref().is_none_or(|s| grey(s.color)));
                        }
                        Item::Text(run) => assert!(grey(run.color)),
                        Item::Group { items, .. } => check(items, grey),
                        _ => {}
                    }
                }
            }
            check(&scene.items, &grey);
        }
    }

    fn words() -> Legend {
        Legend {
            title: "Civil status".into(),
            green: "Complete".into(),
            yellow: "Partial".into(),
            red: "Without source".into(),
        }
    }

    #[test]
    fn a_light_is_in_its_wedge_clear_of_the_text() {
        let unit = 20.0;
        for flow in [TextFlow::Circular, TextFlow::Radial] {
            for (start, end) in [(180.0, 200.0), (270.0, 271.0), (180.0, 360.0)] {
                let mut w = wedge(4, 4.0, 5.3, start, end, flow);
                w.light = Some(Light::Yellow);
                let r = light_radius(&w, unit);
                let at = light_at(&w, unit);
                let from_centre = at.x.hypot(at.y);
                assert!(from_centre + r <= w.outer * unit);
                assert!(from_centre - r >= w.outer * unit - light_band(&w, unit) - 1e-3);
                // Narrower than the wedge.
                assert!(2.0 * r < from_centre * (end - start).to_radians());
            }
        }
    }

    #[test]
    fn the_legend_names_the_three_lights() {
        let mut chart = fan(FanStyle::Lignees);
        let without = render(&chart, &Theme::eventail(), 20.0);
        chart.legend = Some(words());
        let with = render(&chart, &Theme::eventail(), 20.0);
        let texts: Vec<&str> = with
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Text(run) => Some(run.shaped.text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(
            texts,
            ["Civil status", "Complete", "Partial", "Without source"]
        );
        // Under a half fan, no wider than it.
        assert!(with.height > without.height);
        assert!((with.width - without.width).abs() < 1.0);
    }
}
