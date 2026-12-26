//! Where a person lived, from the tree: the countries and the regions of their events, as Wikidata items when the places have them.
//!
//! A place made by the tool that puts places in order (`crate::tool::normalizeplaces`) has a link to its Wikidata item and a type, and so does everything that encloses it: its country and its département are read from there. Another place only has a title, "Laon, Aisne, France": its last field is taken as the name of a country and those before as names that may be regions, which [`super::fetch`] asks Wikidata once.

use std::collections::{BTreeMap, BTreeSet};

use saga_db::DbError;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::placetype::PlaceType;
use saga_model::sagatype::SagaType;

use super::store::{Store, StoreError};
use super::{AreaKind, Stop, WORLD};
use crate::ReadDb;
use crate::tool::normalizeplaces::{WIKIDATA_URL, key, split_title};

/// An area a person lived in, as the tree names it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum AreaRef {
    /// A place of the tree that has its Wikidata item.
    Item {
        id: String,
        kind: AreaKind,
        name: String,
    },
    /// A name read in the title of a place.
    Name { kind: AreaKind, name: String },
}

impl AreaRef {
    /// The whole world, which every person lived in.
    pub fn world() -> AreaRef {
        AreaRef::Item {
            id: WORLD.to_owned(),
            kind: AreaKind::World,
            name: String::new(),
        }
    }

    pub fn kind(&self) -> AreaKind {
        match self {
            AreaRef::Item { kind, .. } | AreaRef::Name { kind, .. } => *kind,
        }
    }

    /// Its name in the tree; empty for the world.
    pub fn name(&self) -> &str {
        match self {
            AreaRef::Item { name, .. } | AreaRef::Name { name, .. } => name,
        }
    }

    /// The name the tables know it by: a title's name without case nor accents.
    pub fn name_key(&self) -> String {
        key(self.name())
    }
}

/// An event of a person that has a year and a place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Visit {
    pub year: i64,
    /// The country and the region of the place, the country first.
    pub areas: Vec<AreaRef>,
    /// The items of the place and of what encloses it.
    pub places: Vec<String>,
}

/// The item a place's Wikidata link names.
fn item_of(place: &Place) -> Option<String> {
    place.urls.iter().find_map(|url| {
        url.path
            .strip_prefix(WIKIDATA_URL)
            .filter(|id| super::wikidata::is_item(id))
            .map(str::to_owned)
    })
}

fn place_name(place: &Place) -> String {
    let name = place.get_name().get_value();
    if name.is_empty() {
        place.get_title().to_owned()
    } else {
        name.to_owned()
    }
}

