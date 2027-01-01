//! The map of the tree's places: the "Map" tab of the place list.
//!
//! A Saga addition (`port/notes.md`, M7), after Gramps' Geography views (gramps/plugins/view/geoplaces.py and geoevents.py over gramps/plugins/lib/maps/geography.py): one marker per place that has coordinates, on OpenStreetMap's tiles (`crate::places::osm_map`). Gramps draws a marker with the icon of the event type when every event of the place has the same type (birth, death or marriage, `constants.ICONS`), a generic icon otherwise, and a larger marker for a place with more references (`MarkerLayer.do_draw`). Saga keeps one marker per place but shows the icon of every kind of event the place has: birth, baptism, marriage, death, burial, other; a place without an event has a plain dot. A legend counts the places of each kind and hides or shows them. The places are those the list's quick filters, rules and text filter keep. The map is moved by dragging or scrolling, zoomed with its buttons, a pinch or the platform key (Ctrl) and the scroll wheel, and first framed on every place; a click on a marker selects the place.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{
    AnyElement, Bounds, Context, EventEmitter, FontWeight, MouseButton, MouseDownEvent,
    MouseMoveEvent, PinchEvent, Pixels, Point, Role, ScrollEvent, SharedString, Window, canvas,
    div, img, prelude::*, px, rgb, svg,
};
use gpui_component::tooltip::Tooltip;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::eventtype::EventType;
use saga_model::sagatype::SagaType;

use crate::i18n::{gramps, tr};
use crate::places::osm_map::{self, TILE, TileId};
use crate::ui::selectable::no_selection;
use crate::ui::theme;

/// The kinds of event a marker tells apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Birth,
    Baptism,
    Marriage,
    Death,
    Burial,
    Other,
}

impl Kind {
    pub const ALL: [Kind; 6] = [
        Kind::Birth,
        Kind::Baptism,
        Kind::Marriage,
        Kind::Death,
        Kind::Burial,
        Kind::Other,
    ];

    /// The kind of an event type: a stillbirth is a birth, a christening a baptism, the banns, contract, licence, settlement and alternate marriage a marriage, a cremation a burial.
    pub fn of(event_type: &EventType) -> Kind {
        match event_type.value() {
            EventType::BIRTH | EventType::STILLBIRTH => Kind::Birth,
            EventType::BAPTISM | EventType::CHRISTEN | EventType::ADULT_CHRISTEN => Kind::Baptism,
            EventType::MARRIAGE
            | EventType::MARR_BANNS
            | EventType::MARR_CONTR
            | EventType::MARR_LIC
            | EventType::MARR_SETTL
            | EventType::MARR_ALT => Kind::Marriage,
            EventType::DEATH => Kind::Death,
            EventType::BURIAL | EventType::CREMATION => Kind::Burial,
            _ => Kind::Other,
        }
    }

    fn index(self) -> usize {
        self as usize
    }

    /// The icon of the kind, among the section icons.
    pub fn icon(self) -> &'static str {
        match self {
            Kind::Birth => "birth",
            Kind::Baptism => "baptism",
            Kind::Marriage => "marriage",
            Kind::Death => "death",
            Kind::Burial => "burial",
            Kind::Other => "events",
        }
    }

    pub fn color(self) -> u32 {
        match self {
            Kind::Birth => 0x2e7d32,
            Kind::Baptism => 0x1e6fb8,
            Kind::Marriage => 0xb5306a,
            Kind::Death => 0x3d4a52,
            Kind::Burial => 0x7a5236,
            Kind::Other => 0xc26a12,
        }
    }

    pub fn label(self) -> String {
        match self {
            Kind::Birth => gramps("Birth"),
            Kind::Baptism => gramps("Baptism"),
            Kind::Marriage => gramps("Marriage"),
            Kind::Death => gramps("Death"),
            Kind::Burial => gramps("Burial"),
            Kind::Other => tr("Other events"),
        }
    }
}

/// A place on the map: its coordinates and how many events of each kind took place there.
#[derive(Debug, Clone, PartialEq)]
pub struct MapPlace {
    pub handle: Handle,
    pub title: String,
    pub lat: f64,
    pub long: f64,
    /// Per `Kind::ALL`.
    pub counts: [usize; 6],
    /// The names of the places without coordinates that it stands for, each once: the hamlets of a commune.
    pub stands_for: Vec<String>,
}

