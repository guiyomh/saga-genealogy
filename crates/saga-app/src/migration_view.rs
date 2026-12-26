//! The "Migrations" tab of the place list: where the branches of a person's ancestors lived, year after year, on the map of the places.
//!
//! A Saga addition (`port/notes.md`, M9), after the user's mockup of 2026-12-26; what it draws comes from `saga_calc::migrations`. The map is that of the "Map" tab (`crate::place_map::PlaceMap`), given a layer in place of its markers. A slider chooses the year, "Play" runs through them; "Journeys" draws each branch from one home to the next, in its colour, the line of the fathers thick and the others thin, "Density" how many events took place where. A click on a branch hides it.

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, Context, Entity, EventEmitter, FontWeight, PathBuilder, Role, SharedString,
    Subscription, Task, Window, canvas, div, point, prelude::*, px, rgb, size,
};
use gpui_component::input::{Input, InputState};
use gpui_component::slider::{Slider, SliderEvent, SliderState};
use gpui_component::tooltip::Tooltip;
use saga_calc::migrations::{Branch, Migrations, Stop, distance};
use saga_model::baseobj::Handle;

use crate::i18n::tr;
use crate::place_map::{Layer, PlaceMap, Projection};
use crate::{editor, fonts, theme};

/// The colours of the branches: fir green, blue, orange, purple.
const COLORS: [u32; 4] = [0x0f6a62, 0x1e5fa8, 0xb4560f, 0x6a4a9c];
/// How far the line between two places bends, a share of its length, so that the branches do not hide one another.
const BENDS: [f64; 4] = [-0.16, 0.14, -0.14, 0.12];
/// The line that several branches follow together, once they have met.
const JOINED: u32 = theme::INK;
/// A line is drawn during the years before the branch arrives.
const TRAVEL: i64 = 15;
/// The width of the circle of a home that several branches share, in pixels, the largest.
const HOME: f64 = 24.;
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

/// A line between two homes.
struct Route {
    from: (f64, f64),
    to: (f64, f64),
    bend: f64,
    /// The share of it already drawn.
    part: f64,
    color: u32,
    /// The line of the fathers, thicker than the others.
    main: bool,
}

/// The share of a move already drawn in `year`: it starts `TRAVEL` years before the arrival at most.
fn progress(from: &Stop, to: &Stop, year: i64) -> f64 {
    if year >= to.from {
        return 1.;
    }
    let leaves = from.from.max(to.from - TRAVEL);
    (year - leaves).max(0) as f64 / (to.from - leaves).max(1) as f64
}

/// A branch at one of its homes; those that share it share one circle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Dot {
    color: u32,
    /// The branch lives there in the year shown; otherwise it left.
    here: bool,
}

/// What the layer draws, in degrees.
#[derive(Default)]
struct Drawing {
    routes: Vec<Route>,
    /// By spot, the branches that have it for a home.
    homes: BTreeMap<usize, Vec<Dot>>,
    /// By spot, the homes of the other lines only: their colour, and how far the longest move from or to them goes, in kilometres.
    others: BTreeMap<usize, (u32, f64)>,
    /// By spot, how many events.
    heat: BTreeMap<usize, usize>,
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

    /// The thick lines drawn, each with whether several branches share it.
    pub fn main_lines(&self) -> Vec<bool> {
        let routes = self.drawing().routes;
        let main = routes.iter().filter(|r| r.main);
        main.map(|r| r.color == JOINED).collect()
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
                        // The same move the same year is that of descendants whom the branches share.
                        let line = joined.entry((before.spot, stop.spot, stop.from));
                        match line {
                            Entry::Occupied(line) => {
                                let line: &mut Route = &mut drawing.routes[*line.get()];
                                line.part = line.part.max(part);
                                line.color = JOINED;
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
                    let dots = drawing.homes.entry(stop.spot).or_default();
                    if !dots.iter().any(|d| d.color == color) {
                        dots.push(Dot { color, here });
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

    fn open_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.search.take().is_none() {
            let input = editor::text_input(window, cx, "", tr("Name or ID"));
            input.update(cx, |state, cx| state.focus(window, cx));
            self.search = Some(input);
        }
        cx.notify();
    }

    fn render_person(&self, cx: &mut Context<Self>) -> AnyElement {
        let found: Vec<(Handle, String)> = self
            .search
            .as_ref()
            .map(|input| {
                editor::matches(&self.shown.people, input.read(cx).value().as_ref(), 8)
                    .into_iter()
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        card()
            .child(title(tr("Ancestors of")))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(if self.shown.name.is_empty() {
                                tr("No one chosen")
                            } else {
                                self.shown.name.clone()
                            }),
                    )
                    .child(
                        editor::button("migrations-person", tr("Change…"), false)
                            .flex_none()
                            .on_click(
                                cx.listener(|this, _, window, cx| this.open_search(window, cx)),
                            ),
                    ),
            )
            .children(self.search.as_ref().map(Input::new))
            .children(found.into_iter().enumerate().map(|(i, (handle, name))| {
                div()
                    .id(("migrations-match", i))
                    .debug_selector(move || format!("migrations-match-{i}"))
                    .role(Role::ListBoxOption)
                    .aria_label(name.clone())
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .text_size(px(13.))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(MigrationEvent::Choose(handle.clone()))
                    }))
                    .child(name)
            }))
            .into_any_element()
    }