/// The areas and the items of a place: read up the places that enclose it, else in its title.
fn areas_of(db: &dyn ReadDb, handle: &str) -> Result<(Vec<AreaRef>, Vec<String>), DbError> {
    let mut country = None;
    let mut region = None;
    let mut items = Vec::new();
    let mut visited: Vec<String> = Vec::new();
    let mut next = Some(handle.to_owned());
    let mut first: Option<Place> = None;
    while let Some(handle) = next.take() {
        if visited.contains(&handle) || !db.has_place_handle(&handle) {
            break;
        }
        let place = db.get_place_from_handle(&handle)?;
        visited.push(handle);
        let item = item_of(&place);
        items.extend(item.clone());
        let kind = match place.get_type().value() {
            PlaceType::COUNTRY => Some(AreaKind::Country),
            // The smallest part of a country that has a history of its own: a département, a province, a county, a state.
            PlaceType::DEPARTMENT | PlaceType::PROVINCE | PlaceType::COUNTY | PlaceType::STATE => {
                Some(AreaKind::Region)
            }
            _ => None,
        };
        if let Some(kind) = kind {
            let name = place_name(&place);
            let area = match item {
                Some(id) => AreaRef::Item { id, kind, name },
                None => AreaRef::Name { kind, name },
            };
            match kind {
                AreaKind::Country => country = country.or(Some(area)),
                _ => region = region.or(Some(area)),
            }
        }
        next = place
            .get_placeref_list()
            .first()
            .and_then(|placeref| placeref.r#ref.clone());
        first.get_or_insert(place);
    }
    if country.is_none()
        && region.is_none()
        && visited.len() == 1
        && let Some(place) = &first
        && let Some(parsed) = split_title(&place_name(place))
    {
        // A flat place: "Laon, 02000, Aisne, Picardie, France".
        let mut fields = parsed.context;
        if let Some(name) = fields.pop() {
            country = Some(AreaRef::Name {
                kind: AreaKind::Country,
                name,
            });
        }
        // The field next to the commune is the smallest: the département before the region. A lone field, "Bourg (Aisne)", may be either.
        let lone = country.as_ref().map(|c| c.name().to_owned());
        region = fields
            .into_iter()
            .next()
            .or(lone)
            .map(|name| AreaRef::Name {
                kind: AreaKind::Region,
                name,
            });
    }
    Ok((country.into_iter().chain(region).collect(), items))
}

fn visits_of(
    db: &dyn ReadDb,
    person: &Person,
    cache: &mut BTreeMap<String, (Vec<AreaRef>, Vec<String>)>,
) -> Result<Vec<Visit>, DbError> {
    let mut handles: Vec<String> = person
        .event_ref_list
        .iter()
        .filter_map(|r| r.r#ref.clone())
        .collect();
    for family in &person.family_list {
        if db.has_family_handle(family) {
            let family = db.get_family_from_handle(family)?;
            handles.extend(family.event_ref_list.iter().filter_map(|r| r.r#ref.clone()));
        }
    }
    let mut visits = Vec::new();
    for handle in handles {
        if !db.has_event_handle(&handle) {
            continue;
        }
        let event = db.get_event_from_handle(&handle)?;
        let year = event.date.get_year();
        if year == 0 || !event.date.get_valid() || event.place.is_empty() {
            continue;
        }
        let (areas, places) = match cache.get(&event.place) {
            Some(known) => known.clone(),
            None => {
                let found = areas_of(db, &event.place)?;
                cache.insert(event.place.clone(), found.clone());
                found
            }
        };
        if !areas.is_empty() {
            visits.push(Visit {
                year,
                areas,
                places,
            });
        }
    }
    visits.sort_by_key(|v| v.year);
    Ok(visits)
}

/// Where a person was, in the order of time: their events and those of their families that have a year and a place whose country or region is known.
pub fn visits(db: &dyn ReadDb, person: &Person) -> Result<Vec<Visit>, DbError> {
    visits_of(db, person, &mut BTreeMap::new())
}

/// The areas the people of a tree lived in, each with the number of those people: the countries first, then the regions, by name. The world is not in it.
pub fn tree_areas(db: &dyn ReadDb) -> Result<Vec<(AreaRef, usize)>, DbError> {
    let mut cache = BTreeMap::new();
    let mut people: BTreeMap<AreaRef, usize> = BTreeMap::new();
    for person in db.iter_people() {
        let person = person?;
        let areas: BTreeSet<AreaRef> = visits_of(db, &person, &mut cache)?
            .into_iter()
            .flat_map(|v| v.areas)
            .collect();
        for area in areas {
            *people.entry(area).or_default() += 1;
        }
    }
    // One line for an area written in several ways: the item wins over the name, the most people over the others.
    let mut lines: Vec<(AreaRef, usize)> = Vec::new();
    for (area, count) in people {
        let same = lines.iter_mut().find(|(other, _)| match (other, &area) {
            (AreaRef::Item { id: a, .. }, AreaRef::Item { id: b, .. }) => a == b,
            (AreaRef::Name { .. }, AreaRef::Name { .. }) => {
                other.kind() == area.kind() && other.name_key() == area.name_key()
            }
            _ => false,
        });
        match same {
            Some((_, total)) => *total += count,
            None => lines.push((area, count)),
        }
    }
    lines.sort_by(|a, b| {
        (a.0.kind(), key(a.0.name()), &a.0).cmp(&(b.0.kind(), key(b.0.name()), &b.0))
    });
    Ok(lines)
}

/// What the tables say of the areas of a person.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Known {
    /// Where the person was, with the items the tables know.
    pub stops: Vec<Stop>,
    /// The name of each area, by item.
    pub names: BTreeMap<String, String>,
    /// The areas Wikidata was never asked about, or not with success: the world too, when it is so.
    pub missing: Vec<AreaRef>,
    /// The oldest of the answers the tables have for these areas.
    pub asked_at: Option<i64>,
}

/// The item of an area: its own, or the one its name was found to be. `None` when the name was never looked up, `Some(None)` when it is no item.
pub fn item(store: &Store, area: &AreaRef) -> Result<Option<Option<String>>, StoreError> {
    match area {
        AreaRef::Item { id, .. } => Ok(Some(Some(id.clone()))),
        AreaRef::Name { kind, .. } => store.name(*kind, &area.name_key()),
    }
}

/// Match the visits of a person with the tables: no request is made.
pub fn known(store: &Store, visits: &[Visit]) -> Result<Known, StoreError> {
    let mut known = Known::default();
    let asked = |known: &mut Known, area: &AreaRef, id: &str| -> Result<(), StoreError> {
        match store.request(id)? {
            Some(request) => {
                if request.result.is_err() && !known.missing.contains(area) {
                    known.missing.push(area.clone());
                }
                known.asked_at = Some(
                    known
                        .asked_at
                        .map_or(request.asked_at, |at| at.min(request.asked_at)),
                );
            }
            None if !known.missing.contains(area) => known.missing.push(area.clone()),
            None => {}
        }
        Ok(())
    };
    asked(&mut known, &AreaRef::world(), WORLD)?;
    for visit in visits {
        let mut stop = Stop {
            year: visit.year,
            areas: Vec::new(),
            places: visit.places.clone(),
        };
        for area in &visit.areas {
            match item(store, area)? {
                Some(Some(id)) => {
                    asked(&mut known, area, &id)?;
                    known
                        .names
                        .entry(id.clone())
                        .or_insert_with(|| area.name().to_owned());
                    stop.areas.push(id);
                }
                Some(None) => {}
                None => {
                    if !known.missing.contains(area) {
                        known.missing.push(area.clone());
                    }
                }
            }
        }
        known.stops.push(stop);
    }
    Ok(known)
}
