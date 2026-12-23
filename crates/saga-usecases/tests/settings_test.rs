//! What a tree keeps beside its objects (`saga_usecases::settings`): written, kept when the tree is closed, outside the undo history.

mod common;

use common::TempDir;
use saga_db::DbGeneric;
use saga_usecases::{edit, settings};
use serde_json::json;

fn add_person(db: &mut DbGeneric, first_name: &str) -> String {
    let mut person = edit::empty_person();
    person.primary_name.set_first_name(first_name);
    edit::save_person(db, &mut person).unwrap();
    person.handle.unwrap()
}

/// The first person of a tree becomes its home person, only then.
#[test]
fn first_person_is_home_person() {
    let mut db = DbGeneric::new();
    let first = add_person(&mut db, "Anne");
    assert!(settings::first_person_saved(&mut db, &first));
    assert_eq!(db.get_default_handle(), Some(first.clone()));
    // A second person does not replace it.
    let second = add_person(&mut db, "Yves");
    assert!(!settings::first_person_saved(&mut db, &second));
    assert_eq!(db.get_default_handle(), Some(first));
}

#[test]
fn settings_are_kept_in_the_tree() {
    let dir = TempDir::new("settings");
    let path = dir.file("tree.saga");
    let mut db = DbGeneric::create(&path, "Tree").unwrap();
    assert_eq!(settings::active_person(&db), None);
    let first = add_person(&mut db, "Anne");
    let second = add_person(&mut db, "Yves");
    let last_undo = edit::undo_label(&db);
    assert!(settings::set_home_person(&mut db, &first));
    // A person the tree does not have is refused.
    assert!(!settings::set_home_person(&mut db, "missing"));
    settings::set_active_person(&mut db, &second);
    settings::set_media_path(&mut db, Some("/pictures"));
    settings::set_name_formats(&mut db, &[(-1, "Short".into(), "Given".into(), true)]);
    assert_eq!(edit::undo_label(&db), last_undo);
    db.close().unwrap();

    let mut db = DbGeneric::load(&path, false).unwrap();
    assert_eq!(db.get_default_handle(), Some(first));
    assert_eq!(settings::active_person(&db), Some(second));
    assert_eq!(db.get_mediapath().as_deref(), Some("/pictures"));
    assert_eq!(db.name_formats, [json!([-1, "Short", "Given", true])]);
    settings::set_media_path(&mut db, None);
    assert_eq!(db.get_mediapath(), None);
    db.close().unwrap();
}
