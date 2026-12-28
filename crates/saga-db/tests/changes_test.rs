//! Saga's tests of the changes several computers make to one tree (`saga_db::changes`), which Gramps does not have.

use saga_model::person::Gender;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use saga_db::changes::{Change, ObjectChange, Refused, Watch};
use saga_db::dbconst::ObjKey;
use saga_db::sqlite::SqliteStorage;
use saga_db::{DbError, DbGeneric};
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::person::Person;
use saga_model::place::Place;

/// Keeps what it hears, and refuses when told to.
#[derive(Debug, Default)]
struct Log {
    asked: Vec<Change>,
    written: Vec<bool>,
    refuse: Option<String>,
}

#[derive(Debug)]
struct Ear(Rc<RefCell<Log>>);

impl Watch for Ear {
    fn ask(&mut self, change: &Change) -> Result<(), Refused> {
        let mut log = self.0.borrow_mut();
        log.asked.push(change.clone());
        log.refuse
            .clone()
            .map_or(Ok(()), |reason| Err(Refused(reason)))
    }

    fn done(&mut self, _: &Change, written: bool) {
        self.0.borrow_mut().written.push(written);
    }
}

fn watched() -> (DbGeneric, Rc<RefCell<Log>>) {
    let mut db = DbGeneric::new();
    let log: Rc<RefCell<Log>> = Rc::default();
    db.set_watch(Some(Box::new(Ear(Rc::clone(&log)))));
    (db, log)
}

fn last(log: &Rc<RefCell<Log>>) -> Change {
    let change = log.borrow().asked.last().unwrap().clone();
    // As it goes through the network.
    let text = change.to_json().to_string();
    Change::from_json(&serde_json::from_str(&text).unwrap()).unwrap()
}

/// A person with a birth, in one transaction.
fn add_person(db: &mut DbGeneric) -> (String, String) {
    db.with_txn("Add", |db, trans| -> Result<_, DbError> {
        let birth = db.add(&mut Event::default(), trans, true)?;
        let mut person = Person::default();
        let reference = EventRef {
            r#ref: Some(birth.clone()),
            ..Default::default()
        };
        person.event_ref_list.push(reference);
        Ok((db.add(&mut person, trans, true)?, birth))
    })
    .unwrap()
}

fn set_gender(db: &mut DbGeneric, handle: &str, gender: Gender) -> Result<(), DbError> {
    db.with_txn("Edit", |db, trans| {
        let mut person = db.get_person_from_handle(handle)?;
        person.gender = gender;
        db.commit_person(&mut person, trans, None);
        Ok(())
    })
}

fn state(db: &DbGeneric) -> Vec<(ObjKey, String, serde_json::Value)> {
    let mut all = Vec::new();
    for key in saga_db::dbconst::ALL_KEYS {
        all.extend(db.iter_raw_data(key).map(|row| {
            let (h, data) = row.unwrap();
            (key, h, data)
        }));
    }
    all
}

#[test]
fn a_change_makes_the_other_copy_the_same() {
    let (mut db, log) = watched();
    let mut other = DbGeneric::new();
    let (person, birth) = add_person(&mut db);
    assert!(other.apply(&last(&log), true).unwrap());
    assert_eq!(state(&other), state(&db));
    assert_eq!(
        other.find_backlink_handles(&birth, None),
        [("Person".to_owned(), person.clone())]
    );
    // Again, nothing changes.
    assert!(!other.apply(&last(&log), false).unwrap());

    set_gender(&mut db, &person, Gender::Male).unwrap();
    assert!(other.apply(&last(&log), true).unwrap());
    assert!(db.undo().unwrap());
    assert!(other.apply(&last(&log), true).unwrap());
    assert_eq!(state(&other), state(&db));
    // The other copy has nothing of its own to undo.
    assert_eq!(other.get_undodb().undo_count(), 0);
    assert_eq!(log.borrow().written, [true, true, true]);
}

#[test]
fn a_refused_change_is_not_written() {
    let (mut db, log) = watched();
    let (person, _) = add_person(&mut db);
    log.borrow_mut().refuse = Some("busy".to_owned());
    let before = state(&db);
    let refused = Err(DbError::Refused("busy".to_owned()));
    assert_eq!(set_gender(&mut db, &person, Gender::Male), refused);
    // An undo refused can be tried again.
    assert_eq!(db.undo().map(|_| ()), refused);
    assert_eq!(state(&db), before);
    assert_eq!(db.get_undodb().undo_count(), 1);
    log.borrow_mut().refuse = None;
    assert!(db.undo().unwrap());
    assert!(state(&db).is_empty());
}

#[test]
fn what_another_changed_since_is_not_undone() {
    let (mut db, log) = watched();
    let (person, _) = add_person(&mut db);
    set_gender(&mut db, &person, Gender::Male).unwrap();
    let (mut other, others) = watched();
    for change in log.borrow().asked.iter() {
        other.apply(change, true).unwrap();
    }
    set_gender(&mut other, &person, Gender::Female).unwrap();
    db.apply(&last(&others), true).unwrap();
    let before = state(&db);
    assert_eq!(db.undo(), Err(DbError::Changed));
    assert_eq!(state(&db), before);
    assert_eq!(db.get_undodb().undo_count(), 1);
}

