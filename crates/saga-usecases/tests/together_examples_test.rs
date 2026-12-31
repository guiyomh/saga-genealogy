//! What two people who change one tree at the same time get: the examples of `docs/specs/examples/together.toml`, which the user reads, and changes drawn at random. The specification is `docs/specs/plusieurs.md`.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::drawn;
use common::invented::{FACTS, dated, everyone, name, named, stored, tables, texts, tree, unused};
use proptest::prelude::*;
use saga_calc::tool::normalizesources::Wording;
use saga_db::changes::{Change, Refused, Watch};
use saga_db::combine::{Conflict, Since};
use saga_db::{DbError, DbGeneric};
use saga_model::event::Event;
use saga_model::eventtype::EventType;
use saga_model::person::Gender;
use saga_model::sagatype::SagaType;
use saga_usecases::edit::{SaveError, delete_person};
use saga_usecases::event_form::{EventForm, NoteForm};
use saga_usecases::person_form::{
    self, BAPTISM_TYPES, BIRTH_TYPES, BURIAL_TYPES, DEATH_TYPES, PersonForm, find_event,
};
use saga_usecases::shared;
use toml::{Table, Value};

const EXAMPLES: &str = include_str!("../../../docs/specs/examples/together.toml");

fn examples(kind: &str) -> Vec<Table> {
    let file: Table = EXAMPLES.parse().expect("the examples are TOML");
    assert_eq!(file.len(), 2, "save and undo");
    tables(&file, kind)
}

/// The sheet of someone, open, with what was typed on it.
enum Sheet {
    Save(Box<PersonForm>),
    Delete(String),
}

/// Open the sheet of the person `handle`, and type what these words say.
fn typed(db: &DbGeneric, handle: &str, edits: &[&str]) -> Sheet {
    if edits == ["delete"] {
        return Sheet::Delete(handle.to_owned());
    }
    let mut person = db.get_person_from_handle(handle).unwrap();
    let fact = |what: &str| {
        let fact = FACTS.iter().find(|(fact, _)| *fact == what);
        fact.unwrap_or_else(|| panic!("unknown change {what}")).1
    };
    let known = |what: &str| EventForm {
        event: find_event(db, &person, &[fact(what)]).expect("a known event"),
        ..EventForm::default()
    };
    let birth = edits.iter().any(|edit| edit.contains("birth"));
    let birth = birth.then(|| known("birth"));
    let occupation = (edits == ["no occupation"]).then(|| known("occupation"));
    let mut events = Vec::new();
    let mut notes = Vec::new();
    for edit in edits {
        let (what, text) = edit.split_once(": ").unwrap_or((edit, ""));
        let names = &mut person.primary_name;
        match what {
            "name" => names.first_name = name(text).first_name,
            "surname" => text.clone_into(&mut names.surname_list[0].surname),
            "nickname" => text.clone_into(&mut names.nick),
            "sex" => {
                person.gender = match text {
                    "man" => Gender::Male,
                    "woman" => Gender::Female,
                    other => panic!("unknown sex {other}"),
                }
            }
            "private" => person.private = true,
            "birth" => {
                let mut form = birth.clone().unwrap();
                form.event.date = dated(text);
                events.push(form);
            }
            "no birth" => events.push(EventForm {
                remove: true,
                ..birth.clone().unwrap()
            }),
            "no occupation" => events.push(EventForm {
                remove: true,
                ..occupation.clone().unwrap()
            }),
            "note" => notes.push(NoteForm {
                handle: None,
                text: text.to_owned(),
            }),
            _ => {
                let event = Event {
                    r#type: EventType::from_value(fact(what)),
                    date: dated(text),
                    ..Event::new()
                };
                events.push(EventForm {
                    event,
                    ..EventForm::default()
                });
            }
        }
    }
    // The editor sends each event that it shows, changed or not.
    let shown: Vec<EventForm> = [BIRTH_TYPES, BAPTISM_TYPES, DEATH_TYPES, BURIAL_TYPES]
        .into_iter()
        .filter_map(|types| find_event(db, &person, types))
        .filter(|event| events.iter().all(|form| form.event.handle != event.handle))
        .map(|event| EventForm {
            event,
            ..EventForm::default()
        })
        .collect();
    events.splice(0..0, shown);
    Sheet::Save(Box::new(PersonForm {
        person,
        events,
        notes,
        portrait: None,
        wording: Wording::default(),
    }))
}

