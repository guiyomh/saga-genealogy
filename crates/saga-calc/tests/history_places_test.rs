//! Where the people of a tree lived (`saga_calc::history::places`), on a synthetic tree: no network.

use saga_calc::history::places::{AreaRef, known, tree_areas, visits};
use saga_calc::history::store::Store;
use saga_calc::history::{AreaKind, WORLD};
use saga_calc::tool::normalizeplaces::{WIKIDATA_URL, key};
use saga_db::generic::DbGeneric;
use saga_db::txn::DbTxn;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::family::Family;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::placename::PlaceName;
use saga_model::placeref::PlaceRef;
use saga_model::placetype::PlaceType;
use saga_model::sagatype::SagaType;
use saga_model::url::Url;

fn place(
    db: &mut DbGeneric,
    trans: &mut DbTxn,
    name: &str,
    kind: i32,
    item: &str,
    inside: Option<&str>,
) -> String {
    let mut place = Place::new();
    place.name = PlaceName {
        value: name.to_owned(),
        ..PlaceName::new()
    };
    place.place_type = PlaceType::from_value(kind);
    if !item.is_empty() {
        place.urls.push(Url {
            path: format!("{WIKIDATA_URL}{item}"),
            ..Url::new()
        });
    }
    if let Some(parent) = inside {
        place.placeref_list.push(PlaceRef {
            r#ref: Some(parent.to_owned()),
            ..PlaceRef::new()
        });
    }
    db.add_place(&mut place, trans, true).unwrap()
}

fn event(db: &mut DbGeneric, trans: &mut DbTxn, year: i64, place: &str) -> EventRef {
    let mut event = Event::new();
    if year != 0 {
        event.date.set_yr_mon_day(year, 0, 0, None).unwrap();
    }
    event.place = place.to_owned();
    let handle = db.add_event(&mut event, trans, true).unwrap();
    EventRef {
        r#ref: Some(handle),
        ..EventRef::new()
    }
}

/// Jeanne: born at Laon (Aisne, France, with their items), married at Liège (a flat title), died at a place without a country. Paul: born at Laon too.
fn tree() -> (DbGeneric, String) {
    let mut db = DbGeneric::new();
    let mut trans = db.transaction_begin("setup", false);
    let t = &mut trans;
    let france = place(&mut db, t, "France", PlaceType::COUNTRY, "Q142", None);
    let aisne = place(
        &mut db,
        t,
        "Aisne",
        PlaceType::DEPARTMENT,
        "Q3093",
        Some(&france),
    );
    let laon = place(&mut db, t, "Laon", PlaceType::CITY, "Q134533", Some(&aisne));
    let liege = place(
        &mut db,
        t,
        "Liège, Province de Liège, Belgique",
        PlaceType::UNKNOWN,
        "",
        None,
    );
    let nowhere = place(&mut db, t, "Sainte-Croix", PlaceType::UNKNOWN, "", None);

    let mut jeanne = Person::new();
    jeanne
        .event_ref_list
        .push(event(&mut db, t, 1965, &nowhere));
    jeanne.event_ref_list.push(event(&mut db, t, 1892, &laon));
    // An event without a year tells nothing.
    jeanne.event_ref_list.push(event(&mut db, t, 0, &liege));
    let jeanne_handle = db.add_person(&mut jeanne, t, true).unwrap();
    let mut family = Family::new();
    family.event_ref_list.push(event(&mut db, t, 1913, &liege));
    let family_handle = db.add_family(&mut family, t, true).unwrap();
    jeanne.family_list.push(family_handle);
    db.commit_person(&mut jeanne, t, None);
    let mut paul = Person::new();
    paul.event_ref_list.push(event(&mut db, t, 1890, &laon));
    db.add_person(&mut paul, t, true).unwrap();
    db.transaction_commit(&mut trans).unwrap();
    (db, jeanne_handle)
}

fn name(kind: AreaKind, name: &str) -> AreaRef {
    AreaRef::Name {
        kind,
        name: name.to_owned(),
    }
}

