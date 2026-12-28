//! The "Migrations" tab of the place list: where the branches of a person's ancestors lived, year after year, on the map of the places.
//!
//! A Saga addition (`port/notes.md`, M9), after the user's mockup of 2026-12-26; what it draws comes from `saga_calc::migrations`. The map is that of the "Map" tab (`crate::places::place_map::PlaceMap`), given a layer in place of its markers. A slider chooses the year, "Play" runs through them; "Journeys" draws each branch from one home to the next, in its colour, the line of the fathers thick and the others thin, "Density" how many events took place where. A click on a branch hides it.

mod drawing;
mod panels;

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    Context, Entity, EventEmitter, FontWeight, Subscription, Task, Window, div, prelude::*, px, rgb,
};
use gpui_component::input::InputState;
use gpui_component::slider::{SliderEvent, SliderState};
use saga_calc::migrations::{Branch, Migrations, Stop, distance};
use saga_model::baseobj::Handle;

use crate::i18n::tr;
use crate::places::migration_view::drawing::{Dot, Drawing, Route, progress, render_layer};
use crate::places::place_map::{Layer, PlaceMap};
use crate::ui::{fonts, theme};

/// The colours of the branches: fir green, blue, orange, purple.
pub const COLORS: [u32; 4] = [0x0f6a62, 0x1e5fa8, 0xb4560f, 0x6a4a9c];
/// How far the line between two places bends, a share of its length, so that the branches do not hide one another.
const BENDS: [f64; 4] = [-0.16, 0.14, -0.14, 0.12];
/// A line is drawn during the years before the branch arrives.
const TRAVEL: i64 = 15;
/// The width of the circle of a home, in pixels, the largest.
const HOME: f64 = 18.;
/// How long "Play" takes from the first year to the last.
const PLAY: Duration = Duration::from_secs(14);

/// The person whose ancestors are shown, and what the tree says of them.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Shown {
    pub person: Handle,
    pub name: String,
    pub data: Migrations,
    /// Everyone the tree has, to choose another person.
    pub people: Vec<(Handle, String)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Journeys,
    Density,
}

/// What the view asks of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MigrationEvent {
    /// Show the ancestors of this person.
    Choose(Handle),
}

pub struct MigrationView {
    shown: Shown,
    map: Entity<PlaceMap>,
    pub mode: Mode,
    year: i64,
    /// The branches hidden, by their place in `Migrations::branches`.
    hidden: HashSet<usize>,
    slider: Entity<SliderState>,
    _slider: Subscription,
    playing: Option<Task<()>>,
    /// The search for another person, when open.
    search: Option<Entity<InputState>>,
}

impl EventEmitter<MigrationEvent> for MigrationView {}

/// The first and last years of the slider: the decades around the events.
fn range(data: &Migrations) -> Option<(i64, i64)> {
    let (first, last) = data.years()?;
    let start = first.div_euclid(10) * 10;
    Some((start, (last.div_euclid(10) * 10 + 10).max(start + 10)))
}

impl MigrationView {
    pub fn new(cache: PathBuf, download: bool, cx: &mut Context<Self>) -> Self {
        let map = cx.new(|_| {
            let mut map = PlaceMap::new();
            map.cache = cache;
            map.download = download;
            map
        });
        let (slider, subscription) = Self::slider(0, 10, 10, cx);
        MigrationView {
            shown: Shown::default(),
            map,
            mode: Mode::Journeys,
            year: 0,
            hidden: HashSet::new(),
            slider,
            _slider: subscription,
            playing: None,
            search: None,
        }
    }

    fn slider(
        first: i64,
        last: i64,
        year: i64,
        cx: &mut Context<Self>,
    ) -> (Entity<SliderState>, Subscription) {
        let slider = cx.new(|_| {
            SliderState::new()
                .min(first as f32)
                .max(last as f32)
                .step(1.)
                .default_value(year as f32)
        });
        let subscription = cx.subscribe(&slider, |this, _, event: &SliderEvent, cx| {
            if let SliderEvent::Change(value) = event {
                this.playing = None;
                this.year = value.end().round() as i64;
                this.draw(cx);
            }
        });
        (slider, subscription)
    }

