//! Where the ancestors of a person lived, year after year: what the "Migrations" tab of the places draws (`saga_app::migration_view`).
//!
//! A Saga addition (`port/notes.md`, M9): Gramps has no map of the moves of a family over time. A branch is a grandparent of the person with all their ancestors. Its journey follows one line, from father to father (the mother when the father is not known), since all the ancestors of a branch lived in many places at once; the moves of the other lines are kept beside it. Each ancestor is followed from their birth to the birth of the next one of their line, where the next one's life takes over, so that a father who died where his son no longer lived does not bring the branch back. The events of every ancestor are kept beside it, for the density.

use std::collections::{HashMap, HashSet};

use saga_date::{Calendar, Date};
use saga_model::baseobj::Handle;
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::placetype::PlaceType;
use saga_model::sagatype::SagaType;
use saga_model::surnamebase::SurnameBase;

use crate::ReadDb;
use crate::tilemap::decimal;

/// Two places nearer than this, in kilometres, are one stop of a journey.
const SAME_STOP: f64 = 2.;
/// How many places enclosing one another, or generations, are followed at most.
const DEEPEST: usize = 120;

/// A place of the map.
#[derive(Debug, Clone, PartialEq)]
pub struct Spot {
    pub handle: Handle,
    pub name: String,
    pub lat: f64,
    pub long: f64,
}

/// A place where a branch lived, from a year until the next stop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stop {
    /// Its place in `Migrations::spots`.
    pub spot: usize,
    pub from: i64,
}

/// A move of an ancestor who is not on the main line, from one home to the next, theirs or their child's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Move {
    pub from: Stop,
    pub to: Stop,
}

/// An event of an ancestor, on the map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacedEvent {
    pub event: Handle,
    pub spot: usize,
    pub year: i64,
}

/// A grandparent of the person and their ancestors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branch {
    /// The grandparent; a parent whose own parents are not known; the person, without parents.
    pub root: Handle,
    /// The surname of the root, maybe empty.
    pub surname: String,
    /// The name of the root, as Gramps displays it.
    pub name: String,
    /// The journey of the line, oldest first.
    pub stops: Vec<Stop>,
    /// The moves of the other lines, one for each pair of places: the earliest.
    pub moves: Vec<Move>,
    /// The events of every ancestor of the branch, oldest first.
    pub events: Vec<PlacedEvent>,
    /// The events without a year, or in no place of the map.
    pub left_out: Vec<Handle>,
}

impl Branch {
    /// The stop where the branch lives in `year`, by its place in `stops`; `None` before the first.
    pub fn at(&self, year: i64) -> Option<usize> {
        self.stops.iter().rposition(|s| s.from <= year)
    }
}

/// The branches of a person, and the places they lived in.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Migrations {
    pub spots: Vec<Spot>,
    pub branches: Vec<Branch>,
}

impl Migrations {
    /// The first and last years of the events placed.
    pub fn years(&self) -> Option<(i64, i64)> {
        let years = || {
            self.branches
                .iter()
                .flat_map(|b| b.events.iter().map(|e| e.year))
        };
        Some((years().min()?, years().max()?))
    }
}

/// The branches of the ancestors of `person`, the father's before the mother's.
pub fn collect(db: &dyn ReadDb, person: &str) -> Migrations {
    let mut places = Places {
        db,
        spots: Vec::new(),
        known: HashMap::new(),
    };
    let branches = roots(db, person)
        .into_iter()
        .map(|root| branch(&mut places, root))
        .collect();
    Migrations {
        spots: places.spots,
        branches,
    }
}

/// The father and mother of the main parents of a person, those the tree has.
fn parents(db: &dyn ReadDb, person: &Person) -> [Option<Person>; 2] {
    let family = person
        .get_main_parents_family_handle()
        .and_then(|h| db.get_family_from_handle(h).ok());
    let get = |handle: Option<&Handle>| {
        handle
            .filter(|h| !h.is_empty())
            .and_then(|h| db.get_person_from_handle(h).ok())
    };
    [
        get(family.as_ref().and_then(Family::get_father_handle)),
        get(family.as_ref().and_then(Family::get_mother_handle)),
    ]
}