/// The coordinates come from `conv_lat_lon`'s digits: never NaN.
impl Eq for MapPlace {}

impl MapPlace {
    /// The kinds of event of the place, in `Kind::ALL`'s order.
    pub fn kinds(&self) -> Vec<Kind> {
        Kind::ALL
            .into_iter()
            .filter(|k| self.counts[k.index()] > 0)
            .collect()
    }

    pub fn events(&self) -> usize {
        self.counts.iter().sum()
    }

    /// What its marker says on hover: the title, how many events, and the places it stands for.
    pub fn tip(&self) -> String {
        let mut tip = self.title.clone();
        match self.events() {
            0 => {}
            1 => tip += &format!(" · {}", tr("1 event")),
            n => tip += &format!(" · {}", tr("%d events").replace("%d", &n.to_string())),
        }
        if !self.stands_for.is_empty() {
            let names = self.stands_for.join(", ");
            tip += &format!(
                " · {}",
                tr("Shown here, without coordinates of their own: %s").replace("%s", &names)
            );
        }
        tip
    }
}

/// The places of the tree that have coordinates, with the kinds of the events that took place there, by handle; `title` gives a place's text, as the list shows it.
pub fn collect(
    db: &DbGeneric,
    title: impl Fn(&saga_model::place::Place) -> String,
) -> HashMap<Handle, MapPlace> {
    let mut places: HashMap<Handle, MapPlace> = db
        .iter_places()
        .filter_map(Result::ok)
        .filter_map(|place| {
            let (lat, long) = osm_map::decimal(&place.lat, &place.long)?;
            let handle = place.handle.clone()?;
            Some((
                handle.clone(),
                MapPlace {
                    handle,
                    title: title(&place),
                    lat,
                    long,
                    counts: [0; 6],
                    stands_for: Vec::new(),
                },
            ))
        })
        .collect();
    for event in db.iter_events().filter_map(Result::ok) {
        if let Some(place) = places.get_mut(&event.place) {
            place.counts[Kind::of(event.get_type()).index()] += 1;
        }
    }
    places
}

