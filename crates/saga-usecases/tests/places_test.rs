//! Several places at once (`saga_usecases::places`), on invented places.

use saga_db::DbGeneric;
use saga_db::dbconst::ObjKey;
use saga_model::baseobj::Handle;
use saga_model::event::Event;
use saga_model::place::Place;
use saga_model::placename::PlaceName;
use saga_model::placeref::PlaceRef;
use saga_model::placetype::PlaceType;
use saga_model::sagatype::SagaType;
use saga_usecases::edit::SaveError;
use saga_usecases::places::{self, Choice, Uses};

fn add(db: &mut DbGeneric, name: &str, kind: i32, parent: Option<&Handle>) -> Handle {
    let mut place = Place::new();
    place.name = PlaceName {
        value: name.to_owned(),
        ..PlaceName::new()
    };
    place.place_type = PlaceType::from_value(kind);
    place.placeref_list = parent
        .map(|p| PlaceRef {
            r#ref: Some(p.clone()),
            ..PlaceRef::default()
        })
        .into_iter()
        .collect();
    db.with_txn("add", |db, trans| db.add(&mut place, trans, true))
        .unwrap()
}

fn event_at(db: &mut DbGeneric, place: &Handle) -> Handle {
    let mut event = Event::new();
    event.place = place.clone();
    db.with_txn("add", |db, trans| db.add(&mut event, trans, true))
        .unwrap()
}

struct Tree {
    db: DbGeneric,
    country: Handle,
    town: Handle,
    flat: Handle,
    other: Handle,
    unused: Handle,
    events: Vec<Handle>,
}

/// France › Valbrune (one event), "Valbrune, 88, France" (two events), "VALBRUNE" (one event, with coordinates and a code), "?" (nothing).
fn tree() -> Tree {
    let mut db = DbGeneric::new();
    let country = add(&mut db, "France", PlaceType::COUNTRY, None);
    let town = add(&mut db, "Valbrune", PlaceType::UNKNOWN, Some(&country));
    let flat = add(&mut db, "Valbrune, 88, France", PlaceType::UNKNOWN, None);
    let other = add(&mut db, "VALBRUNE", PlaceType::MUNICIPALITY, None);
    let mut place = db.get_place_from_handle(&other).unwrap();
    place.lat = "46.1".into();
    place.long = "1.8".into();
    place.code = "88104".into();
    db.with_txn("edit", |db, trans| {
        db.commit(&mut place, trans, None);
        Ok::<_, saga_db::DbError>(())
    })
    .unwrap();
    let unused = add(&mut db, "?", PlaceType::UNKNOWN, None);
    let events = [&town, &flat, &flat, &other]
        .map(|p| event_at(&mut db, p))
        .to_vec();
    Tree {
        db,
        country,
        town,
        flat,
        other,
        unused,
        events,
    }
}

/// What the places chosen allow: only those that nothing uses are deleted, a country is used by what it contains, and a place is not merged with one that contains it.
#[test]
fn what_can_be_done() {
    let t = tree();
    assert_eq!(Uses::of(&t.db, &t.flat).text(), "2 events");
    assert_eq!(Uses::of(&t.db, &t.country).text(), "contains 1 place");
    assert_eq!(Uses::of(&t.db, &t.unused).text(), "nothing");
    let choice = Choice::of(&t.db, &[t.flat.clone(), t.unused.clone(), t.other.clone()]);
    assert_eq!(choice.unused, std::slice::from_ref(&t.unused));
    assert_eq!(choice.used, [t.flat.clone(), t.other.clone()]);
    assert!(choice.can_merge());
    assert!(!Choice::of(&t.db, &[t.country.clone(), t.town.clone()]).can_merge());
    assert!(!Choice::of(&t.db, std::slice::from_ref(&t.flat)).can_merge());
}

/// Three places become one, in one transaction: the events follow, the place kept takes the type, the code and the coordinates it lacks, the names that go become other names; one Undo takes it all back.
#[test]
fn merge_several() {
    let mut t = tree();
    let all = [t.town.clone(), t.flat.clone(), t.other.clone()];
    assert_eq!(places::best(&t.db, &all).as_ref(), Some(&t.other));
    let preview = places::merged(&t.db, &t.town, &all, true).unwrap();
    places::merge(&mut t.db, &t.town, &all, true).unwrap();
    let kept = t.db.get_place_from_handle(&t.town).unwrap();
    assert_eq!(kept.name.value, "Valbrune");
    assert_eq!(kept.place_type.value(), PlaceType::MUNICIPALITY);
    assert_eq!(
        (kept.code.as_str(), kept.lat.as_str(), kept.long.as_str()),
        ("88104", "46.1", "1.8")
    );
    let names =
        |p: &Place| -> Vec<String> { p.alt_names.iter().map(|n| n.value.clone()).collect() };
    assert_eq!(names(&kept), ["Valbrune, 88, France", "VALBRUNE"]);
    assert_eq!(names(&preview), names(&kept));
    assert_eq!(kept.placeref_list.len(), 1);
    assert_eq!(Uses::of(&t.db, &t.town).events, 4);
    for event in &t.events {
        assert_eq!(t.db.get_event_from_handle(event).unwrap().place, t.town);
    }
    assert!(!t.db.has_handle(ObjKey::Place, &t.flat));
    assert!(!t.db.has_handle(ObjKey::Place, &t.other));
    assert!(t.db.undo().unwrap());
    assert_eq!(Uses::of(&t.db, &t.flat).events, 2);
    let back = t.db.get_place_from_handle(&t.town).unwrap();
    assert!(back.alt_names.is_empty() && back.lat.is_empty());
}

