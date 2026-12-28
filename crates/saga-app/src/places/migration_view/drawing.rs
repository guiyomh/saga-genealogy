//! The map of the migrations: the routes, the dots and their names, drawn over the map.

use std::collections::BTreeMap;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{AnyElement, FontWeight, PathBuilder, SharedString, canvas, div, point, px, rgb, size};
use gpui_component::tooltip::Tooltip;
use saga_calc::migrations::Stop;

use crate::i18n::tr;
use crate::places::migration_view::{HOME, TRAVEL, dot};
use crate::places::place_map::Projection;
use crate::ui::theme;

/// A line between two homes.
pub(crate) struct Route {
    pub(crate) from: (f64, f64),
    pub(crate) to: (f64, f64),
    pub(crate) bend: f64,
    /// The share of it already drawn.
    pub(crate) part: f64,
    pub(crate) color: u32,
    /// The line of the fathers, thicker than the others.
    pub(crate) main: bool,
}

/// The share of a move already drawn in `year`: it starts `TRAVEL` years before the arrival at most.
pub(crate) fn progress(from: &Stop, to: &Stop, year: i64) -> f64 {
    if year >= to.from {
        return 1.;
    }
    let leaves = from.from.max(to.from - TRAVEL);
    (year - leaves).max(0) as f64 / (to.from - leaves).max(1) as f64
}

/// A home drawn as a circle. Branches that share it share one, in the colour of the first of them: the father's, since his branches come before the mother's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Dot {
    pub(crate) color: u32,
    /// A branch lives there in the year shown; otherwise it left.
    pub(crate) here: bool,
}

/// What the layer draws, in degrees.
#[derive(Default)]
pub(crate) struct Drawing {
    pub(crate) routes: Vec<Route>,
    /// By spot.
    pub(crate) homes: BTreeMap<usize, Dot>,
    /// By spot, the homes of the other lines only: their colour, and how far the longest move from or to them goes, in kilometres.
    pub(crate) others: BTreeMap<usize, (u32, f64)>,
    /// By spot, how many events.
    pub(crate) heat: BTreeMap<usize, usize>,
}

/// The points of the line from `a` to `b`, bent to one side, up to `part` of it.
fn curve(a: (f64, f64), b: (f64, f64), bend: f64, part: f64) -> Vec<(f64, f64)> {
    let middle = (
        (a.0 + b.0) / 2. - (b.1 - a.1) * bend,
        (a.1 + b.1) / 2. + (b.0 - a.0) * bend,
    );
    let steps = 24;
    (0..=steps)
        .map(|i| {
            let t = part * f64::from(i) / f64::from(steps);
            let mix =
                |a: f64, m: f64, b: f64| (1. - t).powi(2) * a + 2. * t * (1. - t) * m + t * t * b;
            (mix(a.0, middle.0, b.0), mix(a.1, middle.1, b.1))
        })
        .collect()
}

/// The radius of a spot of the density, in pixels: its area grows with the events, within what stays readable.
fn heat_radius(events: usize) -> f64 {
    (18. + 9. * (events as f64).sqrt()).min(110.)
}

/// Where a label can go around its place, past its circle: under, above, to the right, to the left, then in the corners; the first that covers no other label and stays on the map.
fn label_place(
    taken: &[[f64; 4]],
    at: (f64, f64),
    width: f64,
    view: &Projection,
) -> Option<[f64; 4]> {
    const HEIGHT: f64 = 20.;
    let (left, right) = (at.0 - HOME / 2. - 3. - width, at.0 + HOME / 2. + 3.);
    let (above, under) = (at.1 - HOME / 2. - 3. - HEIGHT, at.1 + HOME / 2. + 3.);
    [
        (at.0 - width / 2., under),
        (at.0 - width / 2., above),
        (right, at.1 - HEIGHT / 2.),
        (left, at.1 - HEIGHT / 2.),
        (at.0, under),
        (at.0, above),
        (at.0 - width, under),
        (at.0 - width, above),
    ]
    .into_iter()
    .map(|(x, y)| [x, y, x + width, y + HEIGHT])
    .find(|b| {
        b[0] >= 0.
            && b[1] >= 0.
            && b[2] <= view.width
            && b[3] <= view.height
            && !taken
                .iter()
                .any(|t| b[0] < t[2] && t[0] < b[2] && b[1] < t[3] && t[1] < b[3])
    })
}