/// What another program of this computer prepared is written as a change made here.
#[test]
fn a_change_of_ones_own_is_undone_and_told() {
    let (mut db, log) = watched();
    let (person, _) = add_person(&mut db);
    let (mut copy, copied) = watched();
    copy.apply(&last(&log), true).unwrap();
    // Two transactions there are one change here.
    set_gender(&mut copy, &person, Gender::Male).unwrap();
    set_gender(&mut copy, &person, Gender::Female).unwrap();
    let change = Change::merged(copied.borrow().asked.clone()).unwrap();
    assert_eq!(change.objects.len(), 1);
    let before = state(&db);
    db.apply_own(&change).unwrap();
    assert_eq!(state(&db), state(&copy));
    assert_eq!(last(&log).objects, change.objects, "the others are told");
    assert_eq!(db.apply_own(&change), Err(DbError::Changed));
    assert_eq!(state(&db), state(&copy));
    assert!(db.undo().unwrap());
    assert_eq!(state(&db), before);

    // What comes back to where it was is no change.
    let (mut copy, copied) = watched();
    copy.apply(&log.borrow().asked[0], true).unwrap();
    set_gender(&mut copy, &person, Gender::Male).unwrap();
    assert!(copy.undo().unwrap());
    assert_eq!(Change::merged(copied.borrow().asked.clone()), None);
    assert_eq!(Change::merged([]), None);
}

#[test]
fn a_change_made_on_an_older_state_is_refused() {
    let (mut db, log) = watched();
    let (person, birth) = add_person(&mut db);
    let (mut other, others) = watched();
    other.apply(&last(&log), true).unwrap();
    // Both change the same person.
    set_gender(&mut db, &person, Gender::Male).unwrap();
    set_gender(&mut other, &person, Gender::Female).unwrap();
    let before = state(&db);
    assert_eq!(db.apply(&last(&others), true), Err(DbError::Changed));
    assert_eq!(state(&db), before);

    // A new place with an ID taken meanwhile.
    let add_place = |db: &mut DbGeneric| {
        db.with_txn("Place", |db, trans| db.add(&mut Place::new(), trans, true))
            .unwrap()
    };
    add_place(&mut db);
    add_place(&mut other);
    assert_eq!(db.apply(&last(&others), true), Err(DbError::Changed));

    // An event deleted while someone keeps it, and one kept that is gone.
    let gone = |key, handle: &str, old| Change {
        objects: vec![ObjectChange {
            key,
            handle: handle.to_owned(),
            old,
            new: None,
        }],
        ..Change::default()
    };
    let old = db.get_raw_data(ObjKey::Event, &birth);
    let change = gone(ObjKey::Event, &birth, old);
    assert_eq!(db.apply(&change, true), Err(DbError::Changed));
    let mut linking = Person::default();
    let reference = EventRef {
        r#ref: Some("nowhere".to_owned()),
        ..Default::default()
    };
    linking.event_ref_list.push(reference);
    others.borrow_mut().asked.clear();
    other
        .with_txn("Add", |db, trans| db.add(&mut linking, trans, true))
        .unwrap();
    assert_eq!(db.apply(&last(&others), true), Err(DbError::Changed));
}

#[test]
fn the_home_person_follows_a_merge() {
    let (mut db, log) = watched();
    let (first, _) = add_person(&mut db);
    let (second, _) = add_person(&mut db);
    db.set_default_person_handle(Some(&first));
    let mut other = DbGeneric::new();
    for change in log.borrow().asked.iter() {
        other.apply(change, true).unwrap();
    }
    other.set_default_person_handle(Some(&first));
    db.with_txn("Merge", |db, trans| -> Result<(), DbError> {
        db.set_default_person_handle(Some(&second));
        db.remove_person(&first, trans);
        Ok(())
    })
    .unwrap();
    other.apply(&last(&log), true).unwrap();
    assert_eq!(other.get_default_handle(), Some(second));
}

fn file(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("saga-changes-{}-{name}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    path
}

#[test]
fn a_new_copy_of_the_file_gives_the_changes_to_make() {
    let (ours, theirs) = (file("ours.saga"), file("theirs.saga"));
    let mut db = DbGeneric::create(&ours, "Tree").unwrap();
    let (kept, _) = add_person(&mut db);
    let (gone, _) = add_person(&mut db);
    std::fs::write(&theirs, SqliteStorage::bytes(&ours).unwrap()).unwrap();
    assert_eq!(SqliteStorage::differences(&ours, &theirs), Ok(Vec::new()));

    let mut other = DbGeneric::load(&theirs, false).unwrap();
    set_gender(&mut other, &kept, Gender::Male).unwrap();
    other
        .with_txn("Delete", |db, trans| -> Result<(), DbError> {
            db.remove_person(&gone, trans);
            Ok(())
        })
        .unwrap();
    add_person(&mut other);
    other.set_default_person_handle(Some(&kept));
    other.set_name_group_mapping("Smith", Some("Smyth"));
    assert_ne!(db.shared_settings(), other.shared_settings());

    let objects = SqliteStorage::differences(&ours, &theirs).unwrap();
    assert_eq!(objects.len(), 4);
    let change = Change {
        objects,
        ..Change::default()
    };
    assert!(db.apply(&change, false).unwrap());
    db.take_settings(&other);
    let sorted = |db: &DbGeneric| {
        let mut all = state(db);
        all.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        all
    };
    assert_eq!(sorted(&db), sorted(&other));
    assert_eq!(db.shared_settings(), other.shared_settings());
    db.close().unwrap();
    other.close().unwrap();
    let _ = (std::fs::remove_file(ours), std::fs::remove_file(theirs));
}
