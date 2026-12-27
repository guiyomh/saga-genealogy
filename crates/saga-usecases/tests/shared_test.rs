//! Saga's tests of what writes a tree shared between computers (`saga_usecases::shared`).

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::TempDir;
use saga_db::changes::{Change, Refused, Watch};
use saga_db::{DbError, DbGeneric};
use saga_model::person::{Gender, Person};
use saga_usecases::shared;

/// Keeps the changes it hears of.
#[derive(Debug)]
struct Ear(Rc<RefCell<Vec<Change>>>);

impl Watch for Ear {
    fn ask(&mut self, change: &Change) -> Result<(), Refused> {
        self.0.borrow_mut().push(change.clone());
        Ok(())
    }

    fn done(&mut self, _: &Change, _: bool) {}
}

fn add_person(db: &mut DbGeneric) -> String {
    db.with_txn("Add", |db, trans| -> Result<_, DbError> {
        db.add(&mut Person::default(), trans, true)
    })
    .unwrap()
}

fn set_gender(db: &mut DbGeneric, handle: &str, gender: Gender) {
    db.with_txn("Edit", |db, trans| -> Result<(), DbError> {
        let mut person = db.get_person_from_handle(handle)?;
        person.gender = gender;
        db.commit_person(&mut person, trans, None);
        Ok(())
    })
    .unwrap();
}

fn gender(db: &DbGeneric, handle: &str) -> Gender {
    db.get_person_from_handle(handle).unwrap().gender
}

#[test]
fn the_changes_heard_on_one_copy_are_written_on_the_other() {
    let mut mine = DbGeneric::new();
    let heard: Rc<RefCell<Vec<Change>>> = Rc::default();
    shared::watch(&mut mine, Some(Box::new(Ear(Rc::clone(&heard)))));
    let mut theirs = DbGeneric::new();

    let person = add_person(&mut mine);
    let added = heard.borrow().last().unwrap().clone();
    assert!(shared::write_theirs(&mut theirs, &added).unwrap());
    // The copy has it all: nothing more is written.
    assert!(!shared::write_theirs(&mut theirs, &added).unwrap());

    set_gender(&mut mine, &person, Gender::Male);
    let edited = heard.borrow().last().unwrap().clone();
    shared::write_proposal(&mut theirs, &edited).unwrap();
    assert_eq!(gender(&theirs, &person), Gender::Male);

    // Nobody hears any more once the watch is taken off.
    shared::watch(&mut mine, None);
    set_gender(&mut mine, &person, Gender::Other);
    assert_eq!(heard.borrow().len(), 2);
}

#[test]
fn a_proposal_on_a_record_changed_meanwhile_is_refused_whole() {
    let mut mine = DbGeneric::new();
    let heard: Rc<RefCell<Vec<Change>>> = Rc::default();
    shared::watch(&mut mine, Some(Box::new(Ear(Rc::clone(&heard)))));
    let mut theirs = DbGeneric::new();
    let person = add_person(&mut mine);
    let added = heard.borrow().last().unwrap().clone();
    shared::write_theirs(&mut theirs, &added).unwrap();

    // Both change the same person, each on its copy.
    set_gender(&mut theirs, &person, Gender::Female);
    set_gender(&mut mine, &person, Gender::Male);
    let proposal = heard.borrow().last().unwrap().clone();
    assert_eq!(
        shared::write_proposal(&mut theirs, &proposal),
        Err(DbError::Changed)
    );
    assert_eq!(gender(&theirs, &person), Gender::Female);
    // Written as what the other computer has, it replaces what was here.
    assert!(shared::write_theirs(&mut theirs, &proposal).unwrap());
    assert_eq!(gender(&theirs, &person), Gender::Male);
}

#[test]
fn the_settings_everyone_sees_are_taken_from_the_other_copy() {
    let dir = TempDir::new("shared-settings");
    let path = dir.file("theirs.saga");
    let mut theirs = DbGeneric::create(&path, "Moreau").unwrap();
    theirs.set_name_group_mapping("Smith", Some("Smyth"));
    theirs.close().unwrap();

    let mut mine = DbGeneric::new();
    assert!(shared::take_settings(&mut mine, &path));
    assert!(mine.has_name_group_key("Smith"));
    // A copy that cannot be read changes nothing.
    assert!(!shared::take_settings(&mut mine, &dir.file("absent.saga")));
    assert!(mine.has_name_group_key("Smith"));
}