/// The places of a person's events, as Gramps' Geography view of one person gathers them (`GeoPerson._createmap_for_one_person`, gramps/plugins/view/geoperson.py): the events of the person, then those of each of the person's families; in the order first met, titled as Gramps displays a place. A place without coordinates is shown at the commune around it (`saga_calc::enclosing::locate`), which stands for it; one that nothing locates is left out.
pub fn person_places(
    db: &dyn saga_calc::ReadDb,
    person: &saga_model::person::Person,
) -> Vec<MapPlace> {
    use saga_model::eventbase::EventBase;
    let mut events: Vec<Handle> = person
        .get_event_ref_list()
        .iter()
        .filter_map(|r| r.r#ref.clone())
        .collect();
    for family in person
        .get_family_handle_list()
        .iter()
        .filter_map(|h| db.get_family_from_handle(h).ok())
    {
        events.extend(
            family
                .get_event_ref_list()
                .iter()
                .filter_map(|r| r.r#ref.clone()),
        );
    }
    let display = saga_calc::display_place::displayer();
    let mut places: Vec<MapPlace> = Vec::new();
    for event in events
        .iter()
        .filter_map(|h| db.get_event_from_handle(h).ok())
    {
        let kind = Kind::of(event.get_type()).index();
        let Some(at) = saga_calc::enclosing::locate(db, &event.place) else {
            continue;
        };
        let found = match places.iter().position(|p| p.handle == at.handle) {
            Some(found) => found,
            None => {
                places.push(MapPlace {
                    title: display
                        .display(db, Some(&at.place), None, -1)
                        .unwrap_or_default(),
                    handle: at.handle.clone(),
                    lat: at.lat,
                    long: at.long,
                    counts: [0; 6],
                    stands_for: Vec::new(),
                });
                places.len() - 1
            }
        };
        let found = &mut places[found];
        found.counts[kind] += 1;
        if at.handle != event.place
            && let Ok(place) = db.get_place_from_handle(&event.place)
        {
            let name = place.name.get_value();
            if !name.is_empty() && !found.stands_for.iter().any(|n| n == name) {
                found.stands_for.push(name.to_owned());
            }
        }
    }
    places
}

pub use saga_calc::tilemap::{fit, fit_within};

/// What the map tells its list.
#[derive(Debug, Clone, PartialEq)]
pub enum MapEvent {
    /// A marker was clicked: its place.
    Selected(Handle),
    /// The compact map's "Enlarge" button: show the map larger, over the sheet.
    Expand,
}

/// Where a point of the world falls on the map drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Projection {
    pub zoom: u8,
    /// The map's top left corner, in pixels of the world map at `zoom`.
    pub left: f64,
    pub top: f64,
    /// The size of the map, in pixels.
    pub width: f64,
    pub height: f64,
}

impl Projection {
    /// The position of a point, in pixels from the map's top left corner.
    pub fn point(&self, lat: f64, long: f64) -> (f64, f64) {
        let (x, y) = osm_map::world(lat, long, self.zoom);
        (x * TILE - self.left, y * TILE - self.top)
    }
}

/// What another screen draws over the tiles in place of the markers (`crate::places::migration_view`).
#[derive(Clone)]
pub struct Layer {
    /// The latitudes and longitudes the map is framed on.
    pub points: Vec<(f64, f64)>,
    pub draw: Rc<dyn Fn(&Projection) -> AnyElement>,
}

/// The map of the tree's places.
pub struct PlaceMap {
    layer: Option<Layer>,
    /// The places shown, the order of the list's rows.
    places: Vec<MapPlace>,
    selected: Option<Handle>,
    /// The kinds hidden by the legend; `None` stands for the places without an event.
    hidden: HashSet<Option<Kind>>,
    pub zoom: u8,
    /// The centre, in pixels of the world map at `zoom`.
    pub centre: (f64, f64),
    /// The map was framed on its places.
    framed: bool,
    /// The bounds of the map, from its last drawing.
    bounds: Rc<Cell<Bounds<Pixels>>>,
    /// A drag under way: where it started, the centre then, and whether it moved.
    drag: Option<(Point<Pixels>, (f64, f64), bool)>,
    /// The last drag moved the map: the click that ends it selects nothing.
    dragged: bool,
    /// The zoom gesture not yet turned into a step.
    zoom_gesture: f32,
    tiles: HashMap<TileId, PathBuf>,
    asked: HashSet<TileId>,
    /// The tiles of the view drawn last: a queued download that left it is dropped.
    wanted: Rc<std::cell::RefCell<HashSet<TileId>>>,
    /// Where the tiles are kept: `osm_map::default_cache()`; a test puts its own.
    pub cache: PathBuf,
    /// Tiles are downloaded; a test takes only those of its cache.
    pub download: bool,
    /// A small map, in a sheet: a legend of icons without words, markers that open nothing, no scroll moving (the sheet scrolls), framed again on other places, at most at zoom 11.
    pub compact: bool,
    /// The markers open nothing (the sheet's maps, small and large): the place's name shows on hover only.
    pub inert: bool,
}

impl EventEmitter<MapEvent> for PlaceMap {}

impl PlaceMap {
    pub fn new() -> Self {
        Self {
            layer: None,
            places: Vec::new(),
            selected: None,
            hidden: HashSet::new(),
            zoom: 5,
            centre: (0., 0.),
            framed: false,
            bounds: Rc::new(Cell::new(Bounds::default())),
            drag: None,
            dragged: false,
            zoom_gesture: 0.,
            tiles: HashMap::new(),
            asked: HashSet::new(),
            wanted: Rc::default(),
            cache: osm_map::default_cache(),
            download: true,
            compact: false,
            inert: false,
        }
    }

    /// Show these places; the map is framed on them when it was not yet.
    pub fn set_places(
        &mut self,
        places: Vec<MapPlace>,
        selected: Option<Handle>,
        cx: &mut Context<Self>,
    ) {
        if places
            .iter()
            .map(|p| &p.handle)
            .ne(self.places.iter().map(|p| &p.handle))
        {
            self.framed =
                !self.compact && self.framed && !places.is_empty() && !self.places.is_empty();
            if self.compact {
                self.hidden.clear();
            }
        }
        self.places = places;
        self.selected = selected;
        cx.notify();
    }

    /// Draw this over the tiles.
    pub fn set_layer(&mut self, layer: Layer, cx: &mut Context<Self>) {
        self.layer = Some(layer);
        cx.notify();
    }

    /// Frame the map again when it is next drawn.
    pub fn reframe(&mut self, cx: &mut Context<Self>) {
        self.framed = false;
        cx.notify();
    }

    /// The place selected in the list.
    pub fn set_places_selected(&mut self, selected: Option<Handle>, cx: &mut Context<Self>) {
        if self.selected != selected {
            self.selected = selected;
            cx.notify();
        }
    }

    /// The bounds of the map, from its last drawing.
    pub fn bounds(&self) -> Bounds<Pixels> {
        self.bounds.get()
    }

    pub fn places(&self) -> &[MapPlace] {
        &self.places
    }

    /// The places drawn: those the legend does not hide.
    pub fn shown(&self) -> impl Iterator<Item = &MapPlace> {
        self.places.iter().filter(|p| {
            let kinds = p.kinds();
            if kinds.is_empty() {
                !self.hidden.contains(&None)
            } else {
                kinds.iter().any(|k| !self.hidden.contains(&Some(*k)))
            }
        })
    }

    /// Hide or show a kind of the legend (`None`: the places without an event).
    pub fn toggle(&mut self, kind: Option<Kind>, cx: &mut Context<Self>) {
        if !self.hidden.remove(&kind) {
            self.hidden.insert(kind);
        }
        cx.notify();
    }

    /// Frame the map on the places shown.
    pub fn frame(&mut self) {
        let size = self.bounds.get().size;
        let (width, height) = (
            f64::from(f32::from(size.width)),
            f64::from(f32::from(size.height)),
        );
        let points: Vec<(f64, f64)> = match &self.layer {
            Some(layer) => layer.points.clone(),
            None => self.shown().map(|p| (p.lat, p.long)).collect(),
        };
        let (zoom, x, y) = fit_within(&points, width, height, if self.compact { 11 } else { 14 });
        self.zoom = zoom;
        self.centre = (x, y);
        self.framed = true;
    }

    /// Zoom by `step` levels, keeping the point at `anchor` (pixels from the map's top left corner) where it is.
    pub fn zoom_at(&mut self, step: i8, anchor: (f64, f64), cx: &mut Context<Self>) {
        let zoom = self
            .zoom
            .saturating_add_signed(step)
            .clamp(osm_map::MIN_ZOOM.saturating_sub(3), osm_map::MAX_ZOOM);
        if zoom == self.zoom {
            return;
        }
        let size = self.bounds.get().size;
        let (width, height) = (
            f64::from(f32::from(size.width)),
            f64::from(f32::from(size.height)),
        );
        let factor = 2f64.powi(i32::from(zoom) - i32::from(self.zoom));
        let point = (
            self.centre.0 - width / 2. + anchor.0,
            self.centre.1 - height / 2. + anchor.1,
        );
        self.centre = (
            point.0 * factor - anchor.0 + width / 2.,
            point.1 * factor - anchor.1 + height / 2.,
        );
        self.zoom = zoom;
        cx.notify();
    }

    fn anchor(&self, position: Point<Pixels>) -> (f64, f64) {
        let origin = self.bounds.get().origin;
        (
            f64::from(f32::from(position.x - origin.x)),
            f64::from(f32::from(position.y - origin.y)),
        )
    }

    fn centre_anchor(&self) -> (f64, f64) {
        let size = self.bounds.get().size;
        (
            f64::from(f32::from(size.width)) / 2.,
            f64::from(f32::from(size.height)) / 2.,
        )
    }

    /// Whether a tile is at hand, to draw.
    pub fn has_tile(&self, id: TileId) -> bool {
        self.tiles.contains_key(&id)
    }

    /// The tiles of the view: those not at hand are fetched one at a time, each drawn as it comes; a tile the view left meanwhile is not fetched.
    fn ensure_tiles(
        &mut self,
        width: f64,
        height: f64,
        cx: &mut Context<Self>,
    ) -> Vec<osm_map::Placed> {
        let placed = osm_map::tiles_around(self.centre.0, self.centre.1, self.zoom, width, height);
        *self.wanted.borrow_mut() = placed.iter().map(|p| p.id).collect();
        let missing: Vec<TileId> = placed
            .iter()
            .map(|p| p.id)
            .filter(|id| !self.tiles.contains_key(id) && self.asked.insert(*id))
            .collect();
        if !missing.is_empty() {
            let cache = self.cache.clone();
            let download = self.download;
            let wanted = self.wanted.clone();
            cx.spawn(async move |this, cx| {
                for id in missing {
                    let still = this
                        .update(cx, |this, _| {
                            let still = this.wanted.borrow().contains(&id);
                            if !still {
                                this.asked.remove(&id);
                            }
                            still
                        })
                        .unwrap_or(false);
                    if !still {
                        continue;
                    }
                    let cache = cache.clone();
                    let found = cx
                        .background_spawn(async move { osm_map::fetch_with(&cache, id, download) })
                        .await;
                    let alive = this.update(cx, |this, cx| {
                        if let Some(path) = found {
                            this.tiles.insert(id, path);
                            if wanted.borrow().contains(&id) {
                                cx.notify();
                            }
                        }
                    });
                    if alive.is_err() {
                        return;
                    }
                }
            })
            .detach();
        }
        placed
    }

    fn render_marker(
        &self,
        place: &MapPlace,
        x: f64,
        y: f64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let kinds: Vec<Kind> = place
            .kinds()
            .into_iter()
            .filter(|k| !self.hidden.contains(&Some(*k)))
            .collect();
        let selected = self.selected.as_ref() == Some(&place.handle);
        let handle = place.handle.clone();
        let tip = place.tip();
        let (width, height) = if kinds.is_empty() {
            (12., 12.)
        } else {
            (kinds.len() as f64 * 17. + 5., 22.)
        };
        let selector = format!("map-place-{handle}");
        let marker = div()
            .id(SharedString::from(selector.clone()))
            .debug_selector(move || selector.clone())
            .role(Role::Button)
            .aria_label(tip.clone())
            .absolute()
            .left(px((x - width / 2.) as f32))
            .top(px((y - height / 2.) as f32))
            .w(px(width as f32))
            .h(px(height as f32))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(1.))
            .rounded_full()
            .when(!self.compact && !self.inert, |d| d.cursor_pointer())
            .border_2()
            .border_color(rgb(if selected { theme::ACCENT } else { 0xffffff }))
            .bg(rgb(if kinds.is_empty() { 0x8a8f94 } else { 0xffffff }))
            .shadow_sm()
            .children(kinds.iter().map(|k| {
                svg()
                    .path(crate::ui::assets::icon(k.icon()))
                    .size(px(14.))
                    .flex_none()
                    .text_color(rgb(k.color()))
            }))
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .on_click(cx.listener(move |this, _, _, cx| {
                // A compact map only shows: its markers open nothing.
                if this.dragged || this.compact || this.inert {
                    return;
                }
                this.selected = Some(handle.clone());
                cx.emit(MapEvent::Selected(handle.clone()));
                cx.notify();
            }));
        if !self.compact {
            return marker.into_any_element();
        }
        // The sheet's map names its places, few of them: the first part of the title, beside the marker.
        let name = place.title.split(',').next().unwrap_or_default().trim();
        div()
            .child(
                div()
                    .absolute()
                    .left(px((x + width / 2. + 5.) as f32))
                    .top(px((y - 10.) as f32))
                    .px_1p5()
                    .rounded(px(5.))
                    .bg(rgb(0xffffff))
                    .shadow_sm()
                    .text_size(px(12.))
                    .line_height(px(20.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::INK))
                    .whitespace_nowrap()
                    .child(name.to_owned()),
            )
            .child(marker)
            .into_any_element()
    }

    fn render_legend(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut counts: HashMap<Option<Kind>, usize> = HashMap::new();
        for place in &self.places {
            let kinds = place.kinds();
            if kinds.is_empty() {
                *counts.entry(None).or_default() += 1;
            }
            for kind in kinds {
                *counts.entry(Some(kind)).or_default() += 1;
            }
        }
        let entries: Vec<Option<Kind>> = Kind::ALL
            .into_iter()
            .map(Some)
            .chain([None])
            .filter(|k| counts.contains_key(k))
            .collect();
        div()
            .absolute()
            .top(px(10.))
            .left(px(10.))
            .max_w(px(520.))
            .flex()
            .flex_wrap()
            .gap_1()
            .children(entries.into_iter().map(|kind| {
                let hidden = self.hidden.contains(&kind);
                let (label, icon, color) = match kind {
                    Some(k) => (k.label(), Some(k.icon()), k.color()),
                    None => (tr("No event"), None, 0x8a8f94),
                };
                let id = match kind {
                    Some(k) => format!("map-legend-{}", k.icon()),
                    None => "map-legend-none".to_owned(),
                };
                let selector = id.clone();
                div()
                    .id(SharedString::from(id))
                    .debug_selector(move || selector.clone())
                    .role(Role::CheckBox)
                    .aria_label(label.clone())
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .py(px(3.))
                    .rounded_full()
                    .bg(gpui::rgba(0xffffffe6))
                    .border_1()
                    .border_color(rgb(theme::LINE))
                    .shadow_sm()
                    .text_size(px(12.))
                    .text_color(rgb(if hidden { theme::MUTED } else { theme::INK }))
                    .when(hidden, |d| d.opacity(0.6))
                    .cursor_pointer()
                    .child(match icon {
                        Some(icon) => svg()
                            .path(crate::ui::assets::icon(icon))
                            .size(px(14.))
                            .flex_none()
                            .text_color(rgb(if hidden { theme::MUTED } else { color }))
                            .into_any_element(),
                        None => div()
                            .size(px(10.))
                            .rounded_full()
                            .bg(rgb(color))
                            .into_any_element(),
                    })
                    .when(!self.compact, |d| d.child(label.clone()))
                    .when(self.compact, |d| {
                        d.tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
                    })
                    .child(
                        div()
                            .text_color(rgb(theme::MUTED))
                            .child(counts[&kind].to_string()),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle(kind, cx)))
            }))
            .into_any_element()
    }

    fn render_controls(&self, cx: &mut Context<Self>) -> AnyElement {
        let button = |id: &'static str, label: &'static str, help: String| {
            div()
                .id(id)
                .debug_selector(move || id.to_owned())
                .role(Role::Button)
                .aria_label(help.clone())
                .min_w(px(28.))
                .h(px(28.))
                .px_1()
                .flex()
                .items_center()
                .justify_center()
                .rounded_md()
                .bg(rgb(theme::PANEL))
                .border_1()
                .border_color(rgb(theme::LINE))
                .shadow_sm()
                .text_size(px(15.))
                .text_color(rgb(theme::INK))
                .cursor_pointer()
                .hover(|d| d.bg(rgb(theme::LINE)))
                .tooltip(move |window, cx| Tooltip::new(help.clone()).build(window, cx))
                .child(label)
        };
        div()
            .absolute()
            .top(px(10.))
            .right(px(10.))
            .flex()
            .flex_col()
            .gap_1()
            .child(
                button("map-zoom-in", "+", tr("Zoom in")).on_click(cx.listener(
                    |this, _, _, cx| {
                        let anchor = this.centre_anchor();
                        this.zoom_at(1, anchor, cx)
                    },
                )),
            )
            .child(
                button("map-zoom-out", "−", tr("Zoom out")).on_click(cx.listener(
                    |this, _, _, cx| {
                        let anchor = this.centre_anchor();
                        this.zoom_at(-1, anchor, cx)
                    },
                )),
            )
            .child(
                button("map-frame", "◎", tr("Show every place")).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.frame();
                        cx.notify();
                    },
                )),
            )
            .when(self.compact, |d| {
                d.child(
                    button("map-expand", "⤢", tr("Enlarge the map"))
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(MapEvent::Expand))),
                )
            })
            .into_any_element()
    }
}