fn roots(db: &dyn ReadDb, person: &str) -> Vec<Person> {
    let or_self = |person: Person| {
        let above: Vec<Person> = parents(db, &person).into_iter().flatten().collect();
        if above.is_empty() {
            (vec![person], false)
        } else {
            (above, true)
        }
    };
    let Ok(person) = db.get_person_from_handle(person) else {
        return Vec::new();
    };
    match or_self(person) {
        (parents, true) => parents.into_iter().flat_map(|p| or_self(p).0).collect(),
        (alone, false) => alone,
    }
}

fn branch(places: &mut Places, root: Person) -> Branch {
    let db = places.db;
    let mut events = Vec::new();
    let mut left_out = Vec::new();
    let mut seen_events = HashSet::new();
    let mut seen = HashSet::new();
    let mut waiting = vec![root.clone()];
    while let Some(person) = waiting.pop() {
        if !seen.insert(person.handle.clone()) {
            continue;
        }
        for event in own_events(db, &person) {
            let Some(handle) = event.handle.clone() else {
                continue;
            };
            if !seen_events.insert(handle.clone()) {
                continue;
            }
            match (when(&event.date), places.spot(&event.place)) {
                (Some((_, year)), Some(spot)) => events.push(PlacedEvent {
                    event: handle,
                    spot,
                    year,
                }),
                _ => left_out.push(handle),
            }
        }
        waiting.extend(parents(db, &person).into_iter().flatten());
    }
    events.sort_by_key(|e| e.year);
    let stops = journey(places, root.clone());
    let moves = moves(places, &root, &stops);
    Branch {
        root: root.handle.clone().unwrap_or_default(),
        surname: root.get_primary_name().get_surname(),
        name: crate::display_name::displayer()
            .display(&root)
            .unwrap_or_default(),
        stops,
        moves,
        events,
        left_out,
    }
}

/// The events of a person and of their families, those they only witnessed left out.
fn own_events(db: &dyn ReadDb, person: &Person) -> Vec<Event> {
    let mut events = events_of(db, person);
    for family in families(db, person) {
        events.extend(events_of(db, &family));
    }
    events
}

