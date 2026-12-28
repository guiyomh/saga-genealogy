//! The wheel of the tree view (a Saga addition): the ancestors in rings around the person, as the "Fan Chart" report draws them, on a half or a full circle.
//!
//! The angles and the turns of the text are those of `FanChart.draw_circular` and `draw_radial` (gramps/plugins/drawreport/fanchart.py), and `saga_chart::fan` draws the wedges and their text, as it does for the report. GPUI turns no text: the wheel is an SVG picture, made again at each zoom, and a click is found by its angle and its distance to the centre.

use saga_model::person::Gender;
use std::sync::Arc;

use saga_chart::fan::{self, FanChart, FanStyle, LineRole, TextFlow, Wedge};
use saga_chart::page::{Layer, Page, Transform};
use saga_chart::scene::Color;
use saga_chart::style::{Accent, Theme};
use saga_chart::svg::{self, SvgOptions};

use super::layout::Slot;
use crate::tree::pedigree::{Pedigree, PedigreeBox};
use crate::tree::tree_settings::{TreeSettings, WheelColors};

/// The width of an inner ring at zoom 1, in pixels: [`fan::SHEET_UNIT`] millimetres of an SVG picture.
pub const RING: f32 = fan::SHEET_UNIT * 96. / 25.4;
/// The room left around the wheel in its picture, in millimetres.
const PICTURE_MARGIN: f32 = 2.;

/// The wheel of a pedigree.
#[derive(Debug, Clone, PartialEq)]
pub struct Wheel {
    chart: FanChart,
    /// The slot of the pedigree of each wedge.
    slots: Vec<usize>,
    full: bool,
    /// The radius of the last ring drawn, in pixels at zoom 1.
    radius: f32,
}

/// The radii of the rings in ring units: the outer rings, whose text is along the radius, are wider.
fn ring_edges(generations: usize, circular: usize) -> Vec<f32> {
    let mut edges = vec![0.];
    for generation in 0..generations {
        let width = match generation {
            0 => 1.15,
            g if g < circular => 1.,
            g if g < 6 => 1.35,
            _ => 1.6,
        };
        edges.push(edges[generation] + width);
    }
    edges
}

/// What a wedge says: the given name, the surname and the years on three lines, on two then on one in the narrow wedges of the last generations.
fn lines_of(item: &PedigreeBox, generation: usize) -> Vec<(String, LineRole)> {
    let name = format!("{} {}", item.given, item.surname).trim().to_owned();
    let years = item.card.years.clone();
    let lines = match generation {
        0..=5 => vec![
            (item.given.clone(), LineRole::Name),
            (item.surname.clone(), LineRole::Surname),
            (years, LineRole::Dates),
        ],
        6 => vec![(name, LineRole::Surname), (years, LineRole::Dates)],
        _ => vec![(format!("{name} {years}"), LineRole::Name)],
    };
    lines
        .into_iter()
        .map(|(text, role)| (text.trim().to_owned(), role))
        .filter(|(text, _)| !text.is_empty())
        .collect()
}

impl Wheel {
    /// The wheel of `pedigree`, with the shape and the colours of `settings`; `unknown` says which empty slots are drawn.
    pub fn build(
        pedigree: &Pedigree,
        settings: &TreeSettings,
        unknown: impl Fn(usize) -> bool,
    ) -> Wheel {
        let full = settings.full_circle;
        // `max_angle`, `start_angle` and `max_circular` of the report.
        let (sweep, from, circular) = if full {
            (360., 90., 5)
        } else {
            (180., 180., 3)
        };
        let generations = pedigree.drawn_generations(settings.show_unknown);
        let edges = ring_edges(generations, circular);
        let (mut wedges, mut slots) = (Vec::new(), Vec::new());
        for (index, item) in pedigree
            .boxes
            .iter()
            .enumerate()
            .take((1 << generations) - 1)
        {
            if item.is_none() && !unknown(index) {
                continue;
            }
            let generation = Pedigree::generation_of(index);
            let place = index + 1 - (1 << generation);
            let step: f32 = sweep / (1 << generation) as f32;
            let start = from + place as f32 * step;
            let middle = start + step / 2.;
            let is_circular = generation < circular;
            let rotation = if is_circular {
                // "Flip text" of the report: no text upside down in the lower half.
                let below = generation > 1 && (start >= 360. || (90. ..180.).contains(&start));
                middle - 270. + if below { 180. } else { 0. }
            } else if (90. ..270.).contains(&start) {
                middle + 180.
            } else {
                middle
            };
            wedges.push(Wedge {
                id: item
                    .as_ref()
                    .map(|b| b.card.handle.clone())
                    .unwrap_or_default(),
                ring: generation,
                place,
                inner: edges[generation],
                outer: edges[generation + 1],
                start,
                end: start + step,
                drawn: true,
                accent: match item.as_ref().map(|b| b.card.gender) {
                    Some(Gender::Male) => Accent::Male,
                    Some(Gender::Female) => Accent::Female,
                    _ => Accent::Unknown,
                },
                lines: item
                    .as_ref()
                    .map(|b| lines_of(b, generation))
                    .unwrap_or_default(),
                flow: match (is_circular, generation) {
                    (true, 0) if full => TextFlow::Centre,
                    (true, _) => TextFlow::Circular,
                    (false, _) => TextFlow::Radial,
                },
                rotation: if generation == 0 { 0. } else { rotation },
                light: None,
            });
            slots.push(index);
        }
        let radius = wedges.iter().map(|w| w.outer).fold(0., f32::max) * RING;
        Wheel {
            chart: FanChart {
                wedges,
                style: match settings.colors {
                    WheelColors::Lines => FanStyle::Lignees,
                    WheelColors::Generations => FanStyle::Degrade,
                    WheelColors::Genders => FanStyle::Genres,
                },
                empty: Some(Color::hex(0xe9ece7)),
                ..FanChart::default()
            },
            slots,
            full,
            radius,
        }
    }

