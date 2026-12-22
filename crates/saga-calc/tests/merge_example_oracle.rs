//! The merge queries of gramps/gen/merge/ on example.gramps, against Gramps: the merges of `EXAMPLE_MERGES` in `port/tools/oracle/merge_fixture.py`, one after the other in the same database, give Gramps' results and change the same objects in the same way; undoing them all gives back the database as it was.

mod common;

use saga_calc::merge::{
    MergeCitationQuery, MergeError, MergeEventQuery, MergeFamilyQuery, MergeMediaQuery,
    MergeNoteQuery, MergePersonQuery, MergePlaceQuery, MergeRepositoryQuery, MergeSourceQuery,
};
use saga_db::generic::DbGeneric;
use serde_json::{Map, Value, json};

const FIXED_TIME: f64 = 1775692800.0;

const CLASSES: [&str; 9] = [
    "Person",
    "Family",
    "Event",
    "Place",
    "Source",
    "Citation",
    "Repository",
    "Media",
    "Note",
];

fn snapshot(db: &DbGeneric) -> Value {
    saga_db::dump::dump(db)["tables"].clone()
}

fn merge(db: &mut DbGeneric, step: &Value) -> Result<(), MergeError> {
    let class = step["class"].as_str().expect("class");
    let primary = step["phoenix"].as_str().expect("phoenix");
    let secondary = step["titanic"].as_str().expect("titanic");
    macro_rules! pair {
        ($get:ident) => {
            (
                db.$get(primary).expect("read").expect("phoenix"),
                db.$get(secondary).expect("read").expect("titanic"),
            )
        };
    }
    match class {
        "Person" => {
            let (p, t) = pair!(get_person_from_gramps_id);
            MergePersonQuery::new(db, p, t)?.execute(true, None)?;
        }
        "Family" => {
            let (p, t) = pair!(get_family_from_gramps_id);
            let father = step["father_h"].as_str().map(str::to_owned);
            let mother = step["mother_h"].as_str().map(str::to_owned);
            MergeFamilyQuery::new(db, p, t, father, mother)?.execute()?;
        }
        "Event" => {
            let (p, t) = pair!(get_event_from_gramps_id);
            MergeEventQuery::new(db, p, t).execute()?;
        }
        "Place" => {
            let (p, t) = pair!(get_place_from_gramps_id);
            MergePlaceQuery::new(db, p, t).execute()?;
        }
        "Source" => {
            let (p, t) = pair!(get_source_from_gramps_id);
            MergeSourceQuery::new(db, p, t).execute()?;
        }
        "Citation" => {
            let (p, t) = pair!(get_citation_from_gramps_id);
            MergeCitationQuery::new(db, p, t).execute()?;
        }
        "Repository" => {
            let (p, t) = pair!(get_repository_from_gramps_id);
            MergeRepositoryQuery::new(db, p, t).execute()?;
        }
        "Media" => {
            let (p, t) = pair!(get_media_from_gramps_id);
            MergeMediaQuery::new(db, p, t).execute()?;
        }
        "Note" => {
            let (p, t) = pair!(get_note_from_gramps_id);
            MergeNoteQuery::new(db, p, t).execute()?;
        }
        other => panic!("class {other}"),
    }
    Ok(())
}

#[test]
fn example_merges_match_gramps() {
    saga_db::clock::set_fixed(Some(FIXED_TIME));
    let fixture = common::fixture("merge_example_oracle.json");
    let mut db = common::example_db();
    let before = snapshot(&db);
    assert_eq!(
        db.get_default_handle().as_deref(),
        fixture["home_before"].as_str()
    );
    for step in fixture["steps"].as_array().expect("steps") {
        let result = match merge(&mut db, step) {
            Ok(()) => json!("ok"),
            Err(MergeError::Merge(message)) => json!(["MergeError", message]),
            Err(err) => panic!("{step}: {err}"),
        };
        assert_eq!(result, step["result"], "{step}");
    }
    let after = snapshot(&db);
    let mut changed = Map::new();
    for class in CLASSES {
        let old = before[class].as_object().expect("table");
        let new = after[class].as_object().expect("table");
        let mut handles: Vec<&String> = old.keys().chain(new.keys()).collect();
        handles.sort();
        handles.dedup();
        let mut table = Map::new();
        for handle in handles {
            if old.get(handle) != new.get(handle) {
                table.insert(
                    handle.clone(),
                    new.get(handle).cloned().unwrap_or(Value::Null),
                );
            }
        }
        if !table.is_empty() {
            changed.insert(class.to_owned(), Value::Object(table));
        }
    }
    for class in CLASSES {
        let ours = changed.get(class).cloned().unwrap_or(json!({}));
        let theirs = fixture["changed"].get(class).cloned().unwrap_or(json!({}));
        let ours_map = ours.as_object().expect("map");
        let theirs_map = theirs.as_object().expect("map");
        for (handle, state) in theirs_map {
            assert_eq!(ours_map.get(handle), Some(state), "{class} {handle}");
        }
        assert_eq!(ours_map.len(), theirs_map.len(), "{class}: changed objects");
    }
    assert_eq!(
        db.get_default_handle().as_deref(),
        fixture["home_after"].as_str()
    );
    assert_eq!(fixture["undo_restores"], true);
    while db.undo().expect("undo") {}
    assert!(
        snapshot(&db) == before,
        "undoing every merge restores the tree"
    );
    saga_db::clock::set_fixed(None);
}
