//! The places that enclose a place, and the point of the map that stands for it.

use saga_model::baseobj::Handle;
use saga_model::place::Place;
use saga_model::placetype::PlaceType;
use saga_model::sagatype::SagaType;

use crate::ReadDb;
use crate::tilemap::decimal;

/// How many places enclosing one another are followed at most.
const DEEPEST: usize = 120;

/// A place, then the one that encloses it, and so on up: the first enclosing place of each, every place once.
pub fn upwards(db: &dyn ReadDb, place: &str) -> impl Iterator<Item = (Handle, Place)> {
    let mut seen: Vec<Handle> = Vec::new();
    let mut next = Some(place.to_owned());
    std::iter::from_fn(move || {
        let handle = next
            .take()
            .filter(|h| !h.is_empty() && seen.len() < DEEPEST && !seen.contains(h))?;
        let place = db.get_place_from_handle(&handle).ok()?;
        seen.push(handle.clone());
        next = place.placeref_list.first().and_then(|r| r.r#ref.clone());
        Some((handle, place))
    })
}

/// Whether a place is no smaller than a county: its centre is not where anyone lived.
pub fn is_wide(place: &Place) -> bool {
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

/// Where a place is on a map.
#[derive(Debug, Clone)]
pub struct Located {
    /// The place whose coordinates these are: the place itself, or one that encloses it.
    pub handle: Handle,
    pub place: Place,
    pub lat: f64,
    pub long: f64,
}

/// A place on a map: at its own coordinates, else at those of the nearest place that encloses it (the commune of a hamlet), never at the centre of a county or of anything wider. Every enclosing place is looked at, level by level: a merge can leave the department before the commune.
pub fn locate(db: &dyn ReadDb, place: &str) -> Option<Located> {
    let mut met: Vec<Handle> = vec![place.to_owned()];
    let mut next = 0;
    while let Some(handle) = met.get(next).cloned() {
        next += 1;
        let Ok(place) = db.get_place_from_handle(&handle) else {
            continue;
        };
        if next > 1 && is_wide(&place) {
            continue;
        }
        if let Some((lat, long)) = decimal(&place.lat, &place.long) {
            return Some(Located {
                handle,
                place,
                lat,
                long,
            });
        }
        for around in place.placeref_list.iter().filter_map(|r| r.r#ref.as_ref()) {
            if met.len() < DEEPEST && !met.contains(around) {
                met.push(around.clone());
            }
        }
    }
    None
}