    /// Where the wheel is on the surface at zoom 1, its centre at the origin.
    pub fn bounds(&self) -> Slot {
        let r = self.radius;
        Slot {
            x: -r,
            y: -r,
            w: 2. * r,
            h: if self.full { 2. * r } else { r },
        }
    }

    /// Where [`Wheel::svg`]'s picture is on the surface at zoom 1.
    pub fn picture_bounds(&self) -> Slot {
        self.bounds().inflate(PICTURE_MARGIN * 96. / 25.4)
    }

    /// The picture of the wheel. Its text is outlines: it needs no font.
    pub fn svg(&self) -> String {
        let scene = fan::draw(&self.chart, &Theme::eventail(), fan::SHEET_UNIT);
        let place = self.picture_bounds();
        let mm = |pixels: f32| pixels * 25.4 / 96.;
        let page = Page {
            width: mm(place.w),
            height: mm(place.h),
            layers: vec![Layer {
                transform: Transform {
                    scale: 1.,
                    tx: mm(-place.x),
                    ty: mm(-place.y),
                },
                clip: None,
                items: Arc::new(scene.items),
            }],
        };
        svg::write(
            &page,
            SvgOptions {
                text_as_outlines: true,
            },
        )
    }

    fn wedge(&self, index: usize) -> Option<&Wedge> {
        let at = self.slots.iter().position(|&i| i == index)?;
        self.chart.wedges.get(at)
    }

    /// The slots drawn, the empty ones included.
    pub fn slots(&self) -> &[usize] {
        &self.slots
    }

    /// The slot under a point, given from the centre in pixels at zoom 1.
    pub fn slot_at(&self, x: f32, y: f32) -> Option<usize> {
        let radius = x.hypot(y) / RING;
        let from = if self.full { 90. } else { 180. };
        let angle = from + (y.atan2(x).to_degrees() - from).rem_euclid(360.);
        self.chart
            .wedges
            .iter()
            .position(|w| (w.inner..w.outer).contains(&radius) && (w.start..w.end).contains(&angle))
            .map(|at| self.slots[at])
    }

    /// The point in the middle of a slot's wedge; the wheel's centre for the person of a full circle.
    pub fn middle_of(&self, index: usize) -> Option<(f32, f32)> {
        let w = self.wedge(index)?;
        if self.full && index == 0 {
            return Some((0., 0.));
        }
        Some(on_circle(
            (w.inner + w.outer) / 2. * RING,
            (w.start + w.end) / 2.,
        ))
    }

    /// The point `distance` pixels outside the middle of a slot's outer edge, and the angle there in degrees, clockwise from the right.
    pub fn outside_of(&self, index: usize, distance: f32) -> Option<(f32, f32, f32)> {
        let w = self.wedge(index)?;
        let angle = (w.start + w.end) / 2.;
        let (x, y) = on_circle(w.outer * RING + distance, angle);
        Some((x, y, angle.rem_euclid(360.)))
    }

    /// The outline of a slot's wedge, as the corners of a polygon close to its arcs.
    pub fn outline_of(&self, index: usize) -> Vec<(f32, f32)> {
        let Some(w) = self.wedge(index) else {
            return Vec::new();
        };
        let steps = ((w.end - w.start) / 2.).ceil().max(2.) as usize;
        let arc = |radius: f32| {
            (0..=steps)
                .map(move |i| {
                    on_circle(
                        radius * RING,
                        w.start + (w.end - w.start) * i as f32 / steps as f32,
                    )
                })
                .collect::<Vec<_>>()
        };
        let mut points = arc(w.outer);
        if w.inner > 0. {
            points.extend(arc(w.inner).into_iter().rev());
        } else if w.end - w.start < 360. {
            points.push((0., 0.));
        }
        points
    }
}

fn on_circle(radius: f32, degrees: f32) -> (f32, f32) {
    let angle = degrees.to_radians();
    (radius * angle.cos(), radius * angle.sin())
}
