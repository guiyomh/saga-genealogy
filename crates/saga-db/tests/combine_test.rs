//! Saga's tests of a save combined with what someone else changed meanwhile (`saga_db::combine`), which Gramps does not have.

use saga_db::combine::{Conflict, Since};
use saga_db::dbconst::ObjKey;
use saga_db::{DbError, DbGeneric};
use saga_model::attribute::Attribute;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::person::Gender;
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

    mine.gender = Gender::Female;
    mine.primary_name.first_name = "Louise Marie".to_owned();
    mine.attribute_list.push(Attribute::default());
    db.save_since(Some(since));
    save(&mut db, &mine).unwrap();
    assert!(db.take_combined());

    let saved = get(&db);
    assert_eq!(saved.gender, Gender::Female);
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
    theirs.gender = Gender::Male;
    theirs.primary_name.first_name = "Louis".to_owned();
    save(&mut db, &theirs).unwrap();
    mine.gender = Gender::Female;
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
    assert_eq!(
        db.get_person_from_handle(&handle).unwrap().gender,
        Gender::Male
    );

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
    assert_eq!(saved.gender, Gender::Male);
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

    let mut both = |event: &Event, gender: Gender| {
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
    assert_eq!(both(&typed, Gender::Female), Err(DbError::Changed));
    assert_eq!(both(&event, Gender::Female), Ok((Gender::Female, false)));
}

/// The same change made by both is no conflict, and a record the editor did not start from is saved as typed.
#[test]
fn the_same_change_twice_is_no_conflict() {
    let (mut db, handle, _) = tree();
    let since = since(&db, &[(ObjKey::Person, &handle)]);
    let mut mine = db.get_person_from_handle(&handle).unwrap();
    let mut theirs = mine.clone();
    theirs.primary_name.first_name = "Lise".to_owned();
    save(&mut db, &theirs).unwrap();
    mine.primary_name.first_name = "Lise".to_owned();
    mine.primary_name.call = "Lili".to_owned();
    db.save_since(Some(since));
    save(&mut db, &mine).unwrap();
    let saved = db.get_person_from_handle(&handle).unwrap();
    assert_eq!(saved.primary_name.first_name, "Lise");
    assert_eq!(saved.primary_name.call, "Lili");

    // Not in what the editor started from: written as it is, the others' change with it.
    theirs.gender = Gender::Male;
    save(&mut db, &theirs).unwrap();
    mine.gender = Gender::Female;
    db.save_since(Some(Since::default()));
    save(&mut db, &mine).unwrap();
    assert!(!db.take_combined());
    assert_eq!(
        db.get_person_from_handle(&handle).unwrap().gender,
        Gender::Female
    );
}

/// What each one added to a list is kept.
#[test]
fn what_each_added_to_a_list_is_kept() {
    let (mut db, handle, [birth, death]) = tree();
    let since = since(&db, &[(ObjKey::Person, &handle)]);
    let mut mine = db.get_person_from_handle(&handle).unwrap();
    let mut theirs = mine.clone();
    let [baptism, burial] = [(); 2].map(|()| {
        db.with_txn("Add", |db, t| db.add(&mut Event::default(), t, true))
            .unwrap()
    });
    theirs.event_ref_list.push(reference(&baptism));
    save(&mut db, &theirs).unwrap();
    mine.event_ref_list.push(reference(&burial));
    db.save_since(Some(since));
    save(&mut db, &mine).unwrap();
    let saved = db.get_person_from_handle(&handle).unwrap();
    let mut events: Vec<&str> = saved
        .event_ref_list
        .iter()
        .filter_map(|r| r.r#ref.as_deref())
        .collect();
    events.sort_unstable();
    let mut expected = [birth.as_str(), death.as_str(), &baptism, &burial];
    expected.sort_unstable();
    assert_eq!(events, expected);
    // The birth and the death are still the first two events.
    assert_eq!((saved.birth_ref_index, saved.death_ref_index), (0, 1));
}

/// A record deleted here that someone else changed meanwhile is not deleted: the save is refused.
#[test]
fn what_the_others_changed_is_not_deleted() {
    let (mut db, handle, _) = tree();
    let since = since(&db, &[(ObjKey::Person, &handle)]);
    let mut theirs = db.get_person_from_handle(&handle).unwrap();
    theirs.primary_name.call = "Lou".to_owned();
    save(&mut db, &theirs).unwrap();
    db.save_since(Some(since));
    let deleted: Result<(), DbError> = db.with_txn("Delete", |db, trans| {
        db.remove(ObjKey::Person, &handle, trans);
        Ok(())
    });
    assert_eq!(deleted, Err(DbError::Changed));
    assert_eq!(db.get_number_of_people(), 1);
}

/// Whatever fields each one changes, when they are not the same fields, the record saved holds the changes of both and no conflict is found.
#[test]
fn changes_to_different_fields_never_conflict() {
    type Change = fn(&mut Person, &str);
    let fields: [Change; 4] = [
        |p, v| p.primary_name.first_name = v.to_owned(),
        |p, v| p.primary_name.call = v.to_owned(),
        |p, v| p.primary_name.title = v.to_owned(),
        |p, v| p.gender = Gender::of_stored(v.len() as i64 % 3),
    ];
    let apply = |person: &mut Person, set: usize, value: &str| {
        for (bit, change) in fields.iter().enumerate() {
            if set & (1 << bit) != 0 {
                change(person, value);
            }
        }
    };
    for mine_set in 0..16usize {
        for theirs_set in (0..16usize).filter(|theirs| theirs & mine_set == 0) {
            let (mut db, handle, _) = tree();
            let since = since(&db, &[(ObjKey::Person, &handle)]);
            let mut mine = db.get_person_from_handle(&handle).unwrap();
            let mut theirs = mine.clone();
            apply(&mut theirs, theirs_set, "t");
            save(&mut db, &theirs).unwrap();
            apply(&mut mine, mine_set, "mi");
            db.save_since(Some(since));
            save(&mut db, &mine).unwrap();
            let mut expected = theirs.clone();
            apply(&mut expected, mine_set, "mi");
            let saved = db.get_person_from_handle(&handle).unwrap();
            assert_eq!(
                (&saved.primary_name, saved.gender),
                (&expected.primary_name, expected.gender),
                "mine {mine_set:04b}, theirs {theirs_set:04b}"
            );
        }
    }
}
