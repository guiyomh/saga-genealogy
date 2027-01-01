//! Saga's own storage tests (M5): transactions on every storage, storage errors, the format version of `.saga` files, and the attributes `close` writes and `load` reads back. Gramps' own cases are in `db_test.rs`.

use saga_model::person::Gender;
use std::path::{Path, PathBuf};

use saga_db::dbconst::ObjKey;
use saga_db::exceptions::DbException;
use saga_db::sqlite::{FORMAT_KEY, FORMAT_VERSION, SqliteStorage};
use saga_db::storage::{MemoryStorage, Storage, StorageError};
use saga_db::{DbError, DbGeneric};
use saga_model::person::Person;
use saga_model::researcher::Researcher;
use saga_model::tableobj::TableObject;
use serde_json::{Value, json};

/// A directory removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "saga-storage-{tag}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn open(path: &Path) -> DbGeneric {
    DbGeneric::with_storage(Box::new(SqliteStorage::open(path, false).unwrap()))
}

fn add_person(db: &mut DbGeneric, trans: &mut saga_db::DbTxn) -> String {
    let mut person = Person::default();
    db.add_person(&mut person, trans, true).unwrap()
}

/// `transaction_abort` leaves the database as `transaction_begin` found it, on every storage; the attributes kept outside the storage (bookmarks) stay, as in Gramps.
#[test]
fn transaction_abort_rolls_back() {
    let dir = TempDir::new("abort");
    let storages: Vec<Box<dyn Storage>> = vec![
        Box::new(MemoryStorage::new()),
        Box::new(SqliteStorage::in_memory().unwrap()),
        Box::new(SqliteStorage::create(&dir.file("abort.saga")).unwrap()),
    ];
    for storage in storages {
        let mut db = DbGeneric::with_storage(storage);
        let mut trans = db.transaction_begin("first", false);
        let kept = add_person(&mut db, &mut trans);
        db.transaction_commit(&mut trans).unwrap();
        let mut trans = db.transaction_begin("second", true);
        let dropped = add_person(&mut db, &mut trans);
        db.set_name_group_mapping("Clark", Some("Clarke"));
        db.set_metadata("media-path", json!("/somewhere"));
        db.bookmarks.append(dropped.clone());
        db.remove_person(&kept, &mut trans);
        db.transaction_abort(&mut trans);
        assert_eq!(db.get_person_handles(), vec![kept.clone()]);
        assert!(db.find_backlink_handles(&dropped, None).is_empty());
        assert!(!db.has_name_group_key("Clark"));
        assert_eq!(db.get_mediapath(), None);
        assert_eq!(db.bookmarks.get(), &[dropped]);
        db.close().unwrap();
    }
}

/// A write that fails makes `transaction_commit` fail and roll back.
#[test]
fn failed_write_fails_the_commit() {
    let dir = TempDir::new("readonly");
    let path = dir.file("tree.saga");
    DbGeneric::with_storage(Box::new(SqliteStorage::create(&path).unwrap()))
        .close()
        .unwrap();
    let mut db = DbGeneric::with_storage(Box::new(SqliteStorage::open(&path, true).unwrap()));
    let mut trans = db.transaction_begin("write", false);
    add_person(&mut db, &mut trans);
    let err = db.transaction_commit(&mut trans).unwrap_err();
    assert!(
        matches!(err, DbError::Storage(StorageError::ReadOnly(_))),
        "{err}"
    );
    assert_eq!(db.get_number_of_people(), 0);
    db.readonly = true;
    db.close().unwrap();
}

/// The error of an aborted transaction is gone with it: the next transaction is not refused for it.
#[test]
fn an_aborted_write_error_does_not_fail_the_next_transaction() {
    let dir = TempDir::new("aborted-error");
    let path = dir.file("tree.saga");
    DbGeneric::with_storage(Box::new(SqliteStorage::create(&path).unwrap()))
        .close()
        .unwrap();
    let mut db = DbGeneric::with_storage(Box::new(SqliteStorage::open(&path, true).unwrap()));
    let mut trans = db.transaction_begin("write", false);
    add_person(&mut db, &mut trans);
    db.transaction_abort(&mut trans);
    let mut trans = db.transaction_begin("nothing", false);
    db.transaction_commit(&mut trans).unwrap();
    db.readonly = true;
    db.close().unwrap();
}

