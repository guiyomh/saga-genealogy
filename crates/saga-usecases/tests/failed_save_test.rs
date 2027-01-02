//! A save that fails leaves the tree as it was, and the next one does not keep what it had begun: `DbTxn.__exit__` of gramps/gen/db/txn.py aborts the transaction on an exception.

mod common;

use common::TempDir;
use saga_db::DbGeneric;
use saga_db::dbconst::ObjKey;
use saga_db::sqlite::SqliteStorage;
use saga_model::childref::ChildRef;
use saga_model::family::Family;
use saga_model::person::Person;
use saga_usecases::edit;
use serde_json::Value;

/// A handle no object has, as a damaged tree may hold.
const MISSING: &str = "missing";

fn some(text: &str) -> Option<String> {
    Some(text.to_owned())
}

fn person(handle: &str, families: &[&str]) -> Person {
    Person {
        handle: some(handle),
        saga_id: some(handle),
        family_list: families.iter().map(|&f| f.to_owned()).collect(),
        ..Person::new()
    }
}

/// A father, the home person, whose first family is there and whose second is not.
fn tree(mut db: DbGeneric) -> DbGeneric {
    let mut txn = db.transaction_begin("", true);
    db.commit(
        &mut person("father", &["family", MISSING]),
        &mut txn,
        Some(1.0),
    );
    db.commit(&mut person("mother", &["family"]), &mut txn, Some(1.0));
    db.commit(&mut person("other", &[]), &mut txn, Some(1.0));
    db.commit(
        &mut Family {
            handle: some("family"),
            saga_id: some("family"),
            father_handle: some("father"),
            mother_handle: some("mother"),
            ..Family::new()
        },
        &mut txn,
        Some(1.0),
    );
    db.transaction_commit(&mut txn).unwrap();
    db.set_default_person_handle(Some("father"));
    db
}

/// Every object of the tree, and its home person.
fn state(db: &DbGeneric) -> Vec<(ObjKey, String, Option<Value>)> {
    let mut all: Vec<_> = [ObjKey::Person, ObjKey::Family]
        .into_iter()
        .flat_map(|key| {
            db.get_handles(key)
                .into_iter()
                .map(move |handle| (key, handle))
        })
        .map(|(key, handle)| {
            let data = db.get_raw_data(key, &handle);
            (key, handle, data)
        })
        .collect();
    all.push((
        ObjKey::Person,
        db.get_default_handle().unwrap_or_default(),
        None,
    ));
    all
}

/// `fail` fails and changes nothing; the save after it keeps only its own change, and one undo takes it back.
fn check(db: DbGeneric, fail: impl Fn(&mut DbGeneric) -> edit::Saved) {
    let mut db = tree(db);
    let before = state(&db);
    assert!(matches!(fail(&mut db), Err(edit::SaveError::Db(_))));
    assert_eq!(state(&db), before);

    let mut other: Person = db.get_from_handle("other").unwrap();
    other.private = true;
    edit::save_person(&mut db, &mut other).unwrap().unwrap();
    assert!(db.undo().unwrap());
    assert_eq!(state(&db), before);
}

fn on_every_storage(tag: &str, fail: impl Fn(&mut DbGeneric) -> edit::Saved) {
    check(DbGeneric::new(), &fail);
    let dir = TempDir::new(tag);
    let storage = SqliteStorage::create(&dir.file("tree.saga")).unwrap();
    check(DbGeneric::with_storage(Box::new(storage)), &fail);
}

/// `delete_person_from_database` takes the father out of his first family, then does not find the second.
#[test]
fn a_failed_deletion_is_taken_back() {
    on_every_storage("failed-deletion", |db| edit::delete_person(db, "father"));
}

/// `EditFamily.save` gives the new family to its parents and children first; the family is then refused for want of a Gramps ID, the ID format being wrong.
#[test]
fn a_failed_new_family_is_taken_back() {
    on_every_storage("failed-family", |db| {
        db.set_id_prefix(ObjKey::Family, Some("F%d%d"));
        edit::save_family(
            db,
            &mut Family {
                handle: some("new"),
                father_handle: some("mother"),
                child_ref_list: vec![ChildRef {
                    r#ref: some("other"),
                    ..ChildRef::default()
                }],
                ..Family::new()
            },
        )
    });
}

/// The note typed in a citation's editor is written with the citation: a refused save leaves no note, so that saving again does not make two (`port/notes.md`, M9).
#[test]
fn a_refused_citation_leaves_no_note() {
    use saga_model::citation::Citation;
    use saga_model::notebase::NoteBase;
    use saga_model::src::Source;

    let mut db = DbGeneric::new();
    // No source is selected: the save is refused.
    let mut citation = Citation::new();
    let refused = edit::save_citation_with(&mut db, &mut citation, "seen in the register", "", &[]);
    assert!(matches!(refused, Err(edit::SaveError::Dialog { .. })));
    assert_eq!(db.get_number_of_notes(), 0);

    // Saved again with its source, it has one note, and one undo takes both away.
    let mut source = Source::new();
    source.set_title("Register".to_owned());
    edit::save_source(&mut db, &mut source).unwrap();
    let mut citation = Citation::new();
    citation.set_reference_handle(source.handle.clone());
    edit::save_citation_with(&mut db, &mut citation, "seen in the register", "", &[]).unwrap();
    assert_eq!(db.get_number_of_notes(), 1);
    let saved = db
        .get_citation_from_handle(citation.handle.as_ref().unwrap())
        .unwrap();
    let note = db.get_note_from_handle(&saved.get_note_list()[0]).unwrap();
    assert_eq!(note.get(), "seen in the register");
    assert!(db.undo().unwrap());
    assert_eq!(db.get_number_of_notes(), 0);
    assert_eq!(db.get_number_of_citations(), 0);
}