    fn render_modes(&self, cx: &mut Context<Self>) -> AnyElement {
        let mode = |id: &'static str, label: String, mode: Mode| {
            let on = self.mode == mode;
            editor::button(id, label, false)
                .flex_1()
                .text_center()
                .font_weight(FontWeight::SEMIBOLD)
                .when(on, |d| {
                    d.border_color(rgb(theme::ACCENT))
                        .bg(rgb(theme::ACCENT_TINT))
                        .text_color(rgb(theme::ACCENT))
                })
                .on_click(cx.listener(move |this, _, _, cx| this.set_mode(mode, cx)))
        };
        card()
            .child(title(tr("Display")))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(mode("migrations-journeys", tr("Journeys"), Mode::Journeys))
                    .child(mode("migrations-density", tr("Density"), Mode::Density)),
            )
            .child(muted(match self.mode {
                Mode::Journeys => tr(
                    "The thick line follows a branch from one home to the next, from father to father, down to the person. The thin lines are the moves of its other ancestors. Once branches have met, a single dark line and a circle of their colours stand for them all.",
                ),
                Mode::Density => tr(
                    "The larger the spot, the more events of the ancestors took place there: births, marriages, deaths.",
                ),
            }))
            .into_any_element()
    }

    fn render_branches(&self, cx: &mut Context<Self>) -> AnyElement {
        let branches = &self.shown.data.branches;
        let mut names: HashMap<&str, usize> = HashMap::new();
        for branch in branches {
            *names.entry(&branch.surname).or_default() += 1;
        }
        card()
            .child(title(
                tr("The branches in %d").replace("%d", &self.year.to_string()),
            ))
            .child(muted(tr(
                "One branch per grandparent. Click one to hide it.",
            )))
            .children(branches.iter().enumerate().map(|(i, branch)| {
                let on = !self.hidden.contains(&i);
                let color = COLORS[i % COLORS.len()];
                // Two branches of the same surname are told apart by their grandparent.
                let name = if branch.surname.is_empty() || names[branch.surname.as_str()] > 1 {
                    branch.name.clone()
                } else {
                    tr("%s branch").replace("%s", &branch.surname)
                };
                let place =
                    |stop: usize| self.shown.data.spots[branch.stops[stop].spot].name.clone();
                let home = if !on {
                    tr("Hidden")
                } else if let Some(stop) = branch.at(self.year) {
                    tr("%s, since %d")
                        .replace("%d", &branch.stops[stop].from.to_string())
                        .replace("%s", &place(stop))
                } else if let Some(first) = branch.stops.first() {
                    tr("No trace before %d").replace("%d", &first.from.to_string())
                } else {
                    tr("No dated event in a place of the map")
                };
                div()
                    .id(("migrations-branch", i))
                    .debug_selector(move || format!("migrations-branch-{i}"))
                    .role(Role::CheckBox)
                    .aria_label(format!("{name}, {home}"))
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_3()
                    .py_1()
                    .rounded(px(10.))
                    .border_1()
                    .border_color(rgb(theme::LINE))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .when(!on, |d| d.opacity(0.55))
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_branch(i, cx)))
                    .child(dot(16., color, on))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(name),
                            )
                            .child(muted(home)),
                    )
            }))
            .into_any_element()
    }

    fn render_summary(&self) -> AnyElement {
        let year = self.year.to_string();
        let mut text = match self.events().values().sum::<usize>() {
            1 => tr("1 event of the ancestors on the map up to %d.").replace("%d", &year),
            count => tr("%s events of the ancestors on the map up to %d.")
                .replace("%d", &year)
                .replace("%s", &count.to_string()),
        };
        if self.mode == Mode::Journeys {
            text.push(' ');
            text.push_str(&tr(
                "A full circle marks where the branch lives that year, an empty circle a place it has left.",
            ));
        }
        let left_out = self
            .branches()
            .flat_map(|(_, b)| &b.left_out)
            .collect::<HashSet<_>>()
            .len();
        div()
            .flex_none()
            .p_4()
            .rounded(px(14.))
            .bg(rgb(theme::ACCENT_TINT))
            .flex()
            .flex_col()
            .gap_2()
            .text_size(px(13.))
            .child(text)
            .when(left_out > 0, |d| {
                d.child(
                    tr("Not on the map, for want of a date or of coordinates: %d. The tool \"Tidy the places\" looks for the coordinates.")
                        .replace("%d", &left_out.to_string()),
                )
            })
            .into_any_element()
    }

    fn render_player(&self, first: i64, last: i64, cx: &mut Context<Self>) -> AnyElement {
        let label = if self.is_playing() {
            tr("Pause")
        } else {
            tr("Play")
        };
        let ticks = 6;
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap_4()
            .px_4()
            .py_3()
            .rounded(px(14.))
            .border_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(theme::PANEL))
            .child(
                editor::button("migrations-play", label, true)
                    .min_w(px(100.))
                    .text_center()
                    .font_weight(FontWeight::SEMIBOLD)
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_play(window, cx))),
            )
            .child(
                div()
                    .w(px(76.))
                    .flex_none()
                    .font_family(fonts::TITLE)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(28.))
                    .child(self.year.to_string()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        Slider::new(&self.slider)
                            .accessibility_label(tr("Year shown"))
                            .bg(rgb(theme::ACCENT))
                            .text_color(rgb(theme::PANEL)),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .text_size(px(12.))
                            .text_color(rgb(theme::MUTED))
                            .children((0..=ticks).map(|i| {
                                let year = first + ((last - first) * i + ticks / 2) / ticks;
                                year.to_string()
                            })),
                    ),
            )
            .into_any_element()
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