fn events_of(db: &dyn ReadDb, object: &impl EventBase) -> Vec<Event> {
    object
        .get_event_ref_list()
        .iter()
        .filter(|r| r.get_role().is_primary() || r.get_role().is_family())
        .filter_map(|r| db.get_event_from_handle(r.r#ref.as_deref()?).ok())
        .collect()
}

fn families(db: &dyn ReadDb, person: &Person) -> Vec<Family> {
    person
        .get_family_handle_list()
        .iter()
        .filter_map(|h| db.get_family_from_handle(h).ok())
        .collect()
}

/// The sort value and the Gregorian year of a date; `None` without a year.
fn when(date: &Date) -> Option<(i64, i64)> {
    if date.is_empty() || !date.get_valid() || date.get_year() == 0 {
        return None;
    }
    let year = if date.get_calendar() == Calendar::Gregorian {
        date.get_year()
    } else {
        date.to_calendar("gregorian").ok()?.get_year()
    };
    (year != 0).then(|| (date.get_sort_value(), year))
}

/// A sign that someone lived in a place.
#[derive(Debug, Clone, Copy)]
struct Sign {
    sort: i64,
    year: i64,
    spot: usize,
    /// A marriage, often in the parish of the bride: it does not say alone that the branch moved.
    marriage: bool,
}

/// The dated and placed events of one of these types, the first type that has some.
fn first_of(places: &mut Places, events: &[Event], types: &[&[i32]]) -> Vec<Sign> {
    for kinds in types {
        let found: Vec<Sign> = events
            .iter()
            .filter(|e| kinds.contains(&e.get_type().value()))
            .filter_map(|e| {
                let (sort, year) = when(&e.date)?;
                Some(Sign {
                    sort,
                    year,
                    spot: places.spot(&e.place)?,
                    marriage: false,
                })
            })
            .collect();
        if !found.is_empty() {
            return found;
        }
    }
    Vec::new()
}

const BIRTH: &[&[i32]] = &[
    &[EventType::BIRTH],
    &[EventType::BAPTISM, EventType::CHRISTEN],
];
/// Old registers often have the burial only.
const DEATH: &[&[i32]] = &[&[EventType::DEATH], &[EventType::BURIAL]];
const LIVED: &[&[i32]] = &[&[
    EventType::RESIDENCE,
    EventType::CENSUS,
    EventType::OCCUPATION,
    EventType::EMIGRATION,
    EventType::IMMIGRATION,
]];
const MARRIED: &[&[i32]] = &[&[EventType::MARRIAGE, EventType::MARR_ALT]];

/// Where a person lived: their birth, marriages, homes and death, and the births of their children.
fn signs(places: &mut Places, person: &Person) -> Vec<Sign> {
    let db = places.db;
    let own = events_of(db, person);
    let mut signs = first_of(places, &own, BIRTH);
    signs.extend(first_of(places, &own, LIVED));
    signs.extend(first_of(places, &own, DEATH));
    for family in families(db, person) {
        let events = events_of(db, &family);
        signs.extend(first_of(places, &events, LIVED));
        signs.extend(
            first_of(places, &events, MARRIED)
                .into_iter()
                .map(|s| Sign {
                    marriage: true,
                    ..s
                }),
        );
        for child in family.get_child_ref_list() {
            if let Some(child) = child
                .r#ref
                .as_deref()
                .and_then(|h| db.get_person_from_handle(h).ok())
            {
                signs.extend(first_of(places, &events_of(db, &child), BIRTH));
            }
        }
    }
    signs
}

/// The journey of the line that ends with `root`.
fn journey(places: &mut Places, root: Person) -> Vec<Stop> {
    let db = places.db;
    let mut all: Vec<Sign> = Vec::new();
    let mut seen = HashSet::new();
    // The first sign of the generation below: the one above is followed until then.
    let mut until = i64::MAX;
    let mut next = Some(root);
    while let Some(person) = next {
        if seen.len() == DEEPEST || !seen.insert(person.handle.clone()) {
            break;
        }
        let found = signs(places, &person);
        all.extend(found.into_iter().filter(|s| s.sort < until));
        until = all.iter().map(|s| s.sort).min().unwrap_or(until);
        let [father, mother] = parents(db, &person);
        next = father.or(mother);
    }
    homes(places, all)
}

/// The homes these signs tell, oldest first.
fn homes(places: &Places, mut all: Vec<Sign>) -> Vec<Stop> {
    all.sort_by_key(|s| s.sort);

    let mut stops: Vec<(Stop, bool)> = Vec::new();
    for sign in all {
        match stops.last_mut() {
            Some((last, marriage)) if places.near(last.spot, sign.spot) => {
                *marriage &= sign.marriage;
            }
            _ => stops.push((
                Stop {
                    spot: sign.spot,
                    from: sign.year,
                },
                sign.marriage,
            )),
        }
    }
    // A marriage elsewhere between two signs of the same home is a visit.
    let mut i = 1;
    while i + 1 < stops.len() {
        if stops[i].1 && places.near(stops[i - 1].0.spot, stops[i + 1].0.spot) {
            stops[i - 1].1 &= stops[i + 1].1;
            stops.drain(i..=i + 1);
        } else {
            i += 1;
        }
    }
    stops.into_iter().map(|(stop, _)| stop).collect()
}

/// The moves of every ancestor of `root`, theirs included, that the journey of the main line does not have.
fn moves(places: &mut Places, root: &Person, main: &[Stop]) -> Vec<Move> {
    let db = places.db;
    let mut found: HashMap<(usize, usize), Move> = HashMap::new();
    let mut seen = HashSet::new();
    let mut waiting: Vec<(Person, Option<Sign>)> = vec![(root.clone(), None)];
    while let Some((person, child)) = waiting.pop() {
        if !seen.insert(person.handle.clone()) {
            continue;
        }
        let mut signs = signs(places, &person);
        // Until the first sign of their child, or of the nearest descendant who has one; it ends their own journey.
        signs.retain(|s| child.is_none_or(|c| s.sort < c.sort));
        signs.extend(child);
        let first = signs.iter().min_by_key(|s| s.sort).copied();
        for pair in homes(places, signs).windows(2) {
            let key = (pair[0].spot, pair[1].spot);
            let kept = found.get(&key).is_none_or(|m| pair[1].from < m.to.from);
            if kept && !main.windows(2).any(|w| (w[0].spot, w[1].spot) == key) {
                found.insert(
                    key,
                    Move {
                        from: pair[0].clone(),
                        to: pair[1].clone(),
                    },
                );
            }
        }
        waiting.extend(
            parents(db, &person)
                .into_iter()
                .flatten()
                .map(|p| (p, first)),
        );
    }
    let mut moves: Vec<Move> = found.into_values().collect();
    moves.sort_by_key(|m| (m.to.from, m.from.spot, m.to.spot));
    moves
}

/// The places met, each with the spot that stands for it.
struct Places<'a> {
    db: &'a dyn ReadDb,
    spots: Vec<Spot>,
    known: HashMap<Handle, Option<usize>>,
}

impl Places<'_> {
    /// The spot of a place: the commune it is in when the tree has one with coordinates (a farm, a street, a church), else the place itself or the first that encloses it with coordinates; none for a place no smaller than a county, whose centre is not where anyone lived.
    fn spot(&mut self, place: &str) -> Option<usize> {
        if place.is_empty() {
            return None;
        }
        if let Some(known) = self.known.get(place) {
            return *known;
        }
        let spot = self.find(place).map(|spot| {
            self.spots
                .iter()
                .position(|s| s.handle == spot.handle)
                .unwrap_or_else(|| {
                    self.spots.push(spot);
                    self.spots.len() - 1
                })
        });
        self.known.insert(place.to_owned(), spot);
        spot
    }

    fn find(&self, handle: &str) -> Option<Spot> {
        let mut found = None;
        let mut seen: Vec<Handle> = Vec::new();
        let mut next = Some(handle.to_owned());
        while let Some(handle) = next.filter(|h| seen.len() < DEEPEST && !seen.contains(h)) {
            let Ok(place) = self.db.get_place_from_handle(&handle) else {
                break;
            };
            if is_wide(&place) {
                break;
            }
            if let Some((lat, long)) = decimal(&place.lat, &place.long) {
                found = Some(Spot {
                    handle: handle.clone(),
                    name: place.name.get_value().to_owned(),
                    lat,
                    long,
                });
                if !is_small(&place) {
                    break;
                }
            }
            seen.push(handle);
            next = place.placeref_list.first().and_then(|r| r.r#ref.clone());
        }
        found
    }

    fn near(&self, a: usize, b: usize) -> bool {
        a == b || distance(&self.spots[a], &self.spots[b]) < SAME_STOP
    }
}

fn is_wide(place: &Place) -> bool {
    matches!(
        place.place_type.value(),
        PlaceType::COUNTRY
            | PlaceType::STATE
            | PlaceType::REGION
            | PlaceType::PROVINCE
            | PlaceType::DEPARTMENT
            | PlaceType::COUNTY
    )
}

fn is_small(place: &Place) -> bool {
    matches!(
        place.place_type.value(),
        PlaceType::LOCALITY
            | PlaceType::STREET
            | PlaceType::NEIGHBORHOOD
            | PlaceType::BOROUGH
            | PlaceType::HAMLET
            | PlaceType::FARM
            | PlaceType::BUILDING
            | PlaceType::NUMBER
    )
}

/// The distance between two spots, in kilometres (haversine).
pub fn distance(a: &Spot, b: &Spot) -> f64 {
    let (lat_a, lat_b) = (a.lat.to_radians(), b.lat.to_radians());
    let lat = ((lat_b - lat_a) / 2.).sin().powi(2);
    let long = ((b.long - a.long).to_radians() / 2.).sin().powi(2);
    2. * 6371. * (lat + lat_a.cos() * lat_b.cos() * long).sqrt().asin()
}
