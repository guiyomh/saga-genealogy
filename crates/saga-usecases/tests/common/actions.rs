//! What a user does to a tree, in the words of the examples.

use saga_db::DbGeneric;
use saga_db::dbconst::{ALL_KEYS, ObjKey};
use saga_usecases::edit::{SaveError, delete_event, delete_family, delete_person};
use saga_usecases::{delete, edit::Saved};

use super::invented::{label, named};

/// Delete a record as the window of its kind does.
pub(crate) fn delete_record(db: &mut DbGeneric, key: ObjKey, handle: &str) -> Saved {
    match key {
        ObjKey::Person => delete_person(db, handle),
        ObjKey::Family => delete_family(db, handle),
        ObjKey::Event => delete_event(db, handle),
        _ => delete::delete_object(db, key, handle),
    }
}

/// The record that these words name: "person Martin, Jean", "family of Martin, Jean", or the label of another one ("note A note", "event Birth: 1850").
pub(crate) fn record(db: &DbGeneric, what: &str) -> (ObjKey, String) {
    if let Some(name) = what.strip_prefix("person ") {
        return (ObjKey::Person, named(db, name));
    }
    if let Some(name) = what.strip_prefix("family of ") {
        let person = db.get_person_from_handle(&named(db, name)).unwrap();
        return (ObjKey::Family, person.family_list[0].clone());
    }
    let all = ALL_KEYS.iter();
    let mut all = all.flat_map(|key| db.get_handles(*key).into_iter().map(|h| (*key, h)));
    let found = all.find(|(key, handle)| label(db, *key, handle) == what);
    found.unwrap_or_else(|| panic!("no {what}"))
}

/// Delete what these words name; the text of the refusal, if it is.
pub(crate) fn delete(db: &mut DbGeneric, what: &str) -> Result<(), String> {
    let (key, handle) = record(db, what);
    match delete_record(db, key, &handle) {
        Ok(_) => Ok(()),
        Err(SaveError::Dialog { title, text }) => Err(format!("{title} {text}")),
        Err(error) => panic!("{error:?}"),
    }
}

/// The references of a tree that lead nowhere.
pub(crate) fn astray(db: &DbGeneric) -> Vec<String> {
    let there = |handle: &str| ALL_KEYS.iter().any(|key| db.has_handle(*key, handle));
    let mut astray = Vec::new();
    for (from, record) in super::invented::stored(db) {
        let mut todo = vec![&record];
        while let Some(value) = todo.pop() {
            match value {
                serde_json::Value::Object(map) => {
                    for (key, value) in map {
                        // A handle by itself, or a list of them.
                        let links = [
                            "ref",
                            "place",
                            "source_handle",
                            "father_handle",
                            "mother_handle",
                        ]
                        .contains(&key.as_str())
                            || [
                                "family_list",
                                "parent_family_list",
                                "note_list",
                                "citation_list",
                                "tag_list",
                            ]
                            .contains(&key.as_str());
                        if links {
                            let handles = value.as_array().cloned().unwrap_or(vec![value.clone()]);
                            let handles = handles.iter().filter_map(|h| h.as_str());
                            let lost = handles.filter(|h| !h.is_empty() && !there(h));
                            astray.extend(lost.map(|h| format!("{from}: {key} {h}")));
                        }
                        todo.push(value);
                    }
                }
                serde_json::Value::Array(list) => todo.extend(list),
                _ => {}
            }
        }
    }
    astray
}
