//! Port of gramps/gen/utils/location.py
//!
//! The names of a place and of the places that enclose it, at a date.

use indexmap::IndexMap;
use saga_calc::ReadDb;
use saga_date::date::{Date, Modifier};
use saga_db::DbError;
use saga_model::datebase::DateBase;
use saga_model::grampstype::GrampsType;
use saga_model::place::Place;
use saga_model::placetype::PlaceType;

/// `Today()`, read from the database clock ([`saga_db::clock`]) so that a fixed clock fixes it.
pub fn today() -> Date {
    let secs = saga_db::clock::time() as i64;
    let (y, m, d) = saga_date::gcalendar::gregorian_ymd(2_440_588 + secs.div_euclid(86_400));
    Date::from_ymd(y, m, d)
}

/// `get_location_list`: `(name, type)` of the place and of each enclosing place, following the first reference valid at the date.
pub fn get_location_list(
    db: &dyn ReadDb,
    place: &Place,
    date: Option<&Date>,
    lang: &str,
) -> Result<Vec<(String, PlaceType)>, DbError> {
    let date = match date {
        Some(date) => date.clone(),
        None => get_latest_date(place),
    };
    let mut visited = vec![place.handle.clone().unwrap_or_default()];
    let mut lines = vec![(get_name(place, &date, lang), place.place_type.clone())];
    let mut place = place.clone();
    loop {
        let mut handle = None;
        for placeref in &place.placeref_list {
            let ref_date = placeref.get_date_object();
            if ref_date.is_empty() || date.match_exact(ref_date) {
                handle = Some(placeref.r#ref.clone().unwrap_or_default());
                break;
            }
        }
        let Some(handle) = handle else { break };
        if visited.contains(&handle) {
            break;
        }
        place = db.get_place_from_handle(&handle)?;
        visited.push(handle);
        lines.push((get_name(&place, &date, lang), place.place_type.clone()));
    }
    Ok(lines)
}

/// `__get_name`: the name in the language, else the first name valid at the date, else `"?"`.
fn get_name(place: &Place, date: &Date, lang: &str) -> String {
    let mut endonym = None;
    for place_name in place.get_all_names() {
        let name_date = place_name.get_date_object();
        if name_date.is_empty() || date.match_exact(name_date) {
            if place_name.get_language() == lang {
                return place_name.get_value().to_owned();
            }
            if endonym.is_none() {
                endonym = Some(place_name.get_value().to_owned());
            }
        }
    }
    endonym.unwrap_or_else(|| "?".to_owned())
}

/// `__get_latest_date`.
fn get_latest_date(place: &Place) -> Date {
    let mut latest_date: Option<Date> = None;
    for place_name in place.get_all_names() {
        let mut date = place_name.get_date_object().clone();
        if date.is_empty() || matches!(date.get_modifier(), Modifier::From | Modifier::After) {
            return today();
        }
        if date.is_compound() {
            let (_, (y, m, d)) = date.get_start_stop_range();
            date = Date::from_ymd(y, m, d);
        }
        if matches!(date.get_modifier(), Modifier::To | Modifier::Before) {
            date = date.sub(1, 0, 0);
        }
        if latest_date.as_ref().is_none_or(|latest| date.gt(latest)) {
            latest_date = Some(date);
        }
    }
    // A place always has a name, so Gramps never returns None here.
    latest_date.unwrap_or_default()
}

/// `get_main_location`: the names by place type, for the types that are not custom.
pub fn get_main_location(
    db: &dyn ReadDb,
    place: &Place,
    date: Option<&Date>,
) -> Result<IndexMap<i32, String>, DbError> {
    let mut map = IndexMap::new();
    for (name, place_type) in get_location_list(db, place, date, "")? {
        if !place_type.is_custom() {
            map.insert(place_type.value(), name);
        }
    }
    Ok(map)
}

/// `get_locations`: every route up the hierarchy, each as the names by place type.
pub fn get_locations(
    db: &dyn ReadDb,
    place: &Place,
) -> Result<Vec<IndexMap<i32, Vec<String>>>, DbError> {
    let mut locations = Vec::new();
    let mut todo = vec![(
        place.clone(),
        vec![(place.place_type.value(), get_all_names(place))],
        vec![place.handle.clone().unwrap_or_default()],
    )];
    while let Some((place, tree, visited)) = todo.pop() {
        for parent in &place.placeref_list {
            let parent_ref = parent.r#ref.clone().unwrap_or_default();
            if !visited.contains(&parent_ref) {
                let parent_place = db.get_place_from_handle(&parent_ref)?;
                let mut parent_tree = tree.clone();
                parent_tree.push((
                    parent_place.place_type.value(),
                    get_all_names(&parent_place),
                ));
                let mut parent_visited = visited.clone();
                parent_visited.push(parent_ref);
                todo.push((parent_place, parent_tree, parent_visited));
            }
        }
        if place.placeref_list.is_empty() {
            locations.push(tree.into_iter().collect());
        }
    }
    Ok(locations)
}

/// `__get_all_names`.
fn get_all_names(place: &Place) -> Vec<String> {
    place
        .get_all_names()
        .iter()
        .map(|name| name.get_value().to_owned())
        .collect()
}

/// `located_in`: whether the place `handle1` is inside the place `handle2`, at any level.
pub fn located_in(db: &dyn ReadDb, handle1: &str, handle2: &str) -> Result<bool, DbError> {
    let place = db.get_place_from_handle(handle1)?;
    let mut todo = vec![(place, vec![handle1.to_owned()])];
    while let Some((place, visited)) = todo.pop() {
        for parent in &place.placeref_list {
            let parent_ref = parent.r#ref.clone().unwrap_or_default();
            if parent_ref == handle2 {
                return Ok(true);
            }
            if !visited.contains(&parent_ref) {
                // Gramps' `get_place_from_handle` raises on a missing handle, as here.
                let parent_place = db.get_place_from_handle(&parent_ref)?;
                let mut parent_visited = visited.clone();
                parent_visited.push(parent_ref);
                todo.push((parent_place, parent_visited));
            }
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use saga_db::{DbGeneric, DbTxn};
    use saga_model::placename::PlaceName;
    use saga_model::placeref::PlaceRef;

    fn place(db: &mut DbGeneric, name: &str, kind: i32, parent: Option<&str>) -> String {
        let mut place = Place::default();
        let mut pname = PlaceName::new();
        pname.set_value(name.to_owned());
        place.name = pname;
        place.set_type(PlaceType::from_value(kind));
        if let Some(parent) = parent {
            let mut r = PlaceRef::new();
            r.r#ref = Some(parent.to_owned());
            place.add_placeref(r);
        }
        let mut trans = DbTxn::new("test", false);
        db.add_place(&mut place, &mut trans, true).expect("add");
        place.handle.clone().expect("handle")
    }

    #[test]
    fn locations_of_a_city() {
        let mut db = DbGeneric::new();
        let country = place(&mut db, "France", PlaceType::COUNTRY, None);
        let city = place(&mut db, "Paris", PlaceType::CITY, Some(&country));
        let other = place(&mut db, "Lyon", PlaceType::CITY, Some(&country));
        assert!(located_in(&db, &city, &country).unwrap());
        assert!(!located_in(&db, &city, &other).unwrap());
        assert!(!located_in(&db, &country, &city).unwrap());
        let paris = db.get_place_from_handle(&city).unwrap();
        let names: Vec<String> = get_location_list(&db, &paris, None, "")
            .unwrap()
            .into_iter()
            .map(|(n, _)| n)
            .collect();
        assert_eq!(names, ["Paris", "France"]);
        let main = get_main_location(&db, &paris, None).unwrap();
        assert_eq!(
            main.get(&PlaceType::CITY).map(String::as_str),
            Some("Paris")
        );
        assert_eq!(
            main.get(&PlaceType::COUNTRY).map(String::as_str),
            Some("France")
        );
        assert_eq!(get_locations(&db, &paris).unwrap().len(), 1);
    }
}
