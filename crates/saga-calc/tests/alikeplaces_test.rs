//! The places that look like the same one (`saga_calc::tool::alikeplaces`), on invented places.

use saga_calc::tool::alikeplaces::find;
use saga_db::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::place::Place;
use saga_model::placename::PlaceName;
use saga_model::placeref::PlaceRef;
use saga_model::placetype::PlaceType;
use saga_model::sagatype::SagaType;

/// Add a place, of a type, in another place.
fn add(db: &mut DbGeneric, name: &str, kind: i32, parent: Option<&Handle>) -> Handle {
    add_at(db, name, kind, parent, ("", ""))
}

fn add_at(
    db: &mut DbGeneric,
    name: &str,
    kind: i32,
    parent: Option<&Handle>,
    (lat, long): (&str, &str),
) -> Handle {
    let mut place = Place::new();
    place.name = PlaceName {
        value: name.to_owned(),
        ..PlaceName::new()
    };
    place.place_type = PlaceType::from_value(kind);
    place.lat = lat.to_owned();
    place.long = long.to_owned();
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

/// The groups found, by the names of their places, each sorted, with a "~" before those with a letter of difference.
fn groups(db: &DbGeneric) -> Vec<String> {
    find(db, &[])
        .unwrap()
        .into_iter()
        .map(|alike| {
            let mut names: Vec<String> = alike
                .handles
                .iter()
                .map(|h| db.get_place_from_handle(h).unwrap().name.value)
                .collect();
            names.sort();
            format!("{}{}", if alike.slip { "~" } else { "" }, names.join(" = "))
        })
        .collect()
}

fn flat(names: &[&str]) -> Vec<String> {
    let mut db = DbGeneric::new();
    for name in names {
        add(&mut db, name, PlaceType::UNKNOWN, None);
    }
    groups(&db)
}

const NONE: [&str; 0] = [];

/// Capitals, accents, dashes, brackets, "St", and what follows the name do not make two places.
#[test]
fn written_otherwise() {
    assert_eq!(
        flat(&[
            "Valbrune, 88104, Haute-Vière, France",
            "VALBRUNE (Haute-Viere)",
            "valbrune",
            "Valbrune (88)",
            "Saint-Orlin-des-Prés, Haute-Vière, France",
            "St Orlin des Prés, 88",
            "Montelle, Haute-Vière",
        ]),
        [
            "Saint-Orlin-des-Prés, Haute-Vière, France = St Orlin des Prés, 88",
            "VALBRUNE (Haute-Viere) = Valbrune (88) = Valbrune, 88104, Haute-Vière, France = valbrune",
        ]
    );
}

/// A flat place finds the one already in a hierarchy, by what encloses it.
#[test]
fn flat_and_in_a_hierarchy() {
    let mut db = DbGeneric::new();
    let france = add(&mut db, "France", PlaceType::COUNTRY, None);
    let vière = add(&mut db, "Haute-Vière", PlaceType::DEPARTMENT, Some(&france));
    add(&mut db, "Valbrune", PlaceType::MUNICIPALITY, Some(&vière));
    add(&mut db, "Valbrune, Haute-Vière", PlaceType::UNKNOWN, None);
    add(
        &mut db,
        "Valbrune, Basse-Orle, France",
        PlaceType::UNKNOWN,
        None,
    );
    assert_eq!(groups(&db), ["Valbrune = Valbrune, Haute-Vière"]);
}

/// The same name elsewhere is another place: another department, another town around, another type, too far away, or one inside the other.
#[test]
fn same_name_elsewhere() {
    assert_eq!(flat(&["Marnay, 86", "Marnay, 70150"]), NONE);
    assert_eq!(
        flat(&["Marnay, Vienne, France", "Marnay, Haute-Saône, France"]),
        NONE
    );
    assert_eq!(
        flat(&["Le Moulin, Valbrune, Vière", "Le Moulin, Corvanne, Vière"]),
        NONE
    );
    let mut db = DbGeneric::new();
    let country = add(&mut db, "Luxembourg", PlaceType::COUNTRY, None);
    add(&mut db, "Luxembourg", PlaceType::UNKNOWN, Some(&country));
    add(&mut db, "Vienne", PlaceType::DEPARTMENT, None);
    add(&mut db, "Vienne", PlaceType::CITY, None);
    add_at(&mut db, "Marnay", PlaceType::CITY, None, ("46.4", "0.3"));
    add_at(&mut db, "Marnay", PlaceType::TOWN, None, ("47.3", "5.8"));
    assert_eq!(groups(&db), NONE);
}

/// A name alone that could be either of two places is proposed with neither.
#[test]
fn a_doubt_is_left_out() {
    let two = ["Marnay, Vienne", "Marnay, Haute-Saône"];
    assert_eq!(flat(&[two[0], two[1], "Marnay"]), NONE);
    assert_eq!(flat(&[two[0], "Marnay"]), ["Marnay = Marnay, Vienne"]);
    assert_eq!(
        flat(&[two[0], two[1], "Marnay", "MARNAY"]),
        ["MARNAY = Marnay"]
    );
}

/// One letter of difference is proposed for a long name, when something around is the same, never for a number.
#[test]
fn one_letter() {
    assert_eq!(
        flat(&["Valbrune, 88, Haute-Vière, France", "Valbrunne, France"]),
        ["~Valbrune, 88, Haute-Vière, France = Valbrunne, France"]
    );
    // Each agrees with the one that says the most, though not with the other.
    assert_eq!(
        flat(&[
            "Valbrune, 88, Haute-Vière, France",
            "VALBRUNE (Haute-Vière)",
            "Valbrunne, France"
        ]),
        ["~VALBRUNE (Haute-Vière) = Valbrune, 88, Haute-Vière, France = Valbrunne, France"]
    );
    assert_eq!(flat(&["Valbrune, Vière", "Valbrunne"]), NONE);
    assert_eq!(flat(&["Rouans, France", "Rouens, France"]), NONE);
    assert_eq!(
        flat(&["12 rue Haute, Valbrune", "13 rue Haute, Valbrune"]),
        NONE
    );
}
