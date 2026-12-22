//! The analysis and cleaning tools of gramps/plugins/tool/ (`finddupes.py`, `findloop.py`, `relcalc.py`, `removeunused.py`, `mergecitations.py`) against Gramps (`port/tools/oracle/tool_fixture.py`).

mod common;

use std::path::Path;

use saga_calc::dbread::ReadDb;
use saga_calc::merge::MergeError;
use saga_calc::relationship::RelationshipCalculator;
use saga_calc::tool::finddupes::DuplicatePeople;
use saga_calc::tool::findloop::{FindLoop, LoopRow};
use saga_calc::tool::mergecitations::{merge_citations, merged_message};
use saga_calc::tool::relcalc::relationship_text;
use saga_calc::tool::removeunused::{UnusedRow, collect_unused, do_remove};
use saga_db::dbconst::ObjKey;
use saga_db::generic::{DbGeneric, DbObject};
use saga_model::event::Event;
use saga_model::family::Family;
use saga_model::media::Media;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::repo::Repository;
use saga_model::src::Source;
use saga_model::tag::Tag;
use saga_xml::importxml::{ImportOptions, import_data};
use serde_json::{Map, Value, json};

fn tree_db() -> DbGeneric {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/relationship_tree.gramps");
    let mut db = DbGeneric::new();
    import_data(&mut db, &path.to_string_lossy(), &ImportOptions::default()).unwrap();
    db
}

fn rows(rows: &[LoopRow]) -> Value {
    Value::Array(
        rows.iter()
            .map(|r| {
                json!([
                    r.parent_id,
                    r.parent_name,
                    r.child_id,
                    r.child_name,
                    r.family_id,
                    r.loop_number
                ])
            })
            .collect(),
    )
}

#[test]
fn find_loop_matches_gramps() {
    let record = common::fixture("tool_oracle.json");
    let found = FindLoop::run(common::shared_example_db()).unwrap();
    assert_eq!(rows(&found), record["findloop"]["example"]);
    let found = FindLoop::run(&tree_db()).unwrap();
    assert_eq!(rows(&found), record["findloop"]["tree"]);
}

#[test]
fn find_duplicates_matches_gramps() {
    let record = common::fixture("tool_oracle.json");
    let db = common::shared_example_db();
    for run in record["finddupes"].as_array().unwrap() {
        let mut tool = DuplicatePeople::new(db);
        tool.use_soundex = run["soundex"].as_bool().unwrap();
        tool.find_potentials(run["threshold"].as_f64().unwrap())
            .unwrap();
        // Python's scores are ints or floats: compare them as floats.
        let map: Vec<(String, String, f64)> = tool
            .map
            .iter()
            .map(|(p1, (p2, c))| (p1.clone(), p2.clone(), *c))
            .collect();
        let expected: Vec<(String, String, f64)> = run["map"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                (
                    e[0].as_str().unwrap().to_owned(),
                    e[1].as_str().unwrap().to_owned(),
                    e[2].as_f64().unwrap(),
                )
            })
            .collect();
        assert_eq!(map, expected, "{} {}", run["threshold"], run["soundex"]);
        assert_eq!(json!(tool.list), run["list"]);
    }
}

fn check_relcalc(db: &dyn ReadDb, pairs: &Value) {
    let mut calculator = RelationshipCalculator::default();
    for pair in pairs.as_array().unwrap() {
        let active = db
            .get_person_from_handle(pair[0].as_str().unwrap())
            .unwrap();
        let other = db
            .get_person_from_handle(pair[1].as_str().unwrap())
            .unwrap();
        let text = relationship_text(db, &mut calculator, &active, &other).unwrap();
        assert_eq!(text, pair[2].as_str().unwrap(), "{pair}");
    }
}

#[test]
fn relationship_calculator_matches_gramps() {
    let record = common::fixture("tool_oracle.json");
    check_relcalc(common::shared_example_db(), &record["relcalc"]["example"]);
    check_relcalc(&tree_db(), &record["relcalc"]["tree"]);
}

const FIXED_TIME: f64 = 1775692800.0;

const TABLES: [&str; 10] = [
    "Person",
    "Family",
    "Event",
    "Place",
    "Source",
    "Citation",
    "Media",
    "Repository",
    "Note",
    "Tag",
];

fn snapshot(db: &DbGeneric) -> Value {
    saga_db::dump::dump(db)["tables"].clone()
}

/// The objects whose state differs between two snapshots, by class, with their new state (`null` when removed), as the fixture records them.
fn changed(before: &Value, after: &Value) -> Value {
    let mut out = Map::new();
    for class in TABLES {
        let empty = Map::new();
        let old = before[class].as_object().unwrap_or(&empty);
        let new = after[class].as_object().unwrap_or(&empty);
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
            out.insert(class.to_owned(), Value::Object(table));
        }
    }
    Value::Object(out)
}