impl Default for PlaceMap {
    fn default() -> Self {
        Self::new()
    }
}

impl Render for PlaceMap {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let size = self.bounds.get().size;
        let (width, height) = (
            f64::from(f32::from(size.width)),
            f64::from(f32::from(size.height)),
        );
        let ready = width > 0. && height > 0.;

        if ready && !self.framed {
            self.frame();
        }
        let placed = if ready {
            self.ensure_tiles(width, height, cx)
        } else {
            Vec::new()
        };
        let view = Projection {
            zoom: self.zoom,
            left: self.centre.0 - width / 2.,
            top: self.centre.1 - height / 2.,
            width,
            height,
        };
        let mut markers = Vec::new();
        let mut selected = None;
        if ready {
            for place in self.shown() {
                let (x, y) = view.point(place.lat, place.long);
                if x < -40. || y < -40. || x > width + 40. || y > height + 40. {
                    continue;
                }
                if self.selected.as_ref() == Some(&place.handle) {
                    selected = Some((place.clone(), x, y));
                } else {
                    markers.push((place.clone(), x, y));
                }
            }
        }
        let bounds = self.bounds.clone();
        let entity = cx.entity().downgrade();
        div()
            .id("place-map-view")
            .debug_selector(|| "place-map-view".to_owned())
            .role(Role::Application)
            .aria_label(tr("Map of the places"))
            .relative()
            .flex_1()
            .size_full()
            .min_h(px(200.))
            .overflow_hidden()
            .bg(rgb(0xece8df))
            .child(
                canvas(
                    move |b, _, cx| {
                        // The size is known once drawn: the map is drawn again then.
                        if bounds.get() != b {
                            bounds.set(b);
                            cx.defer(move |cx| {
                                let _ = entity.update(cx, |_, cx| cx.notify());
                            });
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .children(placed.into_iter().filter_map(|t| {
                let path = self.tiles.get(&t.id)?;
                Some(
                    img(path.clone())
                        .absolute()
                        .left(px(t.left as f32))
                        .top(px(t.top as f32))
                        .w(px(TILE as f32))
                        .h(px(TILE as f32)),
                )
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    no_selection(cx);
                    this.drag = Some((event.position, this.centre, false));
                    this.dragged = false;
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| {
                    if let Some((_, _, moved)) = this.drag.take() {
                        this.dragged = moved;
                    }
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                if let Some((start, centre, moved)) = this.drag {
                    if event.pressed_button != Some(MouseButton::Left) {
                        this.drag = None;
                        return;
                    }
                    let dx = f64::from(f32::from(event.position.x - start.x));
                    let dy = f64::from(f32::from(event.position.y - start.y));
                    let moved = moved || dx.abs() > 3. || dy.abs() > 3.;
                    this.drag = Some((start, centre, moved));
                    if moved {
                        this.centre = (centre.0 - dx, centre.1 - dy);
                        cx.notify();
                    }
                }
            }))
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| {
                let delta = event.delta.pixel_delta(px(20.));
                if event.modifiers.platform || event.modifiers.control {
                    this.zoom_gesture += f32::from(delta.y);
                    if this.zoom_gesture.abs() >= 60. {
                        let step = if this.zoom_gesture > 0. { 1 } else { -1 };
                        this.zoom_gesture = 0.;
                        let anchor = this.anchor(event.position);
                        this.zoom_at(step, anchor, cx);
                    }
                } else if !this.compact {
                    cx.stop_propagation();
                    this.centre.0 -= f64::from(f32::from(delta.x));
                    this.centre.1 -= f64::from(f32::from(delta.y));
                    cx.notify();
                }
            }))
            .on_pinch(cx.listener(|this, event: &PinchEvent, _, cx| {
                this.zoom_gesture += event.delta * 100.;
                if this.zoom_gesture.abs() >= 40. {
                    let step = if this.zoom_gesture > 0. { 1 } else { -1 };
                    this.zoom_gesture = 0.;
                    let anchor = this.anchor(event.position);
                    this.zoom_at(step, anchor, cx);
                }
            }))
            .children(
                self.layer
                    .as_ref()
                    .filter(|_| ready)
                    .map(|layer| (layer.draw)(&view)),
            )
            .children(
                markers
                    .into_iter()
                    .chain(selected)
                    .map(|(place, x, y)| self.render_marker(&place, x, y, cx)),
            )
            .child(self.render_legend(cx))
            .child(self.render_controls(cx))
            .child(
                div()
                    .id("map-attribution")
                    .absolute()
                    .bottom_0()
                    .right_0()
                    .px_1()
                    .bg(gpui::rgba(0xffffffcc))
                    .text_size(px(10.))
                    .text_color(rgb(theme::INK))
                    .cursor_pointer()
                    .child(tr(osm_map::ATTRIBUTION))
                    .on_click(|_, _, cx| cx.open_url(osm_map::COPYRIGHT_URL)),
            )
            .when(self.places.is_empty() && self.layer.is_none(), |d| {
                d.child(
                    div()
                        .absolute()
                        .bottom(px(16.))
                        .left(px(16.))
                        .px_3()
                        .py_1p5()
                        .rounded_md()
                        .bg(rgb(theme::PANEL))
                        .text_size(px(12.))
                        .font_weight(FontWeight::NORMAL)
                        .text_color(rgb(theme::MUTED))
                        .child(tr("No place shown has coordinates.")),
                )
            })
    }
}