    /// Show these ancestors: at the last year for another person, at the same year after a change of the tree.
    pub fn show(&mut self, shown: Shown, cx: &mut Context<Self>) {
        let same = shown.person == self.shown.person;
        if same && shown == self.shown {
            return;
        }
        let points = |data: &Migrations| -> Vec<(f64, f64)> {
            data.spots.iter().map(|s| (s.lat, s.long)).collect()
        };
        let frame = !same || points(&shown.data) != points(&self.shown.data);
        self.shown = shown;
        self.playing = None;
        self.search = None;
        if !same {
            self.hidden.clear();
        }
        if let Some((first, last)) = range(&self.shown.data) {
            self.year = if same && (first..=last).contains(&self.year) {
                self.year
            } else {
                last
            };
            (self.slider, self._slider) = Self::slider(first, last, self.year, cx);
        }
        self.draw(cx);
        if frame {
            self.map.update(cx, |map, cx| map.reframe(cx));
        }
    }

    pub fn shown(&self) -> &Shown {
        &self.shown
    }

    pub fn year(&self) -> i64 {
        self.year
    }

    pub fn map(&self) -> &Entity<PlaceMap> {
        &self.map
    }

    pub fn is_playing(&self) -> bool {
        self.playing.is_some()
    }

    /// Stop "Play", as when the tab is left.
    pub fn pause(&mut self, cx: &mut Context<Self>) {
        if self.playing.take().is_some() {
            cx.notify();
        }
    }

    pub fn set_year(&mut self, year: i64, window: &mut Window, cx: &mut Context<Self>) {
        self.year = year;
        self.slider
            .update(cx, |s, cx| s.set_value(year as f32, window, cx));
        self.draw(cx);
    }

    /// Play the years, from the first one when the last is shown; or stop. Without motion (the system's setting), the years go by a quarter of a century at a time.
    pub fn toggle_play(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.playing.take().is_some() {
            cx.notify();
            return;
        }
        let Some((first, last)) = range(&self.shown.data) else {
            return;
        };
        if self.year >= last {
            self.set_year(first, window, cx);
        }
        let (step, wait) = if cx.reduce_motion() {
            (25, Duration::from_millis(1200))
        } else {
            let wait = PLAY / u32::try_from(last - first).unwrap_or(u32::MAX).max(1);
            (
                1,
                wait.clamp(Duration::from_millis(20), Duration::from_millis(90)),
            )
        };
        self.playing = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(wait).await;
                let more = this.update_in(cx, |this, window, cx| {
                    let year = (this.year + step).min(last);
                    this.set_year(year, window, cx);
                    if year == last {
                        this.playing = None;
                    }
                    year < last
                });
                if !more.unwrap_or(false) {
                    return;
                }
            }
        }));
        cx.notify();
    }

    pub fn toggle_branch(&mut self, branch: usize, cx: &mut Context<Self>) {
        if !self.hidden.remove(&branch) {
            self.hidden.insert(branch);
        }
        self.draw(cx);
    }

    pub fn set_mode(&mut self, mode: Mode, cx: &mut Context<Self>) {
        self.mode = mode;
        self.draw(cx);
    }

    /// The branches not hidden, each with its number.
    fn branches(&self) -> impl Iterator<Item = (usize, &Branch)> {
        self.shown
            .data
            .branches
            .iter()
            .enumerate()
            .filter(|(i, _)| !self.hidden.contains(i))
    }

    /// The events on the map up to the year shown, by spot; an event of two branches counts once.
    pub fn events(&self) -> BTreeMap<usize, usize> {
        let mut seen = HashSet::new();
        let mut spots = BTreeMap::new();
        for event in self.branches().flat_map(|(_, b)| &b.events) {
            if event.year <= self.year && seen.insert(&event.event) {
                *spots.entry(event.spot).or_default() += 1;
            }
        }
        spots
    }

    /// The colours of the thick lines drawn, in the order of the branches.
    pub fn main_lines(&self) -> Vec<u32> {
        let routes = self.drawing().routes;
        routes.iter().filter(|r| r.main).map(|r| r.color).collect()
    }

    fn drawing(&self) -> Drawing {
        if self.mode == Mode::Density {
            return Drawing {
                heat: self.events(),
                ..Drawing::default()
            };
        }
        let mut drawing = Drawing::default();
        let mut joined = HashMap::new();
        let spots = &self.shown.data.spots;
        for (i, branch) in self.branches() {
            let color = COLORS[i % COLORS.len()];
            let now = branch.at(self.year);
            let route = |from: &Stop, to: &Stop, part: f64, main: bool| {
                let (from, to) = (&spots[from.spot], &spots[to.spot]);
                Route {
                    from: (from.lat, from.long),
                    to: (to.lat, to.long),
                    bend: BENDS[i % BENDS.len()],
                    part,
                    color,
                    main,
                }
            };
            for m in &branch.moves {
                let part = progress(&m.from, &m.to, self.year);
                if part > 0. {
                    drawing.routes.push(route(&m.from, &m.to, part, false));
                }
                let length = distance(&spots[m.from.spot], &spots[m.to.spot]);
                for stop in [&m.from, &m.to] {
                    if stop.from <= self.year {
                        let other = drawing.others.entry(stop.spot).or_insert((color, 0.));
                        other.1 = other.1.max(length);
                    }
                }
            }
            for (s, stop) in branch.stops.iter().enumerate() {
                if let Some(before) = s.checked_sub(1).map(|b| &branch.stops[b]) {
                    let part = progress(before, stop, self.year);
                    if part > 0. {
                        // The same move the same year is that of descendants whom the branches share: one line, in the colour of the father's branch, the first.
                        let line = joined.entry((before.spot, stop.spot, stop.from));
                        match line {
                            Entry::Occupied(line) => {
                                let line: &mut Route = &mut drawing.routes[*line.get()];
                                line.part = line.part.max(part);
                            }
                            Entry::Vacant(line) => {
                                line.insert(drawing.routes.len());
                                drawing.routes.push(route(before, stop, part, true));
                            }
                        }
                    }
                }
                if stop.from <= self.year {
                    let here = now.is_some_and(|n| branch.stops[n].spot == stop.spot);
                    let home = drawing.homes.entry(stop.spot);
                    let home = home.or_insert(Dot { color, here });
                    if here && !home.here {
                        *home = Dot { color, here };
                    }
                }
            }
        }
        // The main lines are drawn over the others.
        drawing.routes.sort_by_key(|r| r.main);
        let homes = &drawing.homes;
        drawing.others.retain(|spot, _| !homes.contains_key(spot));
        drawing
    }

    /// Give the map what to draw for the year shown.
    fn draw(&mut self, cx: &mut Context<Self>) {
        let drawing = Rc::new(self.drawing());
        let spots = self.shown.data.spots.clone();
        let layer = Layer {
            points: spots.iter().map(|s| (s.lat, s.long)).collect(),
            draw: Rc::new(move |view| render_layer(&drawing, &spots, view)),
        };
        self.map.update(cx, |map, cx| map.set_layer(layer, cx));
        cx.notify();
    }
}