/// A tree of one person whose stored record is not JSON any more, as a damaged file gives: the tree and the person's handle.
fn tree_with_a_damaged_person(path: &Path) -> (DbGeneric, String) {
    let mut db = DbGeneric::create(path, "Damaged").unwrap();
    let handle = db
        .with_txn("add", |db, trans| Ok::<_, DbError>(add_person(db, trans)))
        .unwrap();
    db.close().unwrap();
    rusqlite::Connection::open(path)
        .unwrap()
        .execute("UPDATE person SET json_data = 'damaged'", [])
        .unwrap();
    (DbGeneric::load(path, false).unwrap(), handle)
}

/// A record that cannot be read is an error of the storage, not a missing handle (`port/notes.md`, M9).
#[test]
fn an_unreadable_record_is_not_a_missing_handle() {
    let dir = TempDir::new("unreadable");
    let (mut db, handle) = tree_with_a_damaged_person(&dir.file("tree.saga"));
    let err = db.get_person_from_handle(&handle).unwrap_err();
    assert!(
        matches!(err, DbError::Storage(StorageError::Corrupt(_))),
        "{err}"
    );
    assert!(matches!(
        db.iter_people().next(),
        Some(Err(DbError::Storage(StorageError::Corrupt(_))))
    ));
    assert!(matches!(
        db.iter_raw_data(ObjKey::Person).next(),
        Some(Err(DbError::Storage(StorageError::Corrupt(_))))
    ));
    db.close().unwrap();
}

/// A read that failed before a transaction does not fail that transaction: only what fails inside it does (`port/notes.md`, M9).
#[test]
fn a_failed_read_does_not_fail_the_next_transaction() {
    let dir = TempDir::new("stale-error");
    let (mut db, handle) = tree_with_a_damaged_person(&dir.file("tree.saga"));
    assert_eq!(db.get_raw_data(ObjKey::Person, &handle), None);
    let mut trans = db.transaction_begin("tag", false);
    let mut tag = saga_model::tag::Tag::new();
    tag.set_name("kept");
    db.add_tag(&mut tag, &mut trans);
    db.transaction_commit(&mut trans).unwrap();
    assert_eq!(db.get_number_of_tags(), 1);
    db.close().unwrap();
}

/// A transaction dropped without a commit is rolled back, on an early return as on an error of the block; committed, it is kept.
#[test]
fn a_transaction_left_open_is_rolled_back() {
    let mut db = DbGeneric::with_storage(Box::new(SqliteStorage::in_memory().unwrap()));
    {
        let mut transaction = db.transaction("dropped", false);
        let (db, trans) = transaction.parts();
        add_person(db, trans);
    }
    assert_eq!(db.get_number_of_people(), 0);
    let failed: Result<(), DbError> = db.with_batch_txn("failed", |db, trans| {
        add_person(db, trans);
        Err(DbError::Changed)
    });
    assert_eq!(failed, Err(DbError::Changed));
    assert_eq!(db.get_number_of_people(), 0);
    let mut transaction = db.transaction("kept", true);
    let (inner, trans) = transaction.parts();
    add_person(inner, trans);
    transaction.commit().unwrap();
    assert_eq!(db.get_number_of_people(), 1);
    // A transaction opened afterwards is not disturbed by the ones rolled back.
    db.with_txn("next", |db, trans| Ok::<_, DbError>(add_person(db, trans)))
        .unwrap();
    assert_eq!(db.get_number_of_people(), 2);
}

/// A tree that is dropped without `close` leaves no lock behind and keeps its bookmarks.
#[test]
fn a_dropped_tree_is_closed() {
    let dir = TempDir::new("dropped");
    let path = dir.file("tree.saga");
    let mut db = DbGeneric::create(&path, "Dropped").unwrap();
    assert!(saga_db::utils::lock_path(&path).is_file());
    db.bookmarks.append("h1".to_owned());
    // A copy read meanwhile is not the holder of the lock: it leaves it, even made writable.
    let mut copy = DbGeneric::load_snapshot(&path).unwrap();
    copy.readonly = false;
    drop(copy);
    assert!(saga_db::utils::lock_path(&path).is_file());
    drop(db);
    assert!(!saga_db::utils::lock_path(&path).is_file());
    let db = DbGeneric::load(&path, true).unwrap();
    assert_eq!(db.bookmarks.get(), ["h1".to_owned()]);
}

