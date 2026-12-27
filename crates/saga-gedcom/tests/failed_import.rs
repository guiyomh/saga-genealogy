//! An import that fails leaves the tree as it found it (`port/notes.md`, M9): the importers borrow the tree, where they took it and gave back an empty one when they could not start.

use std::path::{Path, PathBuf};

use saga_db::{DbError, DbGeneric};
use saga_gedcom::importgedcom::{GedcomOptions, import_data_with};
use saga_model::person::Person;
use saga_model::place::Place;

/// A tree of one person and one place whose stored record is not JSON any more, as a damaged file gives.
fn damaged_tree(path: &Path) -> DbGeneric {
    let _ = std::fs::remove_file(path);
    let mut db = DbGeneric::create(path, "Damaged").unwrap();
    db.with_txn("add", |db, trans| {
        db.add_person(&mut Person::default(), trans, true)?;
        db.add_place(&mut Place::default(), trans, true)?;
        Ok::<_, DbError>(())
    })
    .unwrap();
    db.close().unwrap();
    rusqlite::Connection::open(path)
        .unwrap()
        .execute("UPDATE place SET json_data = 'damaged'", [])
        .unwrap();
    DbGeneric::load(path, false).unwrap()
}

#[test]
fn a_gedcom_import_that_cannot_start_keeps_the_tree() {
    let dir = std::env::temp_dir().join(format!("saga-failed-import-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("tree.saga");
    let mut db = damaged_tree(&path);
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/witnesses/witnesses.ged");
    let outcome = import_data_with(&mut db, &file.to_string_lossy(), GedcomOptions::gramps());
    assert!(outcome.info.is_none());
    assert!(!outcome.notify_error.is_empty());
    // The tree is still the one of the file, with its person.
    assert_eq!(db.get_save_path(), Some(path.as_path()));
    assert_eq!(db.get_number_of_people(), 1);
    db.close().unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
}
