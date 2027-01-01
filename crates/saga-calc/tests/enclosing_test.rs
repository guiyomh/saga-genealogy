//! Where a place is on a map (`saga_calc::enclosing`), a Saga addition, on invented places.

use saga_calc::enclosing::locate;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::place::Place;
use saga_model::placeref::PlaceRef;
use saga_model::placetype::PlaceType;
use saga_model::sagatype::SagaType;

const HERE: (&str, &str) = ("47.1", "-1.8");

fn add(db: &mut DbGeneric, kind: i32, at: Option<(&str, &str)>, within: &str) -> Handle {
    let mut place = Place::new();
    place.place_type = PlaceType::from_value(kind);
    if let Some((lat, long)) = at {
        place.lat = lat.to_owned();
        place.long = long.to_owned();
    }
    place.placeref_list.extend(reference(within));
    db.with_txn("place", |db, trans| db.add_place(&mut place, trans, true))
        .unwrap()
}

fn reference(within: &str) -> Option<PlaceRef> {
    (!within.is_empty()).then(|| {
        let mut reference = PlaceRef::new();
        reference.r#ref = Some(within.to_owned());
        reference
    })
}

fn located(db: &DbGeneric, place: &str) -> Option<Handle> {
    locate(db, place).map(|l| l.handle)
}

#[test]
fn a_hamlet_without_coordinates_is_at_its_commune() {
    let mut db = DbGeneric::new();
    let commune = add(&mut db, PlaceType::MUNICIPALITY, Some(HERE), "");
    let parish = add(&mut db, PlaceType::PARISH, None, &commune);
    let hamlet = add(&mut db, PlaceType::HAMLET, None, &parish);
    let found = locate(&db, &hamlet).unwrap();
    assert_eq!(found.handle, commune);
    assert_eq!((found.lat, found.long), (47.1, -1.8));
}

#[test]
fn its_own_coordinates_come_first() {
    let mut db = DbGeneric::new();
    let commune = add(&mut db, PlaceType::MUNICIPALITY, Some(HERE), "");
    let hamlet = add(&mut db, PlaceType::HAMLET, Some(("47.2", "-1.7")), &commune);
    assert_eq!(located(&db, &hamlet), Some(hamlet));
}

/// The centre of a department says nothing of where a commune is; a department with an event of its own is still on the map.
#[test]
fn a_department_stands_for_itself_alone() {
    let mut db = DbGeneric::new();
    let department = add(&mut db, PlaceType::DEPARTMENT, Some(HERE), "");
    let commune = add(&mut db, PlaceType::MUNICIPALITY, None, &department);
    let hamlet = add(&mut db, PlaceType::HAMLET, None, &commune);
    assert_eq!(located(&db, &commune), None);
    assert_eq!(located(&db, &hamlet), None);
    assert_eq!(located(&db, &department), Some(department.clone()));
}

/// Merging two hamlets, one placed in the department and the other in the commune, leaves both around it.
#[test]
fn a_commune_listed_after_the_department_is_found() {
    let mut db = DbGeneric::new();
    let department = add(&mut db, PlaceType::DEPARTMENT, Some(("47.3", "-1.6")), "");
    let commune = add(&mut db, PlaceType::MUNICIPALITY, Some(HERE), &department);
    let hamlet = add(&mut db, PlaceType::HAMLET, None, &department);
    let mut merged = db.get_place_from_handle(&hamlet).unwrap();
    merged.placeref_list.extend(reference(&commune));
    db.with_txn("merge", |db, trans| {
        db.commit_place(&mut merged, trans, None);
        Ok::<_, saga_db::DbError>(())
    })
    .unwrap();
    assert_eq!(located(&db, &hamlet), Some(commune));
}

#[test]
fn places_that_enclose_each_other_end_the_search() {
    let mut db = DbGeneric::new();
    let a = add(&mut db, PlaceType::HAMLET, None, "");
    let b = add(&mut db, PlaceType::HAMLET, None, &a);
    let mut first = db.get_place_from_handle(&a).unwrap();
    first.placeref_list.extend(reference(&b));
    db.with_txn("loop", |db, trans| {
        db.commit_place(&mut first, trans, None);
        Ok::<_, saga_db::DbError>(())
    })
    .unwrap();
    assert_eq!(located(&db, &a), None);
    assert_eq!(located(&db, ""), None);
}
