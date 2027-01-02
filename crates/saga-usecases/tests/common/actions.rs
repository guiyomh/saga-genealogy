//! What a user does to a tree, in the words of the examples.

use std::collections::BTreeMap;

use saga_db::DbGeneric;
use saga_db::dbconst::{ALL_KEYS, ObjKey};
use saga_db::file::FileEnv;
use saga_model::person::{Gender, Person};
use saga_usecases::delete;
use saga_usecases::edit::{
    SaveError, Saved, delete_event, delete_family, delete_person, save_person,
};
use saga_usecases::merge::PersonMerge;
use saga_usecases::settings::set_home_person;
use saga_usecases::tools::repair;

use super::invented::{label, name, named};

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

/// Do what these words say: "delete" with the words of [`record`], "add", "rename … to …", "merge … into …", "home" with a name, "repair", "undo", "redo". Whether there was something to do.
pub(crate) fn act(db: &mut DbGeneric, what: &str) -> bool {
    let (verb, rest) = what.split_once(' ').unwrap_or((what, ""));
    match verb {
        "undo" => return db.undo().unwrap(),
        "redo" => return db.redo().unwrap(),
        "delete" => delete(db, rest).unwrap(),
        "add" => {
            let mut person = Person {
                primary_name: name(rest),
                gender: Gender::Male,
                ..Person::new()
            };
            save_person(db, &mut person).unwrap();
        }
        "rename" => {
            let (from, to) = rest.split_once(" to ").expect("rename … to …");
            let mut person = db.get_person_from_handle(&named(db, from)).unwrap();
            person.primary_name = name(to);
            save_person(db, &mut person).unwrap();
        }
        "merge" => {
            let (gone, kept) = rest.split_once(" into ").expect("merge … into …");
            let merge = PersonMerge::new(db, &named(db, kept), &named(db, gone));
            merge.unwrap().execute(db).unwrap();
        }
        "repair" => {
            let env = FileEnv::from_vars(BTreeMap::new());
            assert!(repair(db, env).unwrap().is_some());
        }
        "home" => assert!(set_home_person(db, &named(db, rest))),
        _ => panic!("unknown action {what}"),
    }
    true
}

/// A GEDCOM file with this person.
pub(crate) fn one_person(who: &str) -> String {
    let (last, first) = who.split_once(", ").expect("a name");
    format!("0 HEAD\n1 SOUR Test\n1 CHAR UTF-8\n0 @I1@ INDI\n1 NAME {first} /{last}/\n0 TRLR\n")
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
                            "famc",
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

/// The people and the families of whom only one leads to the other.
pub(crate) fn one_way(db: &DbGeneric) -> Vec<String> {
    let mut from_people = Vec::new();
    for person in db.iter_people().map(Result::unwrap) {
        let who = person.handle.unwrap();
        let parents = person.parent_family_list.iter();
        from_people.extend(parents.map(|f| format!("{who} is a child of {f}")));
        let couples = person.family_list.iter();
        from_people.extend(couples.map(|f| format!("{who} is a parent of {f}")));
    }
    let mut from_families = Vec::new();
    for family in db.iter_families().map(Result::unwrap) {
        let handle = family.handle.unwrap();
        let children = family.child_ref_list.iter();
        let children = children.filter_map(|c| c.r#ref.as_ref());
        from_families.extend(children.map(|c| format!("{c} is a child of {handle}")));
        let parents = [&family.father_handle, &family.mother_handle];
        let parents = parents.into_iter().flatten();
        from_families.extend(parents.map(|p| format!("{p} is a parent of {handle}")));
    }
    from_people.sort();
    from_families.sort();
    let alone = |list: &[String], other: &[String]| -> Vec<String> {
        let alone = list.iter().filter(|link| !other.contains(link));
        alone.cloned().collect()
    };
    [
        alone(&from_people, &from_families),
        alone(&from_families, &from_people),
    ]
    .concat()
}

/// The name of someone.
pub(crate) fn who(db: &DbGeneric, handle: &str) -> String {
    let label = label(db, ObjKey::Person, handle);
    label["person ".len()..].to_owned()
}
