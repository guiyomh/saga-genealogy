//! What the Database Summary and Records reports make of private data when it is excluded: the same as if the tree did not have it. Gramps' reports read the people and the families with the proxy's iterators, which do not sanitize them (`port/notes.md`, M9).

mod common;

use std::rc::Rc;

use saga_calc::proxy::living::LivingProxyDb;
use saga_date::Date;
use saga_db::{DbGeneric, DbObject, DbTxn};
use saga_model::childref::ChildRef;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::grampstype::GrampsType;
use saga_model::media::Media;
use saga_model::mediaref::MediaRef;
use saga_model::name::Name;
use saga_model::person::Person;
use saga_model::surname::Surname;
use saga_reports::textreport::{recordsreport, summary};
use serde_json::json;

/// What is private in the tree.
#[derive(Clone, Copy, PartialEq)]
enum Private {
    /// One of the two children.
    Child,
    /// The family's reference to its marriage.
    Marriage,
    /// An alternate name of the father, and his media reference.
    NameAndMedia,
    /// The father's birth event.
    Birth,
}

struct Builder {
    db: DbGeneric,
    txn: DbTxn,
}

impl Builder {
    fn add<T: DbObject>(&mut self, mut object: T) {
        self.db.commit(&mut object, &mut self.txn, Some(1.0));
    }

    fn event(&mut self, handle: &str, r#type: i32, year: i64, private: bool) {
        let mut date = Date::new();
        date.set_yr_mon_day(year, 1, 1, Some(false)).unwrap();
        self.add(Event {
            handle: some(handle),
            gramps_id: some(handle),
            private,
            r#type: EventType::from_value(r#type),
            date,
            ..Event::new()
        });
    }
}

fn some(text: &str) -> Option<String> {
    Some(text.to_owned())
}

fn name(first_name: &str, surname: &str, private: bool) -> Name {
    Name {
        private,
        first_name: first_name.to_owned(),
        surname_list: vec![Surname {
            surname: surname.to_owned(),
            ..Surname::default()
        }],
        ..Name::default()
    }
}

/// A dead couple married in 1824, with children: the private data is there when `present`, else the tree never had it.
fn tree(private: Private, present: bool) -> DbGeneric {
    let has = |what: Private| private == what && present;
    let lacks = |what: Private| private == what && !present;
    let mut db = DbGeneric::new();
    let txn = db.transaction_begin("", true);
    let mut b = Builder { db, txn };

    let mut people = vec![
        ("father", Person::MALE, 1800),
        ("mother", Person::FEMALE, 1805),
        ("child", Person::MALE, 1825),
    ];
    if has(Private::Child) {
        people.push(("hidden", Person::MALE, 1827));
    }
    for (handle, gender, born) in &people {
        let mut person = Person {
            handle: some(handle),
            gramps_id: some(handle),
            private: *handle == "hidden",
            gender: *gender,
            primary_name: name(handle, "Kin", false),
            ..Person::new()
        };
        let mut events = vec![("death", EventType::DEATH, born + 60)];
        let father = *handle == "father";
        if !(father && lacks(Private::Birth)) {
            events.push(("birth", EventType::BIRTH, *born));
        }
        for (index, (what, r#type, year)) in (0..).zip(events) {
            let event = format!("{handle}{what}");
            let birth = what == "birth";
            // The events of the hidden child are private: the summary counts the events that are not.
            let is_private = *handle == "hidden" || (father && birth && has(Private::Birth));
            b.event(&event, r#type, year, is_private);
            person.event_ref_list.push(EventRef {
                r#ref: Some(event),
                ..EventRef::default()
            });
            if birth {
                person.birth_ref_index = index;
            } else {
                person.death_ref_index = index;
            }
        }
        if gender == &Person::FEMALE || father {
            person.family_list = vec!["family".to_owned()];
        } else {
            person.parent_family_list = vec!["family".to_owned()];
        }
        if father && has(Private::NameAndMedia) {
            b.add(Media {
                handle: some("media"),
                gramps_id: some("media"),
                private: true,
                ..Media::new()
            });
            person.alternate_names = vec![name("father", "Hidden", true)];
            person.media_list = vec![MediaRef {
                r#ref: some("media"),
                ..MediaRef::default()
            }];
        }
        b.add(person);
    }

    let mut family = Family {
        handle: some("family"),
        gramps_id: some("family"),
        father_handle: some("father"),
        mother_handle: some("mother"),
        child_ref_list: people
            .iter()
            .skip(2)
            .map(|(child, ..)| ChildRef {
                r#ref: some(child),
                ..ChildRef::default()
            })
            .collect(),
        ..Family::new()
    };
    // The event itself is public, and in both trees.
    b.event("marriage", EventType::MARRIAGE, 1824, false);
    if !lacks(Private::Marriage) {
        family.event_ref_list.push(EventRef {
            private: private == Private::Marriage,
            r#ref: some("marriage"),
            role: EventRoleType::from_value(EventRoleType::FAMILY),
            ..EventRef::default()
        });
    }
    b.add(family);

    let Builder { mut db, mut txn } = b;
    db.transaction_commit(&mut txn).unwrap();
    db
}

/// The plain text of the two reports on the tree, without private data and with the living people.
fn reports(private: Private, present: bool) -> [String; 2] {
    let db = Rc::new(tree(private, present));
    let changes = json!({
        "incl_private": false,
        "living_people": LivingProxyDb::MODE_INCLUDE_ALL,
    });
    let people = db.clone();
    let records = recordsreport::RecordsReportOptions::new(Rc::new(move |id: &str| {
        people.get_person_from_gramps_id(id).ok().flatten()
    }));
    [
        common::run_text_report_on(
            &db,
            &summary::SummaryOptions,
            "summary",
            &changes,
            &summary::write_report,
        ),
        common::run_text_report_on(
            &db,
            &records,
            "records",
            &changes,
            &recordsreport::write_report,
        ),
    ]
    .map(|run| {
        assert_eq!(run.error, None);
        run.txt.unwrap()
    })
}

fn check(private: Private) {
    let [summary, records] = reports(private, false);
    // The reports say something of the couple.
    assert!(summary.contains("Number of individuals: 3"), "{summary}");
    assert!(records.contains("Kin, father and Kin, mother"), "{records}");
    assert_eq!(reports(private, true), [summary, records]);
}

#[test]
fn a_private_child_is_not_counted() {
    check(Private::Child);
}

#[test]
fn a_private_reference_to_a_marriage_is_not_used() {
    check(Private::Marriage);
}

#[test]
fn a_private_name_and_a_private_media_are_not_counted() {
    check(Private::NameAndMedia);
}

/// The summary failed: `HandleError: Handle fatherbirth not found`.
#[test]
fn a_private_birth_is_a_missing_birth() {
    check(Private::Birth);
}