/// An undo that the storage refuses undoes nothing: the transaction is still the one to undo, nothing is to redo, and no screen is told of a change.
#[test]
fn a_failed_undo_stays_to_undo() {
    use std::cell::Cell;
    use std::rc::Rc;

    let dir = TempDir::new("undo");
    let path = dir.file("tree.saga");
    let mut db = DbGeneric::create(&path, "Undo").unwrap();
    db.with_txn("add", |db, trans| Ok::<_, DbError>(add_person(db, trans)))
        .unwrap();
    let told = Rc::new(Cell::new(0));
    let count = Rc::clone(&told);
    db.connect(
        "person-delete",
        Box::new(move |_| count.set(count.get() + 1)),
    );
    // The table goes away under the tree, as a damaged file would have it.
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute("DROP TABLE person", [])
        .unwrap();
    assert!(matches!(db.undo(), Err(DbError::Storage(_))));
    assert_eq!(db.get_undodb().undo_count(), 1);
    assert_eq!(db.get_undodb().redo_count(), 0);
    assert_eq!(told.get(), 0);
}

/// A new file carries the format version; a newer one is refused with `DbVersionError`, an older one too while no upgrade exists.
#[test]
fn format_version_is_checked() {
    let dir = TempDir::new("version");
    let path = dir.file("tree.saga");
    let mut db = DbGeneric::with_storage(Box::new(SqliteStorage::create(&path).unwrap()));
    assert_eq!(
        db.get_metadata(FORMAT_KEY, Value::Null),
        json!(FORMAT_VERSION)
    );
    db.set_metadata(FORMAT_KEY, json!(FORMAT_VERSION + 1));
    db.close().unwrap();
    match SqliteStorage::open(&path, false) {
        Err(DbError::Exception(DbException::Version(found, min, max))) => {
            assert_eq!((found, min, max), (FORMAT_VERSION + 1, 2, FORMAT_VERSION));
        }
        other => panic!("{other:?}"),
    }
    let mut db = DbGeneric::with_storage(Box::new(
        SqliteStorage::create(&dir.file("old.saga")).unwrap(),
    ));
    // The version that named the ID `gramps_id`.
    db.set_metadata(FORMAT_KEY, json!(1));
    db.close().unwrap();
    assert!(matches!(
        SqliteStorage::open(&dir.file("old.saga"), false),
        Err(DbError::Exception(DbException::Version(1, 2, _)))
    ));
}

/// Files that are not Saga trees are refused; `create` never overwrites a file.
#[test]
fn other_files_are_refused() {
    let dir = TempDir::new("other");
    let text = dir.file("notes.saga");
    std::fs::write(&text, "not a database, just some text that is long enough").unwrap();
    assert!(matches!(
        SqliteStorage::open(&text, false),
        Err(DbError::NotSagaTree(_))
    ));
    assert!(matches!(
        SqliteStorage::create(&text),
        Err(DbError::Storage(_))
    ));
    assert_eq!(
        std::fs::read_to_string(&text).unwrap(),
        "not a database, just some text that is long enough"
    );
    assert!(matches!(
        SqliteStorage::open(&dir.file("missing.saga"), false),
        Err(DbError::Storage(_))
    ));
}

/// What `close` writes (`_set_all_metadata`) comes back at opening (`load`): name formats, researcher, bookmarks, ID counters.
#[test]
fn attributes_survive_reopening() {
    let dir = TempDir::new("attributes");
    let path = dir.file("tree.saga");
    let mut db = DbGeneric::with_storage(Box::new(SqliteStorage::create(&path).unwrap()));
    let mut trans = db.transaction_begin("add", false);
    let handle = add_person(&mut db, &mut trans);
    db.transaction_commit(&mut trans).unwrap();
    let owner = Researcher {
        name: "Owner".to_owned(),
        email: "owner@example.org".to_owned(),
        ..Researcher::default()
    };
    db.set_researcher(&owner);
    db.name_formats = vec![json!([1, "Custom", "%f %l", true])];
    db.bookmarks.append(handle.clone());
    db.note_bookmarks.append("N".to_owned());
    db.set_default_person_handle(Some(&handle));
    db.close().unwrap();

    let mut db = open(&path);
    assert_eq!(db.get_researcher(), &owner);
    assert_eq!(db.name_formats, vec![json!([1, "Custom", "%f %l", true])]);
    assert_eq!(db.bookmarks.get(), std::slice::from_ref(&handle));
    assert_eq!(db.note_bookmarks.get(), &["N".to_owned()]);
    assert_eq!(db.map_index(ObjKey::Person), 1);
    assert_eq!(db.get_default_handle(), Some(handle.clone()));
    let person = db.get_person_from_handle(&handle).unwrap();
    assert_eq!(person.handle(), Some(&handle));
    assert_eq!(db.find_next_person_saga_id().unwrap(), "I0001");
    db.close().unwrap();
}

