//! What only some links between people and families show: a child in two unions of the same person, a family that does not know the child who names it, and an unknown age. The other cases are in `docs/specs/examples/verify.toml`.

use saga_calc::tool::verify::{Verify, VerifyOptions};
use saga_date::date::Date;
use saga_db::{DbError, DbGeneric};
use saga_model::childref::ChildRef;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::person::Person;

/// Whether the father of two children is said to have too many of them, the second union holding this many of the same children.
fn too_many(limit: i64) -> bool {
    let mut db = DbGeneric::new();
    db.with_txn("add", |db, trans| {
        let mut father = Person {
            gender: Person::MALE,
            ..Person::default()
        };
        let father_handle = db.add_person(&mut father, trans, true)?;
        let mut children = Vec::new();
        for _ in 0..2 {
            children.push(ChildRef {
                r#ref: Some(db.add_person(&mut Person::default(), trans, true)?),
                ..ChildRef::default()
            });
        }
        for shared in [&children[..], &children[..1]] {
            let mut family = Family {
                father_handle: Some(father_handle.clone()),
                child_ref_list: shared.to_vec(),
                ..Family::default()
            };
            let family = db.add_family(&mut family, trans, true)?;
            father.family_list.push(family);
        }
        db.commit_person(&mut father, trans, None);
        Ok::<_, DbError>(())
    })
    .unwrap();
    let options = VerifyOptions {
        mxchilddad: limit,
        ..VerifyOptions::default()
    };
    let results = Verify::run_the_tool(&db, options).unwrap();
    results.iter().any(|r| r.rule_id.0 == 12)
}

#[test]
fn a_child_of_two_unions_counts_once() {
    assert!(!too_many(2));
    assert!(too_many(1));
}

/// Whether someone baptised a year after their birth is said to be late, when the family they name holds another child, baptised the next day, this many times.
fn late_beside(times: usize) -> bool {
    let mut db = DbGeneric::new();
    db.with_txn("add", |db, trans| {
        let mut child_of = |parents: &[String], baptism: Date| {
            let mut child = Person {
                parent_family_list: parents.to_vec(),
                ..Person::default()
            };
            for (r#type, date) in [
                (EventType::Birth, Date::from_ymd(1900, 1, 1)),
                (EventType::Baptism, baptism),
            ] {
                let mut event = Event {
                    r#type,
                    date,
                    ..Event::default()
                };
                let event = db.add_event(&mut event, trans, true)?;
                child.event_ref_list.push(EventRef {
                    r#ref: Some(event),
                    ..EventRef::default()
                });
            }
            db.add_person(&mut child, trans, true)
        };
        let family = "FAMILY".to_owned();
        let known = child_of(&[], Date::from_ymd(1900, 1, 2))?;
        child_of(std::slice::from_ref(&family), Date::from_ymd(1901, 1, 1))?;
        let child = ChildRef {
            r#ref: Some(known),
            ..ChildRef::default()
        };
        let mut family = Family {
            handle: Some(family),
            child_ref_list: vec![child; times],
            ..Family::default()
        };
        db.add_family(&mut family, trans, true)?;
        Ok::<_, DbError>(())
    })
    .unwrap();
    let results = Verify::run_the_tool(&db, VerifyOptions::default()).unwrap();
    results.iter().any(|r| r.rule_id.0 == 36)
}

#[test]
fn one_child_makes_no_family_tradition() {
    assert!(!late_beside(1));
    assert!(late_beside(2));
}

/// An age nobody knows counts as 0, which only a limit under 0 finds too old.
#[test]
fn an_unknown_age_is_only_over_a_negative_limit() {
    let mut db = DbGeneric::new();
    db.with_txn("add", |db, trans| {
        db.add_person(&mut Person::default(), trans, true)?;
        Ok::<_, DbError>(())
    })
    .unwrap();
    let too_old = |limit| {
        let options = VerifyOptions {
            oldage: limit,
            oldunm: limit,
            ..VerifyOptions::default()
        };
        let results = Verify::run_the_tool(&db, options).unwrap();
        let rules = results.iter().map(|r| r.rule_id.0);
        rules.filter(|id| [7, 11].contains(id)).collect::<Vec<_>>()
    };
    assert!(too_old(0).is_empty());
    assert_eq!(too_old(-1), [7, 11]);
}

/// A death before 4713 BC has a date the rules do not compare. It is a death all the same, even when the record of the person does not name it as theirs.
#[test]
fn a_very_old_death_is_a_death() {
    let old_without_death = |death: Option<Date>| {
        let mut db = DbGeneric::new();
        db.with_txn("add", |db, trans| {
            let mut person = Person::default();
            let birth = Some((EventType::Birth, Date::from_ymd(1800, 1, 1)));
            let death = death.map(|date| (EventType::Death, date));
            for (r#type, date) in birth.into_iter().chain(death) {
                let mut event = Event {
                    r#type,
                    date,
                    ..Event::default()
                };
                person.event_ref_list.push(EventRef {
                    r#ref: Some(db.add_event(&mut event, trans, true)?),
                    ..EventRef::default()
                });
            }
            db.add_person(&mut person, trans, true)?;
            Ok::<_, DbError>(())
        })
        .unwrap();
        let results = Verify::run_the_tool(&db, VerifyOptions::default()).unwrap();
        results.iter().any(|r| r.rule_id.0 == 32)
    };
    assert!(old_without_death(None));
    assert!(!old_without_death(Some(Date::from_ymd(-5000, 1, 1))));
}