fn refs_of<T: DbObject>(db: &DbGeneric) -> Value {
    let mut table = Map::new();
    for handle in db.get_handles(T::KEY) {
        let obj: T = db.get_from_handle(&handle).unwrap();
        let mut cites: Vec<String> = obj
            .get_referenced_handles_recursively()
            .into_iter()
            .filter(|(class, _)| class == "Citation")
            .map(|(_, h)| h)
            .collect();
        cites.sort();
        cites.dedup();
        table.insert(handle, json!(cites));
    }
    Value::Object(table)
}

/// `citation_refs` of the fixture: each citation's state, and the citations every other object references.
fn citation_refs(db: &DbGeneric) -> Value {
    let mut out = snapshot(db);
    let refs = [
        ("Person", refs_of::<Person>(db)),
        ("Family", refs_of::<Family>(db)),
        ("Event", refs_of::<Event>(db)),
        ("Place", refs_of::<Place>(db)),
        ("Source", refs_of::<Source>(db)),
        ("Media", refs_of::<Media>(db)),
        ("Repository", refs_of::<Repository>(db)),
        ("Note", refs_of::<Note>(db)),
        ("Tag", refs_of::<Tag>(db)),
    ];
    for (class, table) in refs {
        out[class] = table;
    }
    out
}

fn rows_json(rows: &[UnusedRow]) -> Value {
    Value::Array(
        rows.iter()
            .map(|r| json!([false, r.gramps_id, r.text, r.the_type, r.handle]))
            .collect(),
    )
}

#[test]
fn remove_unused_matches_gramps() {
    saga_db::clock::set_fixed(Some(FIXED_TIME));
    let record = common::fixture("tool_oracle.json");
    let mut db = common::example_db();
    let rows = collect_unused(&db, [true; 7]).unwrap();
    assert_eq!(rows_json(&rows), record["removeunused"]["rows"]);
    let before = snapshot(&db);
    do_remove(&mut db, &rows).unwrap();
    assert_eq!(
        changed(&before, &snapshot(&db)),
        record["removeunused"]["changed"]
    );
    // One undo brings every object back.
    assert!(db.undo().unwrap());
    assert_eq!(snapshot(&db), before);
}

#[test]
fn remove_unused_lists_only_the_selected_tables() {
    let db = common::shared_example_db();
    let rows = collect_unused(db, [false, false, false, false, false, false, true]).unwrap();
    assert!(!rows.is_empty());
    assert!(rows.iter().all(|r| r.the_type == "notes"));
}

#[test]
fn merge_citations_matches_gramps() {
    saga_db::clock::set_fixed(Some(FIXED_TIME));
    let record = common::fixture("tool_oracle.json");
    let dir = std::env::temp_dir().join(format!("saga-mergecitations-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (index, run) in record["mergecitations"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        // A SQLite tree: the in-memory storage copies the whole tree at each of the thousands of transactions.
        let mut db = sqlite_example(&dir.join(format!("{index}.saga")));
        let removed: Vec<&str> = run["removed_notes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| h.as_str().unwrap())
            .collect();
        if !removed.is_empty() {
            let mut trans = db.transaction_begin("clean", false);
            for handle in &removed {
                db.remove(ObjKey::Note, handle, &mut trans);
            }
            db.transaction_commit(&mut trans).unwrap();
        }
        let before = citation_refs(&db);
        let result = match merge_citations(
            &mut db,
            run["fields"].as_i64().unwrap(),
            run["dont_merge_notes"].as_bool().unwrap(),
        ) {
            Ok(n) => json!(merged_message(n)),
            Err(MergeError::Merge(message)) => json!(["MergeError", message]),
            Err(err) => panic!("{err}"),
        };
        assert_eq!(result, run["result"]);
        let ours = changed(&before, &citation_refs(&db));
        for class in TABLES {
            let empty = json!({});
            let ours_map = ours.get(class).unwrap_or(&empty).as_object().unwrap();
            let theirs_map = run["changed"]
                .get(class)
                .unwrap_or(&empty)
                .as_object()
                .unwrap();
            for (handle, state) in theirs_map {
                assert_eq!(ours_map.get(handle), Some(state), "{class} {handle}");
            }
            assert_eq!(ours_map.len(), theirs_map.len(), "{class}");
        }
        db.close().unwrap();
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

fn sqlite_example(path: &Path) -> DbGeneric {
    let mut db = DbGeneric::create(path, "example").unwrap();
    let example =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../upstream/data/tests/example.gramps");
    import_data(
        &mut db,
        &example.to_string_lossy(),
        &ImportOptions::default(),
    )
    .unwrap();
    db
}
