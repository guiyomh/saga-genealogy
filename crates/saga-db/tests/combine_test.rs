//! Saga's tests of a save combined with what someone else changed meanwhile (`saga_db::combine`), which Gramps does not have.

use saga_db::combine::{Conflict, Since};
use saga_db::dbconst::ObjKey;
use saga_db::{DbError, DbGeneric};
use saga_model::attribute::Attribute;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::person::Person;

fn reference(event: &str) -> EventRef {
    EventRef {
        r#ref: Some(event.to_owned()),
        ..Default::default()
    }
}

/// A person with a birth and a death.
fn tree() -> (DbGeneric, String, [String; 2]) {
    let mut db = DbGeneric::new();
    let (person, events) = db
        .with_txn("Add", |db, trans| -> Result<_, DbError> {
            let events = [(); 2].map(|()| db.add(&mut Event::default(), trans, true).unwrap());
            let mut person = Person::default();
            person.primary_name.first_name = "Louise".to_owned();
            person.event_ref_list = events.iter().map(|e| reference(e)).collect();
            person.birth_ref_index = 0;
            person.death_ref_index = 1;
            Ok((db.add(&mut person, trans, true)?, events))
        })
        .unwrap();
    (db, person, events)
}

fn since(db: &DbGeneric, records: &[(ObjKey, &String)]) -> Since {
    let base = records
        .iter()
        .map(|(key, handle)| ((*handle).clone(), db.get_raw_data(*key, handle).unwrap()))
        .collect();
    Since {
        base,
        ..Since::default()
    }
}

fn save(db: &mut DbGeneric, person: &Person) -> Result<(), DbError> {
    let mut person = person.clone();
    db.with_txn("Edit", |db, trans| {
        db.commit_person(&mut person, trans, None);
        Ok(())
    })
}

#[test]
fn what_only_one_changed_is_kept() {
    let (mut db, handle, [birth, _]) = tree();
    let since = since(&db, &[(ObjKey::Person, &handle)]);
    let get = |db: &DbGeneric| db.get_person_from_handle(&handle).unwrap();
    let mut mine = get(&db);
    let mut theirs = mine.clone();

    // The other one takes the birth off, adds a baptism and a call name.
    let baptism = db
        .with_txn("Add", |db, t| db.add(&mut Event::default(), t, true))
        .unwrap();
    theirs.event_ref_list.remove(0);
    theirs.birth_ref_index = -1;
    theirs.death_ref_index = 0;
    theirs.event_ref_list.push(reference(&baptism));
    theirs.primary_name.call = "Lou".to_owned();
    save(&mut db, &theirs).unwrap();

    mine.gender = 0;
    mine.primary_name.first_name = "Louise Marie".to_owned();
    mine.attribute_list.push(Attribute::default());
    db.save_since(Some(since));
    save(&mut db, &mine).unwrap();
    assert!(db.take_combined());

    let saved = get(&db);
    assert_eq!(saved.gender, 0);
    assert_eq!(saved.primary_name.first_name, "Louise Marie");
    assert_eq!(saved.primary_name.call, "Lou");
    assert_eq!(saved.attribute_list.len(), 1);
    assert_eq!(saved.event_ref_list, theirs.event_ref_list);
    assert_eq!((saved.birth_ref_index, saved.death_ref_index), (-1, 0));
    // What links to what is known again: the birth taken off is not linked to any more.
    assert!(db.find_backlink_handles(&birth, None).is_empty());

    // Undone, the other's changes stay.
    db.undo().unwrap();
    let undone = get(&db);
    assert_eq!(undone.gender, theirs.gender);
    assert_eq!(undone.primary_name.call, "Lou");
}

#[test]
fn what_both_changed_is_for_the_user_to_choose() {
    let (mut db, handle, _) = tree();
    let mut since = since(&db, &[(ObjKey::Person, &handle)]);
    let mut mine = db.get_person_from_handle(&handle).unwrap();
    let mut theirs = mine.clone();
    theirs.gender = 1;
    theirs.primary_name.first_name = "Louis".to_owned();
    save(&mut db, &theirs).unwrap();
    mine.gender = 0;
    mine.primary_name.first_name = "Louison".to_owned();

    let conflicts = |db: &mut DbGeneric, since: &Since| -> Vec<Conflict> {
        db.save_since(Some(since.clone()));
        match save(db, &mine) {
            Err(DbError::Conflict(conflicts)) => conflicts,
            other => panic!("{other:?}"),
        }
    };
    let found = conflicts(&mut db, &since);
    let paths: Vec<&str> = found.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(paths, ["primary_name.first_name", "gender"]);
    assert_eq!(
        (&found[0].mine, &found[0].theirs),
        (&"Louison".into(), &"Louis".into())
    );
    // Nothing was written.
    assert_eq!(db.get_person_from_handle(&handle).unwrap().gender, 1);

    since.choose(&found[0], false);
    since.choose(&found[1], true);
    // A choice counts for what was shown only.
    theirs.primary_name.first_name = "Louisette".to_owned();
    save(&mut db, &theirs).unwrap();
    let found = conflicts(&mut db, &since);
    assert_eq!(found.len(), 1);
    since.choose(&found[0], false);
    db.save_since(Some(since));
    save(&mut db, &mine).unwrap();
    let saved = db.get_person_from_handle(&handle).unwrap();
    assert_eq!(saved.gender, 1);
    assert_eq!(saved.primary_name.first_name, "Louison");
}

#[test]
fn what_the_others_deleted_does_not_come_back() {
    let (mut db, handle, [birth, _]) = tree();
    let start = since(&db, &[(ObjKey::Person, &handle), (ObjKey::Event, &birth)]);
    let person = db.get_person_from_handle(&handle).unwrap();
    let event = db.get_event_from_handle(&birth).unwrap();
    db.with_txn("Delete", |db, trans| -> Result<(), DbError> {
        let mut theirs = person.clone();
        theirs.event_ref_list.remove(0);
        theirs.birth_ref_index = -1;
        theirs.death_ref_index = 0;
        db.commit_person(&mut theirs, trans, None);
        db.remove_event(&birth, trans);
        Ok(())
    })
    .unwrap();

    let mut both = |event: &Event, gender: i64| {
        db.save_since(Some(start.clone()));
        let (mut event, mut mine) = (event.clone(), person.clone());
        mine.gender = gender;
        db.with_txn("Edit", |db, trans| -> Result<(), DbError> {
            db.commit_event(&mut event, trans, None);
            db.commit_person(&mut mine, trans, None);
            Ok(())
        })?;
        let saved = db.get_person_from_handle(&handle)?;
        assert_eq!(saved.event_ref_list.len(), 1);
        Ok((saved.gender, db.has_handle(ObjKey::Event, &birth)))
    };
    // Something was typed on it: the user must know.
    let mut typed = event.clone();
    typed.description = "at home".to_owned();
    assert_eq!(both(&typed, 0), Err(DbError::Changed));
    assert_eq!(both(&event, 0), Ok((0, false)));
}
