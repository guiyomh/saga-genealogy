//! What undoing and redoing give back: the examples of `docs/specs/examples/undo.toml`, which the user reads, and trees and actions drawn at random. The specification is `docs/specs/annuler.md`.

mod common;

use std::collections::BTreeMap;

use common::invented::{Invented, everyone, stored, tables, texts, tree};
use common::{TempDir, actions, drawn};
use proptest::prelude::*;
use saga_db::DbGeneric;
use saga_db::dbconst::{ALL_KEYS, ObjKey};
use saga_db::user::NoUser;
use saga_usecases::edit::{redo_label, undo_label};
use saga_usecases::exchange::import_into_tree;
use toml::{Table, Value};

const EXAMPLES: &str = include_str!("../../../docs/specs/examples/undo.toml");

#[test]
fn each_undo_gives_back_what_is_expected() {
    let file: Table = EXAMPLES.parse().expect("the examples are TOML");
    assert_eq!(file.len(), 1, "example");
    let dir = TempDir::new("undo");
    let mut wrong = Vec::new();
    for (n, example) in tables(&file, "example").iter().enumerate() {
        for key in example.keys() {
            let known = ["name", "tree", "do", "after", "home", "undo", "redo"];
            assert!(known.contains(&key.as_str()), "unknown key {key}");
        }
        let name = texts(example, "name")[0];
        let path = dir.file(&format!("{n}.saga"));
        let mut written = Invented::on(DbGeneric::create(&path, "Tree").unwrap());
        written.people(&tables(example, "tree"));
        let open = || DbGeneric::load(&path, false).unwrap();
        written.done().close().unwrap();
        let mut db = open();
        for what in texts(example, "do") {
            if what == "close and open again" {
                db.close().unwrap();
                db = open();
            } else if let Some(who) = what.strip_prefix("import ") {
                // As the window does: the tree is closed for the time of the import.
                db.close().unwrap();
                let file = dir.file("import.ged");
                std::fs::write(&file, actions::one_person(who)).unwrap();
                import_into_tree(&path, &file, Box::new(NoUser)).unwrap();
                db = open();
            } else {
                actions::act(&mut db, what);
            }
        }
        let home = db.get_default_person().unwrap();
        let home = home.map(|person| {
            let handle = person.handle.unwrap();
            actions::who(&db, &handle)
        });
        let mut said = Table::new();
        for (key, text) in [
            ("home", home),
            ("undo", undo_label(&db)),
            ("redo", redo_label(&db)),
        ] {
            said.extend(text.map(|text| (key.to_owned(), Value::from(text))));
        }
        let mut expected = example.clone();
        expected.retain(|key, _| ["home", "undo", "redo"].contains(&key));
        let people = everyone(&db);
        if (&people, &said) != (&tables(example, "after"), &expected) {
            let people: Vec<String> = people.iter().map(ToString::to_string).collect();
            wrong.push(format!("## {name}\n{}said\n{said}", people.join("--\n")));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// All that a tree holds: each record, and what leads to it.
type Whole = BTreeMap<String, (serde_json::Value, Vec<(String, String)>)>;

fn whole(db: &DbGeneric) -> Whole {
    let led = |handle: String, record| {
        let mut from = db.find_backlink_handles(&handle, None);
        from.sort();
        (handle, (record, from))
    };
    let records = stored(db).into_iter();
    records
        .map(|(handle, record)| led(handle, record))
        .collect()
}

/// Whether two trees are the same; if not, the records that differ.
fn same(found: &Whole, expected: &Whole) -> Result<(), TestCaseError> {
    let only = |a: &Whole, b: &Whole| -> Vec<String> {
        let different = a
            .iter()
            .filter(|(handle, record)| b.get(*handle) != Some(record));
        different
            .map(|(handle, record)| format!("{handle} {record:?}"))
            .collect()
    };
    let nothing: [Vec<String>; 2] = Default::default();
    prop_assert_eq!([only(found, expected), only(expected, found)], nothing);
    Ok(())
}

/// Something to do to a tree, whatever it holds.
fn draw(db: &DbGeneric, kind: usize, which: prop::sample::Index) -> Option<String> {
    let mut people: Vec<String> = db.get_handles(ObjKey::Person);
    people.sort();
    let one = || actions::who(db, which.get(&people));
    Some(match kind {
        0 => "add Martin, Zoé".to_owned(),
        _ if people.is_empty() => return None,
        1 => format!("rename {} to Petit, Xavier", one()),
        2 => format!("delete person {}", one()),
        _ => return None,
    })
}

/// Going back through all that was done gives each time the tree of before, and going forward again the tree of after.
#[test]
fn every_step_is_taken_back_and_done_again() {
    let step = (0usize..5, any::<prop::sample::Index>());
    let steps = prop::collection::vec(step, 1..7);
    drawn::runner(60)
        .run(&(drawn::people(), steps), |(people, steps)| {
            let mut db = tree(&people);
            let mut known = vec![whole(&db)];
            for (kind, which) in steps {
                match draw(&db, kind, which) {
                    Some(what) => prop_assert!(actions::act(&mut db, &what)),
                    // Any other record.
                    None => {
                        let keys = ALL_KEYS.iter().filter(|key| **key != ObjKey::Person);
                        let all = keys.flat_map(|key| {
                            let mut handles = db.get_handles(*key);
                            handles.sort();
                            handles.into_iter().map(|handle| (*key, handle))
                        });
                        let all: Vec<_> = all.collect();
                        if all.is_empty() {
                            continue;
                        }
                        let (key, handle) = which.get(&all);
                        prop_assert!(actions::delete_record(&mut db, *key, handle).is_ok());
                    }
                }
                // An action that changes nothing is not one to undo: the writing of the drawn tree is the first of the list.
                if db.get_undodb().undo_count() > known.len() {
                    known.push(whole(&db));
                } else {
                    same(&whole(&db), &known[known.len() - 1])?;
                }
            }
            for before in known.iter().rev().skip(1) {
                prop_assert!(actions::act(&mut db, "undo"));
                same(&whole(&db), before)?;
            }
            // What is left is the writing of the drawn tree.
            prop_assert_eq!(db.get_undodb().undo_count(), 1);
            for after in &known[1..] {
                prop_assert!(actions::act(&mut db, "redo"));
                same(&whole(&db), after)?;
            }
            prop_assert!(!actions::act(&mut db, "redo"));
            Ok(())
        })
        .unwrap();
}