impl Render for MigrationView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let range = range(&self.shown.data);
        let main = match range {
            Some((first, last)) => div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .rounded(px(14.))
                        .border_1()
                        .border_color(rgb(theme::LINE))
                        .overflow_hidden()
                        .child(self.map.clone()),
                )
                .child(self.render_player(first, last, cx))
                .into_any_element(),
            None => div()
                .id("migrations-empty")
                .debug_selector(|| "migrations-empty".to_owned())
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(14.))
                .border_1()
                .border_color(rgb(theme::LINE))
                .bg(rgb(theme::PANEL))
                .p_6()
                .child(div().max_w(px(440.)).text_center().child(muted(
                    if self.shown.person.is_empty() {
                        tr("Choose a person to see where their ancestors lived.")
                    } else {
                        tr("No ancestor of this person has a dated event in a place with coordinates. The tool \"Tidy the places\" looks for the coordinates.")
                    },
                )))
                .into_any_element(),
        };
        div()
            .id("migrations")
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .gap_4()
            .px_6()
            .pb_4()
            .text_color(rgb(theme::INK))
            .child(main)
            .child(
                div()
                    .id("migrations-panel")
                    .w(px(320.))
                    .flex_none()
                    .h_full()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(self.render_person(cx))
                    .when(range.is_some(), |d| {
                        d.child(self.render_modes(cx))
                            .child(self.render_branches(cx))
                            .child(self.render_summary())
                    }),
            )
    }
}

fn card() -> gpui::Div {
    div()
        .flex_none()
        .p_4()
        .flex()
        .flex_col()
        .gap_2()
        .rounded(px(14.))
        .border_1()
        .border_color(rgb(theme::LINE))
        .bg(rgb(theme::PANEL))
}

fn title(text: String) -> gpui::Div {
    div()
        .font_family(fonts::TITLE)
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(15.))
        .child(text)
}

fn muted(text: String) -> gpui::Div {
    div()
        .text_size(px(13.))
        .text_color(rgb(theme::MUTED))
        .child(text)
}

/// A circle of a branch's colour, full or empty.
fn dot(diameter: f32, color: u32, full: bool) -> gpui::Div {
    div()
        .flex_none()
        .size(px(diameter))
        .rounded_full()
        .border(px(3.))
        .border_color(rgb(color))
        .bg(rgb(if full { color } else { theme::PANEL }))
}