/// The lines, circles and names over the map.
pub(crate) fn render_layer(
    drawing: &Rc<Drawing>,
    spots: &[saga_calc::migrations::Spot],
    view: &Projection,
) -> AnyElement {
    let at = |spot: usize| view.point(spots[spot].lat, spots[spot].long);
    let lines = drawing
        .routes
        .iter()
        .map(|r| {
            let (a, b) = (view.point(r.from.0, r.from.1), view.point(r.to.0, r.to.1));
            (curve(a, b, r.bend, r.part), r.color, r.main)
        })
        .collect::<Vec<_>>();
    let heat: Vec<((f64, f64), f64)> = drawing
        .heat
        .iter()
        .map(|(&spot, &events)| (at(spot), heat_radius(events)))
        .collect();

    // The names: the homes of the year first, then those left, then the other lines from the longest move to the shortest; or the places with the most events.
    let mut named: Vec<(usize, u8, usize)> = drawing
        .homes
        .iter()
        .map(|(&spot, home)| (spot, u8::from(!home.here), 1))
        .chain(
            drawing
                .others
                .iter()
                .map(|(&spot, &(_, length))| (spot, 2, length as usize)),
        )
        .chain(
            drawing
                .heat
                .iter()
                .map(|(&spot, &events)| (spot, 0, events)),
        )
        .collect();
    named.sort_by_key(|&(spot, rank, weight)| (rank, std::cmp::Reverse(weight), spot));
    let mut taken: Vec<[f64; 4]> = drawing
        .homes
        .iter()
        .map(|(&spot, _)| {
            let ((x, y), half) = (at(spot), HOME / 2.);
            [x - half, y - half, x + half, y + half]
        })
        .collect();
    let mut labels = Vec::new();
    for (spot, rank, _) in named {
        let name = &spots[spot].name;
        let width = name.chars().count() as f64 * 7.2 + 12.;
        if let Some(place) = label_place(&taken, at(spot), width, view) {
            taken.push(place);
            labels.push((name.clone(), place, rank == 0));
        }
    }

    div()
        .absolute()
        .inset_0()
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let origin = bounds.origin;
                    let to = |(x, y): (f64, f64)| origin + point(px(x as f32), px(y as f32));
                    for &(centre, radius) in &heat {
                        // GPUI has no radial gradient: rings one over the other, amber outside, orange red inside.
                        const RINGS: usize = 24;
                        for ring in 0..RINGS {
                            let share = 1. - ring as f64 / RINGS as f64;
                            let r = px((radius * share) as f32);
                            let mut color = gpui::Rgba {
                                r: 0.76 + 0.15 * share as f32,
                                g: 0.25 + 0.42 * share as f32,
                                b: 0.05 + 0.2 * share as f32,
                                a: 0.,
                            };
                            color.a = 0.055;
                            window.paint_quad(gpui::quad(
                                gpui::Bounds::new(to(centre) - point(r, r), size(r * 2., r * 2.)),
                                r,
                                color,
                                px(0.),
                                gpui::transparent_black(),
                                gpui::BorderStyle::default(),
                            ));
                        }
                    }
                    for (line, color, main) in &lines {
                        // A white edge keeps the line apart from the roads of the map.
                        let width = if *main { 4. } else { 2.5 };
                        for (width, color) in [
                            (width + if *main { 3. } else { 1.5 }, 0xffffff),
                            (width, *color),
                        ] {
                            let mut path = PathBuilder::stroke(px(width));
                            path.move_to(to(line[0]));
                            for &p in &line[1..] {
                                path.line_to(to(p));
                            }
                            if let Ok(path) = path.build() {
                                window.paint_path(path, rgb(color));
                            }
                        }
                    }
                },
            )
            .absolute()
            .size_full(),
        )
        .children(drawing.others.iter().map(|(&spot, &(color, _))| {
            let (x, y) = at(spot);
            let name = spots[spot].name.clone();
            div()
                .id(SharedString::from(format!("migrations-other-{spot}")))
                .absolute()
                .left(px(x as f32 - 4.))
                .top(px(y as f32 - 4.))
                .size(px(8.))
                .rounded_full()
                .border_1()
                .border_color(rgb(theme::PANEL))
                .bg(rgb(color))
                .tooltip(move |window, cx| Tooltip::new(name.clone()).build(window, cx))
        }))
        .children(drawing.homes.iter().map(|(&spot, home)| {
            let (x, y) = at(spot);
            let name = spots[spot].name.clone();
            div()
                .id(SharedString::from(format!("migrations-home-{spot}")))
                .absolute()
                .left(px((x - HOME / 2.) as f32))
                .top(px((y - HOME / 2.) as f32))
                .size(px(HOME as f32))
                .flex()
                .items_center()
                .justify_center()
                .child(dot(
                    if home.here { HOME as f32 } else { 14. },
                    home.color,
                    home.here,
                ))
                .tooltip(move |window, cx| Tooltip::new(name.clone()).build(window, cx))
        }))
        .children(drawing.heat.iter().map(|(&spot, &events)| {
            let (x, y) = at(spot);
            let tip = format!(
                "{} · {}",
                spots[spot].name,
                if events == 1 {
                    tr("1 event")
                } else {
                    tr("%d events").replace("%d", &events.to_string())
                }
            );
            div()
                .id(SharedString::from(format!("migrations-heat-{spot}")))
                .absolute()
                .left(px(x as f32 - 7.))
                .top(px(y as f32 - 7.))
                .size(px(14.))
                .flex()
                .items_center()
                .justify_center()
                .child(div().size(px(7.)).rounded_full().bg(rgb(0x7a2a08)))
                .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
        }))
        .children(labels.into_iter().map(|(name, place, here)| {
            div()
                .absolute()
                .left(px(place[0] as f32))
                .top(px(place[1] as f32))
                .w(px((place[2] - place[0]) as f32))
                .flex()
                .justify_center()
                .child(
                    div()
                        .px_1()
                        .rounded(px(5.))
                        .bg(gpui::rgba(0xffffffd9))
                        .text_size(px(12.))
                        .line_height(px(18.))
                        .whitespace_nowrap()
                        .text_color(rgb(theme::INK))
                        .when(here, |d| d.font_weight(FontWeight::SEMIBOLD))
                        .child(name),
                )
        }))
        .into_any_element()
}