/// The circle of a home: full in the colours of the branches that live there, else empty in those of the branches that left.
fn home(dots: &[Dot]) -> AnyElement {
    let here = dots.iter().any(|d| d.here);
    let colors: Vec<u32> = dots
        .iter()
        .filter(|d| d.here == here)
        .map(|d| d.color)
        .collect();
    let diameter = match (here, colors.len()) {
        (true, 1) => 18.,
        (true, _) => HOME as f32,
        (false, _) => 14.,
    };
    if let [color] = colors[..] {
        return dot(diameter, color, here).into_any_element();
    }
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (centre, radius) = (bounds.center(), diameter / 2.);
            let sector = std::f32::consts::TAU / colors.len() as f32;
            for (i, &color) in colors.iter().enumerate() {
                let mut path = PathBuilder::fill();
                path.move_to(centre);
                const STEPS: usize = 24;
                for step in 0..=STEPS {
                    // From the left, so that two branches are one above the other.
                    let angle =
                        sector * (i as f32 + step as f32 / STEPS as f32) - std::f32::consts::PI;
                    path.line_to(
                        centre + point(px(radius * angle.cos()), px(radius * angle.sin())),
                    );
                }
                path.close();
                if let Ok(path) = path.build() {
                    window.paint_path(path, rgb(color));
                }
            }
            if !here {
                let inner = px(radius - 3.);
                window.paint_quad(
                    gpui::fill(
                        gpui::Bounds::new(
                            centre - point(inner, inner),
                            size(inner * 2., inner * 2.),
                        ),
                        rgb(theme::PANEL),
                    )
                    .corner_radii(inner),
                );
            }
        },
    )
    .flex_none()
    .size(px(diameter))
    .into_any_element()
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
    let (left, right) = (at.0 - HOME / 2. - 1. - width, at.0 + HOME / 2. + 1.);
    let (above, under) = (at.1 - HOME / 2. - 1. - HEIGHT, at.1 + HOME / 2. + 1.);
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
fn render_layer(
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
        .map(|(&spot, dots)| (spot, u8::from(!dots.iter().any(|d| d.here)), dots.len()))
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
        .children(drawing.homes.iter().map(|(&spot, dots)| {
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
                .child(home(dots))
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