/// Save the sheet as its editor does.
fn save(db: &mut DbGeneric, sheet: &Sheet) -> Result<(), DbError> {
    let saved = match sheet {
        Sheet::Save(form) => person_form::save(db, (**form).clone()).1,
        Sheet::Delete(handle) => delete_person(db, handle),
    };
    match saved {
        Ok(_) => Ok(()),
        Err(SaveError::Db(error)) => Err(error),
        Err(error) => panic!("{error:?}"),
    }
}

/// "gender", "primary_name.first_name: mine Louis, theirs Louise".
fn conflict(conflict: &Conflict) -> String {
    match (conflict.mine.as_str(), conflict.theirs.as_str()) {
        (Some(mine), Some(theirs)) => format!("{}: mine {mine}, theirs {theirs}", conflict.path),
        _ => conflict.path.clone(),
    }
}

#[test]
fn each_save_keeps_what_is_expected() {
    saga_db::clock::set_fixed(Some(1_798_675_200.0));
    let mut wrong = Vec::new();
    for example in examples("save") {
        for key in example.keys() {
            let known = [
                "name", "tree", "theirs", "mine", "after", "asks", "keep", "refused", "crossed",
                "unused",
            ];
            assert!(known.contains(&key.as_str()), "unknown key {key}");
        }
        let name = texts(&example, "name")[0];
        let mut db = tree(&tables(&example, "tree"));
        let who = &named(&db, "Martin, Jean");
        let mut since = Since {
            base: stored(&db),
            ..Since::default()
        };
        let mine = typed(&db, who, &texts(&example, "mine"));
        let theirs = typed(&db, who, &texts(&example, "theirs"));
        save(&mut db, &theirs).unwrap();
        let before = stored(&db);

        let mut said = Table::new();
        let mut done = if example.contains_key("crossed") {
            // Written on my computer alone, then proposed to the tree.
            let mut here = tree(&tables(&example, "tree"));
            let heard: Rc<RefCell<Vec<Change>>> = Rc::default();
            shared::watch(&mut here, Some(Box::new(Ear(Rc::clone(&heard)))));
            save(&mut here, &mine).unwrap();
            shared::write_proposal(&mut db, &heard.borrow()[0])
        } else {
            // Only a sheet is saved from where it was opened, not a deletion.
            if matches!(mine, Sheet::Save(_)) {
                db.save_since(Some(since.clone()));
            }
            save(&mut db, &mine)
        };
        if let Err(DbError::Conflict(conflicts)) = &done {
            // Nothing is written until the user has chosen.
            assert_eq!(stored(&db), before, "{name}");
            let asks: Vec<String> = conflicts.iter().map(conflict).collect();
            said.insert("asks".to_owned(), Value::from(asks));
            let keep = texts(&example, "keep");
            assert_eq!(keep.len(), conflicts.len(), "{name}: {said}");
            for (conflict, keep) in conflicts.iter().zip(keep) {
                assert!(["mine", "theirs"].contains(&keep), "{keep}");
                since.choose(conflict, keep == "theirs");
            }
            db.save_since(Some(since));
            done = save(&mut db, &mine);
        }
        if let Err(error) = done {
            assert_eq!(stored(&db), before, "{name}");
            said.insert("refused".to_owned(), Value::from(error.to_string()));
        }
        let left = unused(&db);
        if !left.is_empty() {
            said.insert("unused".to_owned(), Value::from(left));
        }
        let mut expected = example.clone();
        expected.retain(|key, _| ["asks", "refused", "unused"].contains(&key));
        let people = everyone(&db);
        if (&people, &said) != (&tables(&example, "after"), &expected) {
            let people: Vec<String> = people.iter().map(ToString::to_string).collect();
            wrong.push(format!("## {name}\n{}said\n{said}", people.join("--\n")));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Keeps the changes it hears of, for the other computer.
#[derive(Debug)]
struct Ear(Rc<RefCell<Vec<Change>>>);

impl Watch for Ear {
    fn ask(&mut self, change: &Change) -> Result<(), Refused> {
        self.0.borrow_mut().push(change.clone());
        Ok(())
    }

    fn done(&mut self, _: &Change, _: bool) {}
}

#[test]
fn an_undo_does_not_take_back_what_the_others_did() {
    saga_db::clock::set_fixed(Some(1_798_675_200.0));
    let mut wrong = Vec::new();
    for example in examples("undo") {
        for key in example.keys() {
            let known = ["name", "tree", "mine", "theirs", "after", "refused"];
            assert!(known.contains(&key.as_str()), "unknown key {key}");
        }
        let name = texts(&example, "name")[0];
        let people = tables(&example, "tree");
        let handle = |who: &str| named(&tree(&people), who);
        let heard: Rc<RefCell<Vec<Change>>> = Rc::default();
        let listen = |mut db: DbGeneric| {
            shared::watch(&mut db, Some(Box::new(Ear(Rc::clone(&heard)))));
            db
        };
        let last = || heard.borrow().last().unwrap().clone();
        let (mut here, mut there) = (listen(tree(&people)), listen(tree(&people)));
        let mine = typed(&here, &handle("Martin, Jean"), &texts(&example, "mine"));
        save(&mut here, &mine).unwrap();
        shared::write_theirs(&mut there, &last()).unwrap();
        let edits = texts(&example, "theirs");
        if !edits.is_empty() {
            let (who, edits) = (edits[0], &edits[1..]);
            let theirs = typed(&there, &handle(who), edits);
            save(&mut there, &theirs).unwrap();
            shared::write_theirs(&mut here, &last()).unwrap();
        }
        let mut said = Table::new();
        match here.undo() {
            Ok(done) => assert!(done, "{name}"),
            Err(error) => {
                said.insert("refused".to_owned(), Value::from(error.to_string()));
            }
        }
        let mut expected = example.clone();
        expected.retain(|key, _| key == "refused");
        let people = everyone(&here);
        if (&people, &said) != (&tables(&example, "after"), &expected) {
            let people: Vec<String> = people.iter().map(ToString::to_string).collect();
            wrong.push(format!("## {name}\n{}said\n{said}", people.join("--\n")));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// What is said of everyone, whatever the order of each list.
fn whatever_the_order(db: &DbGeneric) -> Vec<String> {
    let everyone = everyone(db).into_iter().map(|mut about| {
        for (_, value) in about.iter_mut() {
            if let Value::Array(list) = value {
                list.sort_by_key(ToString::to_string);
            }
        }
        about.to_string()
    });
    everyone.collect()
}

/// When two people change different things, in whatever order they save, the tree is the one that a single person would have written.
#[test]
fn two_people_write_what_one_would_have() {
    const EDITS: [&str; 9] = [
        "name: Martin, Jean-Paul",
        "surname: Martain",
        "nickname: Jeannot",
        "sex: woman",
        "private",
        "birth: 12 March 1850",
        "note: From a letter",
        "occupation: 1880",
        "burial: 1911",
    ];
    let whose = prop::collection::vec(0usize..3, EDITS.len());
    drawn::runner(100)
        .run(&(drawn::people(), whose), |(mut people, whose)| {
            let birth = Value::from("1850, Laon");
            people[0].insert("birth".to_owned(), birth);
            let of = |one: usize| -> Vec<&str> {
                let edits = EDITS.iter().zip(&whose).filter(|(_, whose)| **whose == one);
                edits.map(|(edit, _)| *edit).collect()
            };
            let (first, second) = (of(0), of(1));
            let mut alone = tree(&people);
            let who = &named(&alone, "Martin, A");
            let all = typed(&alone, who, &[first.clone(), second.clone()].concat());
            save(&mut alone, &all).unwrap();
            for (mine, theirs) in [(&first, &second), (&second, &first)] {
                let mut db = tree(&people);
                let since = Since {
                    base: stored(&db),
                    ..Since::default()
                };
                let (mine, theirs) = (typed(&db, who, mine), typed(&db, who, theirs));
                save(&mut db, &theirs).unwrap();
                db.save_since(Some(since));
                prop_assert_eq!(save(&mut db, &mine), Ok(()));
                prop_assert_eq!(whatever_the_order(&db), whatever_the_order(&alone));
            }
            Ok(())
        })
        .unwrap();
}
