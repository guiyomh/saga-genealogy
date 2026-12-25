//! "Correct the names", a Saga addition (`saga_calc::tool::normalizenames`), on synthetic names.

use saga_calc::tool::normalizenames::{Case, Excluded, Options, Part, apply, find, write_as};
use saga_db::generic::DbGeneric;
use saga_model::name::Name;
use saga_model::person::Person;
use saga_model::surname::Surname;

#[test]
fn a_surname_takes_its_capitals() {
    for (before, after) in [
        ("MOREAU", "Moreau"),
        ("moreau", "Moreau"),
        ("LEFÈVRE-DUBOIS", "Lefèvre-Dubois"),
        ("ÉTIENNE", "Étienne"),
        ("LE GOFF", "Le Goff"),
        ("DE LA TOUR", "de La Tour"),
        ("DU BELLAY", "Du Bellay"),
        ("D'ARTAGNAN", "d'Artagnan"),
        ("D’ARTAGNAN", "d’Artagnan"),
        ("O'BRIEN", "O'Brien"),
        ("MARTIN DIT PETIT", "Martin dit Petit"),
        ("VAN DER MEER", "van der Meer"),
        // Written with care already.
        ("McDonald", "McDonald"),
        ("du Bellay", "du Bellay"),
        ("de MOREAU", "de Moreau"),
        ("", ""),
        ("?", "?"),
    ] {
        assert_eq!(write_as(before, Part::Surname, Case::Capital), after);
        // A second run changes nothing.
        assert_eq!(write_as(after, Part::Surname, Case::Capital), after);
    }
}

#[test]
fn given_names_take_their_capitals() {
    for (before, after) in [
        ("JEAN BAPTISTE", "Jean Baptiste"),
        ("marie-anne", "Marie-Anne"),
        ("HÉLÈNE", "Hélène"),
        ("LOUIS XIV", "Louis XIV"),
        ("J. P.", "J. P."),
    ] {
        assert_eq!(write_as(before, Part::Given, Case::Capital), after);
    }
}

#[test]
fn the_other_cases() {
    assert_eq!(write_as("Lefèvre", Part::Surname, Case::Upper), "LEFÈVRE");
    assert_eq!(write_as("ÉMILE", Part::Given, Case::Lower), "émile");
    assert_eq!(write_as("mOrEAU", Part::Surname, Case::Keep), "mOrEAU");
}

fn person(db: &mut DbGeneric, prefix: &str, surname: &str, given: &str, call: &str) -> String {
    let mut name = Name::new();
    name.first_name = given.into();
    name.call = call.into();
    let mut family = Surname::new();
    family.surname = surname.into();
    family.prefix = prefix.into();
    name.surname_list = vec![family];
    let mut person = Person::new();
    person.alternate_names = vec![name.clone()];
    person.primary_name = name;
    db.with_txn("person", |db, trans| db.add(&mut person, trans, true))
        .unwrap()
}

/// The preview groups the people by writing and writes nothing; what is left out stays, with its call name; the rest goes in one change that undo takes back.
#[test]
fn the_changes_kept_are_written_in_one_transaction() {
    let mut db = DbGeneric::new();
    let a = person(&mut db, "", "MOREAU", "JEAN BAPTISTE", "BAPTISTE");
    let b = person(&mut db, "DE", "MOREAU", "ANNE", "ANNE");
    let c = person(&mut db, "", "Petit", "Rose", "");
    let options = Options::default();
    let read = |db: &DbGeneric, handle: &str| {
        let person = db.get_person_from_handle(handle).unwrap();
        let text = |n: &Name| {
            let s = &n.surname_list[0];
            format!("{}|{}|{}|{}", s.prefix, s.surname, n.first_name, n.call)
        };
        assert_eq!(text(&person.primary_name), text(&person.alternate_names[0]));
        text(&person.primary_name)
    };

    let changes: Vec<(Part, String, String, usize)> = find(&db, options)
        .unwrap()
        .into_iter()
        .map(|c| (c.part, c.before, c.after, c.people))
        .collect();
    let change = |part, before: &str, after: &str, people| {
        (part, before.to_owned(), after.to_owned(), people)
    };
    assert_eq!(
        changes,
        vec![
            change(Part::Surname, "DE", "de", 1),
            change(Part::Surname, "MOREAU", "Moreau", 2),
            change(Part::Given, "ANNE", "Anne", 1),
            change(Part::Given, "JEAN BAPTISTE", "Jean Baptiste", 1),
        ]
    );
    assert_eq!(read(&db, &a), "|MOREAU|JEAN BAPTISTE|BAPTISTE");

    let excluded = Excluded::from([(Part::Given, "ANNE".to_owned())]);
    assert_eq!(apply(&mut db, options, &excluded, "names").unwrap(), 2);
    assert_eq!(read(&db, &a), "|Moreau|Jean Baptiste|Baptiste");
    assert_eq!(read(&db, &b), "de|Moreau|ANNE|ANNE");
    assert_eq!(read(&db, &c), "|Petit|Rose|");
    assert_eq!(find(&db, options).unwrap().len(), 1);

    db.undo().unwrap();
    assert_eq!(read(&db, &a), "|MOREAU|JEAN BAPTISTE|BAPTISTE");
    assert_eq!(read(&db, &b), "DE|MOREAU|ANNE|ANNE");

    // In capitals, a prefix stays as it is.
    let upper = Options {
        surname: Case::Upper,
        given: Case::Keep,
    };
    assert_eq!(apply(&mut db, upper, &Excluded::new(), "names").unwrap(), 1);
    assert_eq!(read(&db, &c), "|PETIT|Rose|");
}