/// The names that go are left out when asked.
#[test]
fn merge_without_the_names() {
    let mut t = tree();
    let all = [t.town.clone(), t.flat.clone()];
    places::merge(&mut t.db, &t.town, &all, false).unwrap();
    let kept = t.db.get_place_from_handle(&t.town).unwrap();
    assert!(kept.alt_names.is_empty());
}

/// A place is not merged with one that contains it, which would put it inside itself.
#[test]
fn merge_refuses_nested_places() {
    let mut t = tree();
    let both = [t.country.clone(), t.town.clone()];
    assert!(matches!(
        places::merge(&mut t.db, &t.town, &both, true),
        Err(SaveError::Dialog { .. })
    ));
    assert!(t.db.has_handle(ObjKey::Place, &t.country));
}

/// Only the places that nothing uses are deleted, whatever was asked.
#[test]
fn delete_the_unused() {
    let mut t = tree();
    let asked = [t.unused.clone(), t.flat.clone(), t.country.clone()];
    let message = places::delete_unused(&mut t.db, &asked).unwrap();
    assert_eq!(message.as_deref(), Some("Delete the place “?”"));
    assert!(!t.db.has_handle(ObjKey::Place, &t.unused));
    assert!(t.db.has_handle(ObjKey::Place, &t.flat));
    assert!(t.db.has_handle(ObjKey::Place, &t.country));
    assert_eq!(places::delete_unused(&mut t.db, &asked[1..]).unwrap(), None);
    assert!(t.db.undo().unwrap());
    assert!(t.db.has_handle(ObjKey::Place, &t.unused));
}

/// Places are put in another, but not in themselves nor in what they contain; what is dated is left to the editor.
#[test]
fn put_in_a_place() {
    let mut t = tree();
    let asked = [t.flat.clone(), t.other.clone()];
    let offered: Vec<Handle> = places::parents(&t.db, &asked)
        .into_iter()
        .map(|(h, _)| h)
        .collect();
    assert_eq!(
        offered,
        [t.country.clone(), t.town.clone(), t.unused.clone()]
    );
    places::place_in(&mut t.db, &t.town, &asked).unwrap();
    assert_eq!(Uses::of(&t.db, &t.town).places, 2);
    // The country now contains them all: it cannot go under one of them.
    assert!(places::place_in(&mut t.db, &t.flat, std::slice::from_ref(&t.country)).is_err());
    assert!(places::parents(&t.db, std::slice::from_ref(&t.country)).len() == 1);
    assert!(t.db.undo().unwrap());
    assert_eq!(Uses::of(&t.db, &t.town).places, 0);

    let mut place = t.db.get_place_from_handle(&t.town).unwrap();
    place.placeref_list[0].date = saga_date::Date::from_ymd(1800, 1, 1);
    t.db.with_txn("edit", |db, trans| {
        db.commit(&mut place, trans, None);
        Ok::<_, saga_db::DbError>(())
    })
    .unwrap();
    assert!(Choice::of(&t.db, std::slice::from_ref(&t.town)).dated);
    assert!(places::place_in(&mut t.db, &t.country, std::slice::from_ref(&t.town)).is_err());
}

/// Places said to be different are not proposed together again, until the user asks for them.
#[test]
fn different_places_are_remembered() {
    let mut t = tree();
    let alike = places::alike(&t.db).unwrap();
    assert_eq!(alike.len(), 1);
    let mut handles = alike[0].handles.clone();
    handles.sort();
    let mut expected = vec![t.town.clone(), t.flat.clone(), t.other.clone()];
    expected.sort();
    assert_eq!(handles, expected);

    places::set_distinct(&mut t.db, &[t.town.clone(), t.flat.clone()]);
    let left = places::alike(&t.db).unwrap();
    assert!(
        left.iter()
            .all(|a| !(a.handles.contains(&t.town) && a.handles.contains(&t.flat)))
    );
    places::set_distinct(&mut t.db, &expected);
    assert!(places::alike(&t.db).unwrap().is_empty());
    assert_eq!(places::distinct(&t.db).len(), 2);

    // A place that is gone takes its groups with it.
    places::merge(&mut t.db, &t.town, &[t.town.clone(), t.flat.clone()], true).unwrap();
    assert_eq!(places::distinct(&t.db).len(), 1);

    places::forget_distinct(&mut t.db);
    assert_eq!(places::alike(&t.db).unwrap().len(), 1);
}