fn item(kind: AreaKind, id: &str, name: &str) -> AreaRef {
    AreaRef::Item {
        id: id.to_owned(),
        kind,
        name: name.to_owned(),
    }
}

#[test]
fn a_person_s_visits_come_from_their_events_and_their_families() {
    let (db, jeanne) = tree();
    let jeanne = db.get_person_from_handle(&jeanne).unwrap();
    let visits = visits(&db, &jeanne).unwrap();
    assert_eq!(
        visits.iter().map(|v| v.year).collect::<Vec<_>>(),
        [1892, 1913]
    );
    assert_eq!(
        visits[0].areas,
        [
            item(AreaKind::Country, "Q142", "France"),
            item(AreaKind::Region, "Q3093", "Aisne")
        ]
    );
    assert_eq!(visits[0].places, ["Q134533", "Q3093", "Q142"]);
    assert_eq!(
        visits[1].areas,
        [
            name(AreaKind::Country, "Belgique"),
            name(AreaKind::Region, "Province de Liège")
        ]
    );
}

fn lines(db: &DbGeneric, resolved: &dyn Fn(&AreaRef) -> Option<String>) -> Vec<(AreaRef, usize)> {
    tree_areas(db, resolved)
        .unwrap()
        .into_iter()
        .map(|line| (line.area, line.people))
        .collect()
}

/// A person with an event at each of `places`.
fn person_at(db: &mut DbGeneric, places: &[&str]) {
    let mut trans = db.transaction_begin("person", false);
    let mut person = Person::new();
    for title in places {
        let handle = place(db, &mut trans, title, PlaceType::UNKNOWN, "", None);
        person
            .event_ref_list
            .push(event(db, &mut trans, 1900, &handle));
    }
    db.add_person(&mut person, &mut trans, true).unwrap();
    db.transaction_commit(&mut trans).unwrap();
}

/// A place put in order and a flat title that name the same area make one line, and a person who has both counts once.
#[test]
fn an_item_and_a_name_are_one_line() {
    let (mut db, jeanne) = tree();
    person_at(&mut db, &["Guise, AISNE, France", "Vervins, Aisne, France"]);
    // Jeanne has Laon, put in order, and now Guise, flat.
    let mut trans = db.transaction_begin("jeanne", false);
    let guise = place(
        &mut db,
        &mut trans,
        "Guise, Aisne, France",
        PlaceType::UNKNOWN,
        "",
        None,
    );
    let mut person = db.get_person_from_handle(&jeanne).unwrap();
    person
        .event_ref_list
        .push(event(&mut db, &mut trans, 1895, &guise));
    db.commit_person(&mut person, &mut trans, None);
    db.transaction_commit(&mut trans).unwrap();
    assert_eq!(
        lines(&db, &|_| None),
        [
            (name(AreaKind::Country, "Belgique"), 1),
            (item(AreaKind::Country, "Q142", "France"), 3),
            (item(AreaKind::Region, "Q3093", "Aisne"), 3),
            (name(AreaKind::Region, "Province de Liège"), 1),
        ]
    );
}

/// A name written otherwise joins the item the tables found it to be.
#[test]
fn a_resolved_name_joins_its_item() {
    let (mut db, _) = tree();
    person_at(&mut db, &["Guise, Aisne, Frankreich"]);
    let resolved = |area: &AreaRef| (area.name() == "Frankreich").then(|| "Q142".to_owned());
    let names = |lines: Vec<(AreaRef, usize)>| -> Vec<String> {
        lines
            .iter()
            .map(|(area, people)| format!("{} {people}", area.name()))
            .collect()
    };
    assert_eq!(
        names(lines(&db, &|_| None)),
        [
            "Belgique 1",
            "France 2",
            "Frankreich 1",
            "Aisne 3",
            "Province de Liège 1"
        ]
    );
    assert_eq!(
        names(lines(&db, &resolved)),
        ["Belgique 1", "France 3", "Aisne 3", "Province de Liège 1"]
    );
}