/// The gender statistics and the sets of custom types `close` writes come back at the next opening; statistics are written only after a committed transaction, as Gramps writes them when `has_changed`.
#[test]
fn gender_stats_and_custom_types_survive_reopening() {
    use saga_model::eventtype::EventType;
    use saga_model::sagatype::SagaType;

    let dir = TempDir::new("stats");
    let path = dir.file("tree.saga");
    let mut db = DbGeneric::with_storage(Box::new(SqliteStorage::create(&path).unwrap()));
    let mut trans = db.transaction_begin("add", false);
    let mut person = Person {
        gender: Person::FEMALE,
        ..Default::default()
    };
    person.primary_name.first_name = "Anna".to_owned();
    db.add_person(&mut person, &mut trans, true).unwrap();
    let mut event = saga_model::event::Event {
        r#type: EventType::from_string("Baptême civil"),
        ..Default::default()
    };
    db.add_event(&mut event, &mut trans, true).unwrap();
    db.transaction_commit(&mut trans).unwrap();
    assert!(db.get_gender_stats().is_empty(), "written at close");
    db.close().unwrap();

    let mut db = open(&path);
    assert_eq!(db.gender_stats.name_stats("Anna"), (0, 1, 0));
    assert_eq!(db.get_event_types(), vec!["Baptême civil".to_owned()]);
    assert_eq!(db.get_surname_list(), vec![String::new()]);
    db.close().unwrap();
}

/// Iterations read SQLite in pages: more rows than a page come back in insertion order.
#[test]
fn iteration_reads_every_page() {
    let mut db = DbGeneric::with_storage(Box::new(SqliteStorage::in_memory().unwrap()));
    let mut trans = db.transaction_begin("many", true);
    let handles: Vec<String> = (0..2500).map(|_| add_person(&mut db, &mut trans)).collect();
    db.transaction_commit(&mut trans).unwrap();
    let read: Vec<String> = db
        .iter_raw_data(ObjKey::Person)
        .map(|row| row.unwrap().0)
        .collect();
    assert_eq!(read, handles);
    assert_eq!(db.iter_people().count(), 2500);
}

/// `get_person_list_rows` (Saga's addition, `port/notes.md`, M7) gives the same rows as reading each person's JSON, on every storage, after adds, an update and a removal.
#[test]
fn person_list_rows_match_the_json() {
    use saga_db::storage::PersonListRow;
    use saga_model::name::Name;
    use saga_model::surname::Surname;
    use saga_model::surnamebase::SurnameBase;

    let dir = TempDir::new("rows");
    let storages: Vec<Box<dyn Storage>> = vec![
        Box::new(MemoryStorage::new()),
        Box::new(SqliteStorage::create(&dir.file("rows.saga")).unwrap()),
    ];
    for storage in storages {
        let mut db = DbGeneric::with_storage(storage);
        let mut trans = db.transaction_begin("people", false);
        let mut handles = Vec::new();
        for (given, surname, gender) in [
            ("Augustin", "Delorme", 1),
            ("Joséphine", "Le Bihan", 0),
            ("", "", 2),
            ("Marie-Anne", "Kervella", 0),
        ] {
            let mut name = Name::default();
            name.set_first_name(given);
            if !surname.is_empty() {
                let mut s = Surname::default();
                s.set_surname(surname);
                if surname == "Kervella" {
                    s.set_prefix("de");
                }
                name.add_surname(s);
            }
            let mut person = Person::default();
            person.set_primary_name(name);
            person.set_gender(Gender::of_stored(gender));
            handles.push(db.add_person(&mut person, &mut trans, true).unwrap());
        }
        db.transaction_commit(&mut trans).unwrap();

        let mut trans = db.transaction_begin("edit", false);
        let mut person = db.get_person_from_handle(&handles[0]).unwrap();
        person.set_gender(Gender::Other);
        db.commit_person(&mut person, &mut trans, None);
        db.remove_person(&handles[1], &mut trans);
        db.transaction_commit(&mut trans).unwrap();

        let mut expected: Vec<PersonListRow> = db
            .iter_raw_data(ObjKey::Person)
            .map(|row| {
                let (handle, data) = row.unwrap();
                PersonListRow::from_data(&handle, &data)
            })
            .collect();
        expected.sort_by(|a, b| a.handle.cmp(&b.handle));
        let mut rows = db.get_person_list_rows();
        rows.sort_by(|a, b| a.handle.cmp(&b.handle));
        assert_eq!(rows, expected);
        assert_eq!(rows.len(), 3);
        let row = |handle: &str| rows.iter().find(|r| r.handle == handle).unwrap();
        assert_eq!(row(&handles[0]).surname, "Delorme");
        assert_eq!(row(&handles[0]).given_name, "Augustin");
        assert_eq!(row(&handles[0]).gender, Gender::Other);
        assert!(row(&handles[0]).saga_id.starts_with('I'));
        assert_eq!(row(&handles[0]).prefix, "");
        assert_eq!(row(&handles[3]).prefix, "de");
        assert_eq!(row(&handles[2]).surname, "");
        assert_eq!(row(&handles[3]).given_name, "Marie-Anne");
    }
}

