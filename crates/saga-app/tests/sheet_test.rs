//! The person sheet (`saga_app::sheet`) on Gramps' example.gramps, whose home person is I0044, Lewis Anderson Garner.

mod common;

use common::example_db;
use saga_app::sheet::{PersonSheet, Sourcing, sourcing_of};
use saga_db::DbGeneric;

fn sheet(db: &DbGeneric, gramps_id: &str) -> PersonSheet {
    let person = db.get_person_from_gramps_id(gramps_id).unwrap().unwrap();
    PersonSheet::build(db, person.handle.as_deref().unwrap()).unwrap()
}

/// The home person's sheet: name, Sosa 1, names, vital events and their sourcing, events by date with citations, associations, media, notes, parents with siblings, unions with children.
#[test]
fn home_person_sheet() {
    saga_app::i18n::init_language("en_US");
    let db = example_db();
    let s = sheet(&db, "I0044");
    assert_eq!(s.card.name, "Garner von Zieliński, Lewis Anderson Sr");
    assert_eq!(s.card.years, "1855–1911");
    assert_eq!(s.gender_name, "male");
    assert_eq!(s.sosa.as_ref().map(|s| s.number), Some(1));
    assert_eq!(s.relationship, None);

    let names: Vec<(&str, &str, bool)> = s
        .names
        .iter()
        .map(|n| (n.type_name.as_str(), n.name.as_str(), n.primary))
        .collect();
    assert_eq!(
        names,
        [
            (
                "Birth Name",
                "Garner von Zieliński, Lewis Anderson Sr",
                true
            ),
            ("Also Known As", "Garner, Louis", false),
            ("Other Name", "Garner, Louie", false),
        ]
    );

    let vitals: Vec<(&str, &str, &str)> = s
        .vitals
        .iter()
        .map(|v| {
            (
                v.kind.as_str(),
                v.event.date.as_str(),
                v.event.place.as_str(),
            )
        })
        .collect();
    assert_eq!(
        vitals,
        [
            ("Birth", "1855-06-21", "Great Falls, MT, USA"),
            ("Death", "1911-06-28", "Twin Falls, Twin Falls, ID, USA"),
            ("Burial", "1911-07-01", "Twin Falls, Twin Falls, ID, USA"),
        ]
    );
    assert_eq!(s.sourcing, Sourcing::Partial);
    let birth = &s.vitals[0].event;
    assert_eq!(
        birth
            .citations
            .iter()
            .map(|c| c.confidence)
            .collect::<Vec<_>>(),
        [3, 2]
    );
    assert_eq!(birth.citations[1].text, "All possible citations, page 17");

    let events: Vec<&str> = s.events.iter().map(|e| e.type_name.as_str()).collect();
    assert_eq!(events, ["Birth", "Marriage", "Death", "Burial"]);
    assert!(
        s.events
            .windows(2)
            .all(|w| w[0].sort_value <= w[1].sort_value)
    );
    assert!(s.events.iter().all(|e| e.role.is_none()));

    assert_eq!(s.associations.len(), 1);
    assert_eq!(s.associations[0].relation, "Godfather");
    assert_eq!(s.associations[0].person.name, "Garner, Anderson");
    assert_eq!(s.media.len(), 2);
    assert_eq!(s.notes.len(), 4);

    assert_eq!(s.parents.len(), 1);
    let parents = &s.parents[0];
    assert_eq!(parents.father.as_ref().unwrap().name, "Garner, Robert W.");
    assert_eq!(
        parents.mother.as_ref().unwrap().name,
        "Zieliński, Phoebe Emily"
    );
    assert_eq!(parents.marriage, "1849-10-04, Paragould, Greene, AR, USA");
    assert_eq!(parents.siblings.len(), 11);
    assert!(parents.siblings.iter().all(|c| c.handle != s.card.handle));

    assert_eq!(s.unions.len(), 1);
    let union = &s.unions[0];
    assert_eq!(
        union.spouse.as_ref().unwrap().name,
        "Martel, Luella Jacques"
    );
    assert_eq!(union.relationship, "Married");
    assert_eq!(union.marriage, "1875-04-01, Paragould, Greene, AR, USA");
    assert_eq!(union.children[0].name, "Garner, Eugene Stanley");
}

/// The parents of the home person are Sosa 2 and 3; a child is no ancestor, and is the home person's son.
#[test]
fn sosa_and_relationship() {
    saga_app::i18n::init_language("en_US");
    let db = example_db();
    let home = sheet(&db, "I0044");
    let parents = &home.parents[0];
    let father = PersonSheet::build(&db, &parents.father.as_ref().unwrap().handle).unwrap();
    let mother = PersonSheet::build(&db, &parents.mother.as_ref().unwrap().handle).unwrap();
    assert_eq!(father.sosa.as_ref().map(|s| s.number), Some(2));
    assert_eq!(mother.sosa.as_ref().map(|s| s.number), Some(3));
    assert_eq!(father.sosa.unwrap().of.name, home.card.name);
    let child = PersonSheet::build(&db, &home.unions[0].children[0].handle).unwrap();
    assert_eq!(child.sosa, None);
    let (relationship, of) = child.relationship.unwrap();
    assert_eq!(relationship, "son");
    assert_eq!(of.handle, home.card.handle);
}

/// Every person of example.gramps has a sheet; an event names its other participants with their role, never the person.
#[test]
fn every_sheet_builds() {
    saga_app::i18n::init_language("en_US");
    let db = example_db();
    let mut with_participants = 0;
    for handle in db.get_person_handles() {
        let s = PersonSheet::build(&db, &handle).unwrap();
        assert_eq!(s.card.handle, handle);
        for event in &s.events {
            assert!(event.participants.iter().all(|(p, _)| p.handle != handle));
            if !event.participants.is_empty() {
                with_participants += 1;
            }
        }
    }
    assert!(with_participants > 0);
}

/// Civil status sourcing: complete when every vital event has a citation, partial when some have, none otherwise.
#[test]
fn sourcing() {
    saga_app::i18n::init_language("en_US");
    let db = example_db();
    let s = sheet(&db, "I0044");
    let cited = &s.vitals[0].event;
    let uncited = &s.vitals[1].event;
    assert_eq!(sourcing_of([cited]), Sourcing::Complete);
    assert_eq!(sourcing_of([cited, uncited]), Sourcing::Partial);
    assert_eq!(sourcing_of([uncited]), Sourcing::None);
    assert_eq!(sourcing_of([]), Sourcing::None);
}
