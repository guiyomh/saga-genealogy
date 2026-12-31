//! Port of gramps/plugins/db/dbapi/test/db_test.py
//!
//! `DbRandomTest`, `DbEmptyTest` and `DbPersonTest`, run on every storage: memory, SQLite in memory, and a `.saga` file. Each Gramps test case is a function of the same name; the cases of one class share the setUp and tearDown of their class.

use saga_db::dbconst::ObjKey;
use saga_db::sqlite::SqliteStorage;
use saga_db::storage::MemoryStorage;
use saga_db::{DbGeneric, DbObject};
use saga_model::baseobj::{BaseObject, Handle};
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::family::Family;
use saga_model::media::Media;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::repo::Repository;
use saga_model::researcher::Researcher;
use saga_model::src::Source;
use saga_model::surname::Surname;
use saga_model::tableobj::TableObject;
use saga_model::tag::Tag;
use serde_json::Value;

/// The three storages.
fn databases() -> Vec<(&'static str, DbGeneric, Option<tempdir::TempDir>)> {
    let dir = tempdir::TempDir::new();
    let file = DbGeneric::with_storage(Box::new(
        SqliteStorage::create(&dir.path().join("test.saga")).unwrap(),
    ));
    vec![
        (
            "memory",
            DbGeneric::with_storage(Box::new(MemoryStorage::new())),
            None,
        ),
        (
            "sqlite-memory",
            DbGeneric::with_storage(Box::new(SqliteStorage::in_memory().unwrap())),
            None,
        ),
        ("sqlite-file", file, Some(dir)),
    ]
}

/// A directory removed when dropped, without a dependency.
mod tempdir {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    pub(crate) struct TempDir(PathBuf);