/// The query plan of a statement, as `EXPLAIN QUERY PLAN` gives it.
fn query_plan(path: &Path, sql: &str) -> String {
    let conn = rusqlite::Connection::open(path).unwrap();
    let mut stmt = conn.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).unwrap();
    let details = stmt
        .query_map([], |row| row.get::<_, String>(3))
        .unwrap()
        .collect::<rusqlite::Result<Vec<_>>>()
        .unwrap();
    details.join("\n")
}

/// The person list reads Saga's covering index `person_list`, not the `person` table and its JSON (`port/notes.md`, M7); a tree written before the index gets it when it is opened for writing, not when it is read.
#[test]
fn person_list_reads_its_covering_index() {
    const LIST: &str = "SELECT handle, saga_id, surname, given_name, gender FROM person";
    let dir = TempDir::new("listindex");
    let path = dir.file("list.saga");
    drop(SqliteStorage::create(&path).unwrap());
    assert_eq!(
        query_plan(&path, LIST),
        "SCAN person USING COVERING INDEX person_list"
    );

    rusqlite::Connection::open(&path)
        .unwrap()
        .execute_batch("DROP INDEX person_list;")
        .unwrap();
    assert_eq!(query_plan(&path, LIST), "SCAN person");
    drop(SqliteStorage::open(&path, true).unwrap());
    assert_eq!(query_plan(&path, LIST), "SCAN person");
    drop(SqliteStorage::open(&path, false).unwrap());
    assert_eq!(
        query_plan(&path, LIST),
        "SCAN person USING COVERING INDEX person_list"
    );
}

/// The references to the events no longer in the tree leave a person; an event that cannot be read is an error, and the person keeps them all.
#[test]
fn a_failed_reading_is_not_a_missing_event() {
    let dir = std::env::temp_dir().join(format!("saga-failed-reading-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("tree.saga");
    let _ = std::fs::remove_file(&path);
    let mut db = DbGeneric::create(&path, "Events").unwrap();
    let mut person = Person::default();
    let kept = db
        .with_txn("add", |db, trans| {
            db.add(&mut saga_model::event::Event::default(), trans, true)
        })
        .unwrap();
    for handle in [kept.as_str(), "deleted"] {
        person.event_ref_list.push(saga_model::eventref::EventRef {
            r#ref: Some(handle.to_owned()),
            ..Default::default()
        });
    }
    let mut saved = person.clone();
    db.set_birth_death_index(&mut saved).unwrap();
    assert_eq!(saved.event_ref_list.len(), 1);
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute("ALTER TABLE event RENAME TO elsewhere", [])
        .unwrap();
    assert!(db.set_birth_death_index(&mut person).is_err());
    assert_eq!(person.event_ref_list.len(), 2);
    drop(db);
    std::fs::remove_dir_all(&dir).unwrap();
}
