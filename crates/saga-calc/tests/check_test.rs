//! Saga's own tests of the check tool (`saga_calc::tool::check`); Gramps' are in `check_oracle.rs`.

use saga_calc::tool::check::{Checked, Problem, repair, verify};
use saga_db::file::FileEnv;
use saga_db::{DbError, DbGeneric};
use saga_model::note::Note;
use saga_model::person::Person;

/// A repair that fails corrects nothing: its transaction is rolled back, and what it had removed before the error is not written by the next change of the tree (`port/notes.md`, M9).
#[test]
fn a_failed_repair_is_rolled_back() {
    let dir = std::env::temp_dir().join(format!("saga-check-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("tree.saga");
    let _ = std::fs::remove_file(&path);
    let mut db = DbGeneric::create(&path, "Damaged").unwrap();
    db.with_txn("add", |db, trans| {
        // An empty person, which the first pass removes.
        db.add_person(&mut Person::default(), trans, true)?;
        db.add_note(&mut Note::new("kept"), trans, true)?;
        Ok::<_, DbError>(())
    })
    .unwrap();
    db.close().unwrap();
    // A note that cannot be read stops a later pass.
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute("UPDATE note SET json_data = 'damaged'", [])
        .unwrap();
    let mut db = DbGeneric::load(&path, false).unwrap();

    let env = FileEnv::from_vars(std::env::vars().collect());
    assert!(repair(&mut db, env).is_err());
    db.with_txn("next", |_, _| Ok::<_, DbError>(())).unwrap();
    assert_eq!(db.get_number_of_people(), 1);
    db.close().unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A repair that changes no record is not offered to Undo, which would do nothing.
#[test]
fn a_repair_of_nothing_is_not_undone() {
    let mut db = DbGeneric::new();
    db.with_txn("add", |db, trans| {
        db.add_note(&mut Note::new("kept"), trans, true)?;
        Ok::<_, DbError>(())
    })
    .unwrap();
    let env = FileEnv::from_vars(std::env::vars().collect());
    assert!(repair(&mut db, env).unwrap().is_some());
    assert_eq!(db.get_undodb().undo_count(), 1);
    assert_eq!(
        db.get_undodb().last_undo().unwrap().get_description(),
        "add"
    );
}

/// A person whose record names families that do not exist, several in a row: one repair removes them all, and says so for each. As a child, one after each that it removed was skipped.
#[test]
fn every_missing_family_of_a_person_goes_at_once() {
    let missing = || ["A", "B", "C"].map(str::to_owned).to_vec();
    let as_child = Person {
        parent_family_list: missing(),
        ..Person::default()
    };
    let as_parent = Person {
        family_list: missing(),
        ..Person::default()
    };
    let env = FileEnv::from_vars(std::env::vars().collect());
    let problems = |checked: Checked| -> Vec<Problem> {
        checked.findings.into_iter().map(|f| f.problem).collect()
    };
    let all = vec![Problem::FamilyMissing; 3];

    for (name, mut person) in [("child", as_child), ("parent", as_parent)] {
        person.primary_name.first_name = "Jeanne".to_owned();
        let dir = std::env::temp_dir().join(format!("saga-check-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tree.saga");
        let _ = std::fs::remove_file(&path);
        let mut db = DbGeneric::create(&path, "Broken links").unwrap();
        let handle = db
            .with_txn("add", |db, trans| db.add_person(&mut person, trans, true))
            .unwrap();

        let found = verify(&mut db, env.clone()).unwrap();
        assert_eq!(problems(found), all, "{name}: found");
        let repaired = repair(&mut db, env.clone()).unwrap().unwrap();
        assert_eq!(problems(repaired), all, "{name}: repaired");
        let person = db.get_person_from_handle(&handle).unwrap();
        assert!(person.parent_family_list.is_empty(), "{name}: {person:?}");
        assert!(person.family_list.is_empty(), "{name}: {person:?}");

        db.close().unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