/// A postal or INSEE code in a title is no country and no region.
#[test]
fn a_code_is_no_area() {
    let mut db = DbGeneric::new();
    person_at(
        &mut db,
        &[
            "Guémené, Morbihan, France (56160)",
            "Urvillers, 02691 Aisne, France",
        ],
    );
    assert_eq!(
        lines(&db, &|_| None),
        [
            (name(AreaKind::Country, "France"), 1),
            (name(AreaKind::Region, "Aisne"), 1),
            (name(AreaKind::Region, "Morbihan"), 1),
        ]
    );
}

#[test]
fn the_areas_of_a_tree_count_their_people() {
    let (db, _) = tree();
    assert_eq!(
        lines(&db, &|_| None),
        [
            (name(AreaKind::Country, "Belgique"), 1),
            (item(AreaKind::Country, "Q142", "France"), 2),
            (item(AreaKind::Region, "Q3093", "Aisne"), 2),
            (name(AreaKind::Region, "Province de Liège"), 1),
        ]
    );
}

#[test]
fn the_tables_say_what_is_missing() {
    let (db, jeanne) = tree();
    let jeanne = db.get_person_from_handle(&jeanne).unwrap();
    let visits = visits(&db, &jeanne).unwrap();
    let mut store = Store::in_memory().unwrap();
    // Nothing was ever asked: everything is missing, the world first.
    let all = known(&store, &visits).unwrap();
    assert_eq!(all.missing.len(), 5);
    assert_eq!(all.missing[0], AreaRef::world());
    assert_eq!(all.asked_at, None);
    assert_eq!(all.stops[0].areas, ["Q142", "Q3093"]);
    assert!(all.stops[1].areas.is_empty());

    store.save_area(WORLD, AreaKind::World, &[], 50).unwrap();
    store.save_area("Q142", AreaKind::Country, &[], 40).unwrap();
    store
        .save_failure("Q3093", AreaKind::Region, "too heavy", 60)
        .unwrap();
    store
        .save_name(AreaKind::Country, &key("Belgique"), Some("Q31"), 60)
        .unwrap();
    store
        .save_name(AreaKind::Region, &key("Province de Liège"), None, 60)
        .unwrap();
    let some = known(&store, &visits).unwrap();
    // The failed region and the country that was found but not asked are left; the name that is no region is not.
    assert_eq!(
        some.missing,
        [
            item(AreaKind::Region, "Q3093", "Aisne"),
            name(AreaKind::Country, "Belgique")
        ]
    );
    assert_eq!(some.asked_at, Some(40));
    assert_eq!(some.stops[1].areas, ["Q31"]);
    assert_eq!(some.names["Q31"], "Belgique");
}

/// A real answer of Wikidata's query service to `wars_query("Q142")`, read on 2026-12-26 and cut down to five wars (`tests/data/history-wars-Q142.json`; Wikidata's content is CC0).
#[test]
fn a_real_answer_is_read() {
    use saga_calc::history::Category;
    use saga_calc::history::wikidata::parse_events;
    let text = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/history-wars-Q142.json"),
    )
    .unwrap();
    let answer: serde_json::Value = serde_json::from_str(&text).unwrap();
    let found = parse_events(&answer, Category::War);
    let of_note: Vec<(&str, &str, i64, i64, i64)> = found
        .iter()
        .map(|f| &f.event)
        .filter(|e| e.of_note())
        .map(|e| {
            (
                e.id.as_str(),
                e.label_fr.as_str(),
                e.start.year,
                e.end_year(),
                e.battles,
            )
        })
        .collect();
    // The American Civil War has one battle in France (off Cherbourg) and the Crusades last two centuries: neither is a war of France.
    assert_eq!(
        of_note,
        [
            ("Q361", "Première Guerre mondiale", 1914, 1918, 122),
            ("Q362", "Seconde Guerre mondiale", 1939, 1945, 66),
            ("Q46083", "guerre franco-allemande de 1870", 1870, 1871, 55),
        ]
    );
    assert_eq!(found.len(), 5);
    let war = &found.iter().find(|f| f.event.id == "Q46083").unwrap().event;
    assert_eq!(war.parents, ["Q154705"]);
    assert_eq!((war.start.month, war.start.day), (7, 19));
}
