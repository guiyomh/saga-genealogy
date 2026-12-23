//! gramps/plugins/tool/check.py, "Check and Repair Database", against Gramps (`port/tools/oracle/check_fixture.py`): what the command line prints, and every table after the tool ran, on a small tree broken on purpose and on example.gramps.

mod common;

use saga_calc::display_name::displayer;
use saga_calc::tool::check::check;
use saga_db::file::FileEnv;
use saga_db::generic::{DbGeneric, DbObject};
use saga_db::{clock, id};
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::family::Family;
use saga_model::media::Media;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::repo::Repository;
use saga_model::src::Source;
use serde_json::{Map, Value};

const FIXED_TIME: f64 = 1775692800.0;

fn commit_state<T: DbObject>(db: &mut DbGeneric, trans: &mut saga_db::DbTxn, state: &Value) {
    let mut obj = T::default();
    obj.set_object_state(state).expect("state");
    db.commit(&mut obj, trans, None);
}

fn run(db: &mut DbGeneric) -> String {
    displayer().clear_custom_formats();
    id::set_det_id(true);
    // The example's media path is `{GRAMPS_RESOURCES}/example/gramps`; the oracle runs Gramps with `GRAMPS_RESOURCES` set to `upstream/`.
    let mut vars: std::collections::BTreeMap<String, String> = std::env::vars().collect();
    let upstream = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../upstream");
    vars.insert(
        "GRAMPS_RESOURCES".to_owned(),
        upstream.to_string_lossy().into_owned(),
    );
    let printed = check(db, FileEnv::from_vars(vars))
        .unwrap()
        .expect("not read-only");
    printed + "\n"
}

fn compare_tables(ours: &Value, theirs: &Value, what: &str) {
    for (class, table) in theirs.as_object().unwrap() {
        let mine = &ours[class];
        for (handle, obj) in table.as_object().unwrap() {
            assert_eq!(&mine[handle], obj, "{what}: {class} {handle}");
        }
        assert_eq!(
            mine.as_object().map(Map::len),
            table.as_object().map(Map::len),
            "{what}: number of {class} objects"
        );
    }
}

#[test]
fn check_repairs_the_broken_tree_as_gramps() {
    clock::set_fixed(Some(FIXED_TIME));
    let record = common::fixture("check_oracle.json");
    let tree = &record["tree"];
    let mut db = DbGeneric::new();
    let mut trans = db.transaction_begin("broken tree", false);
    for item in tree["initial"].as_array().unwrap() {
        let state = &item[1];
        match item[0].as_str().unwrap() {
            "Person" => commit_state::<Person>(&mut db, &mut trans, state),
            "Family" => commit_state::<Family>(&mut db, &mut trans, state),
            "Event" => commit_state::<Event>(&mut db, &mut trans, state),
            "Place" => commit_state::<Place>(&mut db, &mut trans, state),
            "Source" => commit_state::<Source>(&mut db, &mut trans, state),
            "Citation" => commit_state::<Citation>(&mut db, &mut trans, state),
            "Media" => commit_state::<Media>(&mut db, &mut trans, state),
            "Repository" => commit_state::<Repository>(&mut db, &mut trans, state),
            "Note" => commit_state::<Note>(&mut db, &mut trans, state),
            other => panic!("class {other}"),
        }
    }
    db.transaction_commit(&mut trans).unwrap();
    db.name_formats = tree["name_formats"].as_array().unwrap().clone();

    let printed = run(&mut db);
    // Saga's words for "Gramps ID" (`port/notes.md`, M9).
    let expected = tree["printed"].as_str().unwrap();
    assert_eq!(printed, expected.replace("Gramps ID", "ID"));
    let after = &tree["after"];
    compare_tables(
        &saga_db::dump::dump(&db)["tables"],
        &after["tables"],
        "tree",
    );
    assert_eq!(Value::from(db.name_formats.clone()), after["name_formats"]);
    let mut roles = db.get_event_roles();
    roles.sort();
    assert_eq!(Value::from(roles), after["event_roles"]);
}

#[test]
fn check_finds_no_error_in_example_as_gramps() {
    clock::set_fixed(Some(FIXED_TIME));
    let record = common::fixture("check_oracle.json");
    let example = &record["example"];
    let mut db = common::example_db();
    let before = saga_db::dump::dump(&db)["tables"].clone();
    let printed = run(&mut db);
    assert_eq!(printed, example["printed"].as_str().unwrap());
    let after = saga_db::dump::dump(&db)["tables"].clone();
    for (class, table) in after.as_object().unwrap() {
        let changed: Map<String, Value> = table
            .as_object()
            .unwrap()
            .iter()
            .filter(|(h, obj)| before[class].get(h.as_str()) != Some(obj))
            .map(|(h, obj)| (h.clone(), obj.clone()))
            .collect();
        assert_eq!(
            Value::Object(changed),
            example["changed"][class],
            "changed {class}"
        );
        let removed: Vec<&String> = before[class]
            .as_object()
            .unwrap()
            .keys()
            .filter(|h| table.get(h.as_str()).is_none())
            .collect();
        assert_eq!(
            serde_json::json!(removed),
            example["removed"][class],
            "removed {class}"
        );
    }
}
