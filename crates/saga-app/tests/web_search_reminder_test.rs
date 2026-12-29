//! What the panel "Search on other sites…" recalls of a person (`saga_app::search::web_search_reminder`), on an invented family.

use saga_app::search::web_search_reminder::{Reminder, reminder, who};
use saga_calc::websearch::{Scope, subjects};
use saga_date::Modifier;
use saga_db::DbGeneric;
use saga_db::txn::DbTxn;
use saga_model::childref::ChildRef;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;
use saga_model::surname::Surname;

fn event(
    db: &mut DbGeneric,
    t: &mut DbTxn,
    kind: i32,
    (year, month, day): (i64, i64, i64),
    modifier: Modifier,
) -> EventRef {
    let mut event = Event::new();
    event.r#type = EventType::from_value(kind);
    event.date.set_yr_mon_day(year, month, day, None).unwrap();
    event.date.set_modifier(modifier);
    EventRef {
        r#ref: Some(db.add_event(&mut event, t, true).unwrap()),
        ..EventRef::new()
    }
}

fn person(first: &str, surname: &str, gender: saga_model::person::Gender) -> Person {
    let mut person = Person::new();
    person.primary_name.first_name = first.to_owned();
    person.primary_name.surname_list = vec![Surname {
        surname: surname.to_owned(),
        ..Surname::new()
    }];
    person.set_gender(gender);
    person
}

/// Paul Roy, born on 9 May 1837, married on 4 June 1867 to Rose Gautier, dead after 1920; the son of Émile Roy and Anne Petit.
fn tree() -> (DbGeneric, Person) {
    let mut db = DbGeneric::new();
    let mut trans = db.transaction_begin("setup", false);
    let t = &mut trans;
    let mut add = |db: &mut DbGeneric, first, surname, gender| {
        let mut person = person(first, surname, gender);
        db.add_person(&mut person, t, true).unwrap()
    };
    let father = add(&mut db, "Émile", "Roy", Person::MALE);
    let mother = add(&mut db, "Anne", "Petit", Person::FEMALE);
    let wife = add(&mut db, "Rose", "Gautier", Person::FEMALE);
    let mut paul = person("Paul", "Roy", Person::MALE);
    paul.event_ref_list = vec![
        event(&mut db, t, EventType::BIRTH, (1837, 5, 9), Modifier::None),
        event(&mut db, t, EventType::DEATH, (1920, 0, 0), Modifier::After),
    ];
    paul.birth_ref_index = 0;
    paul.death_ref_index = 1;
    let paul = db.add_person(&mut paul, t, true).unwrap();

    let mut parents = Family::new();
    parents.father_handle = Some(father);
    parents.mother_handle = Some(mother);
    parents.child_ref_list = vec![ChildRef {
        r#ref: Some(paul.clone()),
        ..ChildRef::new()
    }];
    let parents = db.add_family(&mut parents, t, true).unwrap();
    let mut union = Family::new();
    union.father_handle = Some(paul.clone());
    union.mother_handle = Some(wife);
    union.event_ref_list = vec![event(
        &mut db,
        t,
        EventType::MARRIAGE,
        (1867, 6, 4),
        Modifier::None,
    )];
    let union = db.add_family(&mut union, t, true).unwrap();
    let mut paul = db.get_person_from_handle(&paul).unwrap();
    paul.parent_family_list.push(parents);
    paul.family_list.push(union);
    db.commit_person(&mut paul, t, None);
    (db, paul)
}

fn of(db: &DbGeneric, person: &Person, scope: Scope) -> Reminder {
    let subjects = subjects(db, person, None, "fr").unwrap();
    let subject = subjects.iter().find(|s| s.query.scope == scope).unwrap();
    reminder(db, person, subject)
}

/// In French, which elides before the names; the language is that of the process.
#[test]
fn the_reminder_follows_the_record() {
    let (db, paul) = tree();
    saga_app::i18n::init_language("fr_FR");
    let lines = |scope| of(&db, &paul, scope).lines;
    assert_eq!(
        lines(Scope::Birth),
        ["Né le 9 mai 1837", "Fils d’Émile Roy et d’Anne Petit"]
    );
    assert_eq!(
        lines(Scope::Marriage),
        [
            "Mariage · 4 juin 1867",
            "Avec Rose Gautier · Fils d’Émile Roy et d’Anne Petit"
        ]
    );
    assert_eq!(
        lines(Scope::Death),
        [
            "Décédé après 1920",
            "Fils d’Émile Roy et d’Anne Petit · Époux de Rose Gautier"
        ]
    );
    assert_eq!(
        lines(Scope::Life),
        [
            "Né le 9 mai 1837",
            "Décédé après 1920",
            "Fils d’Émile Roy et d’Anne Petit · Époux de Rose Gautier"
        ]
    );

    // The search goes from 1921 to 1971, but the tree says 1920.
    let death = subjects(&db, &paul, None, "fr").unwrap().pop().unwrap();
    assert_eq!(
        (death.query.from.as_str(), death.query.to.as_str()),
        ("1921", "1971")
    );
    assert_eq!(of(&db, &paul, Scope::Death).year, "1920");
    assert_eq!(who(&db, &paul), "Paul Roy, 1837 – >\u{a0}1920");

    // A father alone in the tree, with nothing known of him.
    let father = db
        .get_person_from_handle(
            &db.get_family_from_handle(&paul.parent_family_list[0])
                .unwrap()
                .father_handle
                .unwrap(),
        )
        .unwrap();
    assert_eq!(of(&db, &father, Scope::Life), Reminder::default());
    assert_eq!(who(&db, &father), "Émile Roy");
}