    impl TempDir {
        pub(crate) fn new() -> Self {
            let n = COUNTER.fetch_add(1, Ordering::SeqCst);
            let path = std::env::temp_dir().join(format!(
                "saga-db-test-{}-{n}-{:?}",
                std::process::id(),
                std::thread::current().id()
            ));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        pub(crate) fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

const CLASSES: [ObjKey; 10] = [
    ObjKey::Person,
    ObjKey::Family,
    ObjKey::Event,
    ObjKey::Place,
    ObjKey::Repository,
    ObjKey::Source,
    ObjKey::Citation,
    ObjKey::Media,
    ObjKey::Note,
    ObjKey::Tag,
];

/// What `DbRandomTest.setUp` added.
#[derive(Default)]
struct Added {
    handles: std::collections::HashMap<ObjKey, Vec<Handle>>,
    gids: std::collections::HashMap<ObjKey, Vec<String>>,
}

fn add_object<T: DbObject>(db: &mut DbGeneric, trans: &mut saga_db::DbTxn, added: &mut Added) {
    let mut obj = T::default();
    if T::KEY == ObjKey::Tag {
        let n = added.handles.get(&ObjKey::Tag).map_or(0, Vec::len);
        let mut state = obj.get_object_state();
        state["name"] = Value::from(format!("Tag{n}"));
        obj.set_object_state(&state).unwrap();
    }
    let handle = db.add(&mut obj, trans, true).unwrap();
    added.handles.entry(T::KEY).or_default().push(handle);
    if T::KEY != ObjKey::Tag {
        added
            .gids
            .entry(T::KEY)
            .or_default()
            .push(obj.db_saga_id().unwrap().to_owned());
    }
}

/// `DbRandomTest.setUp`: ten objects of each class.
fn random_setup(db: &mut DbGeneric) -> Added {
    let mut added = Added::default();
    let mut trans = db.transaction_begin("Add test objects", false);
    for _ in 0..10 {
        add_object::<Person>(db, &mut trans, &mut added);
        add_object::<Family>(db, &mut trans, &mut added);
        add_object::<Event>(db, &mut trans, &mut added);
        add_object::<Place>(db, &mut trans, &mut added);
        add_object::<Repository>(db, &mut trans, &mut added);
        add_object::<Source>(db, &mut trans, &mut added);
        add_object::<Citation>(db, &mut trans, &mut added);
        add_object::<Media>(db, &mut trans, &mut added);
        add_object::<Note>(db, &mut trans, &mut added);
        add_object::<Tag>(db, &mut trans, &mut added);
    }
    db.transaction_commit(&mut trans).unwrap();
    added
}

/// `DbRandomTest.tearDown`.
fn random_teardown(db: &mut DbGeneric, added: &Added) {
    let mut trans = db.transaction_begin("Remove test objects", false);
    for key in CLASSES {
        for handle in &added.handles[&key] {
            db.remove(key, handle, &mut trans);
        }
    }
    db.transaction_commit(&mut trans).unwrap();
}

/// Run a `DbRandomTest` case on every storage.
fn random_case(case: impl Fn(&mut DbGeneric, &Added)) {
    for (name, mut db, _dir) in databases() {
        let added = random_setup(&mut db);
        case(&mut db, &added);
        random_teardown(&mut db, &added);
        assert_eq!(db.get_total(), 0, "{name}");
        db.close().unwrap();
    }
}

#[test]
fn test_number_of() {
    random_case(|db, added| {
        for key in CLASSES {
            assert_eq!(db.get_number_of(key), added.handles[&key].len());
        }
    });
}

/// `__get_handles_test`, for `test_get_person_handles` to `test_get_tag_handles`.
#[test]
fn test_get_handles() {
    random_case(|db, added| {
        for key in CLASSES {
            let handles = db.get_handles(key);
            assert_eq!(handles.len(), db.get_number_of(key));
            for handle in handles {
                assert!(added.handles[&key].contains(&handle));
            }
        }
    });
}

/// `__get_handles_test` with `sort_handles=True`, for `test_get_person_handles_sort`, `test_get_family_handles_sort`, `test_get_place_handles_sort`, `test_get_source_handles_sort`, `test_get_citation_handles_sort`, `test_get_media_handles_sort` and `test_get_tag_handles_sort`. The collation key here is the string itself; `crates/saga-calc/tests/dbsort_oracle.rs` checks the order with the locale's.
#[test]
fn test_get_handles_sort() {
    random_case(|db, added| {
        for key in [
            ObjKey::Person,
            ObjKey::Family,
            ObjKey::Place,
            ObjKey::Source,
            ObjKey::Citation,
            ObjKey::Media,
            ObjKey::Tag,
        ] {
            let handles = db.get_handles_sorted(key, &str::to_owned);
            assert_eq!(handles.len(), db.get_number_of(key));
            for handle in handles {
                assert!(added.handles[&key].contains(&handle));
            }
        }
    });
}

/// `__get_gids_test`, for `test_get_person_gids` to `test_get_note_gids`.
#[test]
fn test_get_gids() {
    random_case(|db, added| {
        for key in &CLASSES[..9] {
            let gids = db.get_saga_ids(*key);
            assert_eq!(gids.len(), db.get_number_of(*key));
            for gid in gids {
                assert!(added.gids[key].contains(&gid));
            }
        }
    });
}

fn from_handle<T: DbObject>(db: &DbGeneric) {
    for handle in db.get_handles(T::KEY) {
        let obj: T = db.get_from_handle(&handle).unwrap();
        assert_eq!(obj.handle(), Some(&handle));
    }
}

/// `__get_from_handle_test`, for `test_get_person_from_handle` to `test_get_tag_from_handle`.
#[test]
fn test_get_from_handle() {
    random_case(|db, _| {
        from_handle::<Person>(db);
        from_handle::<Family>(db);
        from_handle::<Event>(db);
        from_handle::<Place>(db);
        from_handle::<Repository>(db);
        from_handle::<Source>(db);
        from_handle::<Citation>(db);
        from_handle::<Media>(db);
        from_handle::<Note>(db);
        from_handle::<Tag>(db);
    });
}

fn from_gid<T: DbObject>(db: &DbGeneric) {
    for gid in db.get_saga_ids(T::KEY) {
        let obj: T = db.get_from_saga_id(&gid).unwrap().unwrap();
        assert_eq!(obj.db_saga_id(), Some(gid.as_str()));
    }
}

/// `__get_from_gid_test`, for `test_get_person_from_gid` to `test_get_note_from_gid`.
#[test]
fn test_get_from_gid() {
    random_case(|db, _| {
        from_gid::<Person>(db);
        from_gid::<Family>(db);
        from_gid::<Event>(db);
        from_gid::<Place>(db);
        from_gid::<Repository>(db);
        from_gid::<Source>(db);
        from_gid::<Citation>(db);
        from_gid::<Media>(db);
        from_gid::<Note>(db);
    });
}

/// `test_get_tag_from_name`.
#[test]
fn test_get_tag_from_name() {
    random_case(|db, added| {
        for (i, handle) in added.handles[&ObjKey::Tag].iter().enumerate() {
            let tag = db.get_tag_from_name(&format!("Tag{i}")).unwrap().unwrap();
            assert_eq!(tag.handle(), Some(handle));
        }
    });
}

/// `test_has_person_handle` to `test_has_tag_handle`.
#[test]
fn test_has_handle() {
    random_case(|db, added| {
        for key in CLASSES {
            for handle in &added.handles[&key] {
                assert!(db.has_handle(key, handle));
            }
        }
    });
}

/// `test_has_person_saga_id` to `test_has_note_saga_id`.
#[test]
fn test_has_saga_id() {
    random_case(|db, added| {
        for key in &CLASSES[..9] {
            for gid in &added.gids[key] {
                assert!(db.has_saga_id(*key, gid));
            }
        }
    });
}

/// `__get_cursor_test`, for `test_get_person_cursor` to `test_get_tag_cursor`: the cursor gives each row as the raw data of its handle.
#[test]
fn test_get_cursor() {
    random_case(|db, _| {
        for key in CLASSES {
            for row in db.iter_raw_data(key) {
                let (handle, data1) = row.unwrap();
                let data2 = db.get_raw_data(key, &handle).unwrap();
                assert_eq!(data1, data2);
            }
        }
    });
}

/// `__iter_handles_test`, for `test_iter_person_handles` to `test_iter_tag_handles`.
#[test]
fn test_iter_handles() {
    random_case(|db, added| {
        for key in CLASSES {
            for handle in db.iter_handles(key) {
                assert!(added.handles[&key].contains(&handle));
            }
        }
    });
}

/// `__iter_objects_test`, for `test_iter_people` to `test_iter_tags`.
#[test]
fn test_iter_objects() {
    random_case(|db, _| {
        assert_eq!(db.iter_people().filter(Result::is_ok).count(), 10);
        assert_eq!(db.iter_families().filter(Result::is_ok).count(), 10);
        assert_eq!(db.iter_events().filter(Result::is_ok).count(), 10);
        assert_eq!(db.iter_places().filter(Result::is_ok).count(), 10);
        assert_eq!(db.iter_repositories().filter(Result::is_ok).count(), 10);
        assert_eq!(db.iter_sources().filter(Result::is_ok).count(), 10);
        assert_eq!(db.iter_citations().filter(Result::is_ok).count(), 10);
        assert_eq!(db.iter_media().filter(Result::is_ok).count(), 10);
        assert_eq!(db.iter_notes().filter(Result::is_ok).count(), 10);
        assert_eq!(db.iter_tags().filter(Result::is_ok).count(), 10);
    });
}

/// `DbRandomTest.test_no_default_handle`.
#[test]
fn test_no_default_handle() {
    random_case(|db, _| {
        db.set_default_person_handle(None);
        assert_eq!(db.get_default_handle(), None);
        assert!(db.get_default_person().unwrap().is_none());
        assert!(db.find_initial_person().unwrap().is_some());
    });
}

/// `DbRandomTest.test_default_handle`.
#[test]
fn test_default_handle() {
    random_case(|db, added| {
        let default_handle = added.handles[&ObjKey::Person][0].clone();
        db.set_default_person_handle(Some(&default_handle));
        assert_eq!(db.get_default_handle(), Some(default_handle.clone()));
        let person = db.get_default_person().unwrap().unwrap();
        assert_eq!(person.handle(), Some(&default_handle));
        let person = db.find_initial_person().unwrap().unwrap();
        assert_eq!(person.handle(), Some(&default_handle));
    });
}

/// `DbRandomTest.test_get_total`.
#[test]
fn test_get_total() {
    random_case(|db, added| {
        let total: usize = added.handles.values().map(Vec::len).sum();
        assert_eq!(db.get_total(), total);
    });
}

/// Run a `DbEmptyTest` case on every storage.
fn empty_case(case: impl Fn(&mut DbGeneric)) {
    for (_, mut db, _dir) in databases() {
        case(&mut db);
        db.close().unwrap();
    }
}

/// `DbEmptyTest.test_metadata`.
#[test]
fn test_metadata() {
    empty_case(|db| {
        db.set_metadata("test-key", Value::from("test-value"));
        assert_eq!(
            db.get_metadata("test-key", Value::Array(Vec::new())),
            Value::from("test-value")
        );
    });
}

/// `DbEmptyTest.test_metadata_missing`.
#[test]
fn test_metadata_missing() {
    empty_case(|db| {
        assert_eq!(
            db.get_metadata("missing-key", Value::Array(Vec::new())),
            Value::Array(Vec::new())
        );
    });
}

/// `DbEmptyTest.test_metadata_default`.
#[test]
fn test_metadata_default() {
    empty_case(|db| {
        assert_eq!(
            db.get_metadata("missing-key", Value::from("default-value")),
            Value::from("default-value")
        );
    });
}

/// `DbEmptyTest.test_no_default_handle`.
#[test]
fn test_empty_no_default_handle() {
    empty_case(|db| {
        assert_eq!(db.get_default_handle(), None);
        assert!(db.get_default_person().unwrap().is_none());
        assert!(db.find_initial_person().unwrap().is_none());
    });
}

/// `DbEmptyTest.test_researcher`.
#[test]
fn test_researcher() {
    empty_case(|db| {
        let res1 = Researcher {
            street: "street".to_owned(),
            locality: "locality".to_owned(),
            city: "city".to_owned(),
            county: "county".to_owned(),
            state: "state".to_owned(),
            country: "country".to_owned(),
            postal: "postal".to_owned(),
            phone: "phone".to_owned(),
            name: "name".to_owned(),
            addr: "addr".to_owned(),
            email: "email".to_owned(),
        };
        db.set_researcher(&res1);
        let res2 = db.get_researcher();
        assert_eq!(res1.serialize(), res2.serialize());
    });
}

/// `DbEmptyTest.test_name_group_mapping`.
#[test]
fn test_name_group_mapping() {
    empty_case(|db| {
        db.set_name_group_mapping("Clark", Some("Clarke"));
        assert_eq!(db.get_name_group_mapping("Clark"), "Clarke");
    });
}

/// `DbEmptyTest.test_get_total`.
#[test]
fn test_empty_get_total() {
    empty_case(|db| assert_eq!(db.get_total(), 0));
}

/// `DbPersonTest.setUp`: ten people, five surnames, two given names; returns the surnames added.
fn person_setup(db: &mut DbGeneric) -> Vec<String> {
    let mut all_surnames = Vec::new();
    let mut trans = db.transaction_begin("Add test objects", false);
    for (gender, first_name, surname) in [
        (Person::MALE, "John", "Allen"),
        (Person::MALE, "John", "Baker"),
        (Person::MALE, "John", "Clark"),
        (Person::FEMALE, "John", "Davis"),
        (Person::UNKNOWN, "John", "Evans"),
        (Person::FEMALE, "Mary", "Allen"),
        (Person::FEMALE, "Mary", "Baker"),
        (Person::FEMALE, "Mary", "Clark"),
        (Person::MALE, "Mary", "Davis"),
        (Person::OTHER, "Mary", "Evans"),
    ] {
        let mut person = Person::new();
        person.gender = gender;
        person.primary_name.first_name = first_name.to_owned();
        let mut surname1 = Surname::new();
        surname1.surname = surname.to_owned();
        person.primary_name.surname_list = vec![surname1];
        all_surnames.push(surname.to_owned());
        db.add_person(&mut person, &mut trans, true).unwrap();
    }
    db.transaction_commit(&mut trans).unwrap();
    all_surnames
}

/// `DbPersonTest.tearDown`.
fn person_teardown(db: &mut DbGeneric) {
    let mut trans = db.transaction_begin("Remove test objects", false);
    for handle in db.get_person_handles() {
        db.remove_person(&handle, &mut trans);
    }
    db.transaction_commit(&mut trans).unwrap();
}

/// Run a `DbPersonTest` case on every storage.
fn person_case(case: impl Fn(&mut DbGeneric, &[String])) {
    for (name, mut db, _dir) in databases() {
        let all_surnames = person_setup(&mut db);
        case(&mut db, &all_surnames);
        person_teardown(&mut db);
        assert_eq!(db.get_total(), 0, "{name}");
        db.close().unwrap();
    }
}

/// `DbPersonTest.test_surname_list`.
#[test]
fn test_surname_list() {
    person_case(|db, all_surnames| {
        let surname_list = db.get_surname_list();
        assert!(!surname_list.is_empty());
        for surname in surname_list {
            assert!(all_surnames.contains(&surname), "{surname}");
        }
    });
}

/// `DbPersonTest.test_gender_stats`.
#[test]
fn test_gender_stats() {
    person_case(|db, _| {
        let stats = db.gender_stats.clone();
        assert_eq!(stats.name_stats("John"), (3, 1, 1));
        assert_eq!(stats.name_stats("Mary"), (1, 3, 1));
        db.save_gender_stats(&stats);
        let saved = db.get_gender_stats();
        assert_eq!(saved["John"], (3, 1, 1));
        assert_eq!(saved["Mary"], (1, 3, 1));
    });
}

/// An action that records an object without changing it, as a merge does with the one it keeps: once undone, it is not done again over a newer change of that object.
#[test]
fn redo_does_not_write_back_an_object_left_as_it_was() {
    saga_db::clock::set_fixed(Some(1_798_675_200.0));
    let mut db = DbGeneric::new();
    let mut kept = Note::new("kept");
    let handle = db
        .with_txn("add", |db, trans| db.add_note(&mut kept, trans, true))
        .unwrap();
    db.with_txn("merge", |db, trans| {
        db.commit_note(&mut kept.clone(), trans, None);
        db.add_note(&mut Note::new("other"), trans, true)
    })
    .unwrap();
    assert!(db.undo().unwrap());
    db.with_txn("edit", |db, trans| -> Result<(), saga_db::DbError> {
        let mut note = db.get_note_from_handle(&handle)?;
        note.set("newer");
        db.commit_note(&mut note, trans, None);
        Ok(())
    })
    .unwrap();
    assert_eq!(db.get_undodb().redo_count(), 0);
    assert_eq!(db.get_note_from_handle(&handle).unwrap().get(), "newer");
}
