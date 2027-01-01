//! gramps/plugins/tool/check.py, "Check and Repair Database", against Gramps (`port/tools/oracle/check_fixture.py`): what the command line prints, and every table after the tool ran, on a small tree broken on purpose and on example.gramps.

mod common;

use saga_calc::display_name::displayer;
use saga_calc::tool::check::{Problem, check, repair, verify};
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
use saga_model::tableobj::TableObject;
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
    // The example's media path is `{GRAMPS_RESOURCES}/example/gramps`; the oracle runs Gramps with `SAGA_RESOURCES` set to `upstream/`.
    let mut vars: std::collections::BTreeMap<String, String> = std::env::vars().collect();
    let upstream = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../upstream");
    vars.insert(
        "SAGA_RESOURCES".to_owned(),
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

/// Fill `db` with the tree the oracle broke on purpose.
fn break_tree(db: &mut DbGeneric, tree: &Value) {
    let mut trans = db.transaction_begin("broken tree", false);
    for item in tree["initial"].as_array().unwrap() {
        let state = &item[1];
        match item[0].as_str().unwrap() {
            "Person" => commit_state::<Person>(db, &mut trans, state),
            "Family" => commit_state::<Family>(db, &mut trans, state),
            "Event" => commit_state::<Event>(db, &mut trans, state),
            "Place" => commit_state::<Place>(db, &mut trans, state),
            "Source" => commit_state::<Source>(db, &mut trans, state),
            "Citation" => commit_state::<Citation>(db, &mut trans, state),
            "Media" => commit_state::<Media>(db, &mut trans, state),
            "Repository" => commit_state::<Repository>(db, &mut trans, state),
            "Note" => commit_state::<Note>(db, &mut trans, state),
            other => panic!("class {other}"),
        }
    }
    db.transaction_commit(&mut trans).unwrap();
    db.name_formats = tree["name_formats"].as_array().unwrap().clone();
}

#[test]
fn check_repairs_the_broken_tree_as_gramps() {
    clock::set_fixed(Some(FIXED_TIME));
    let record = common::fixture("check_oracle.json");
    let tree = &record["tree"];
    let mut db = DbGeneric::new();
    break_tree(&mut db, tree);

    let printed = run(&mut db);
    // Saga's words for "Gramps ID" (`port/notes.md`, M9).
    let expected = tree["printed"].as_str().unwrap();
    // Gramps does not tell the links to parents' families that do not exist: one of Erin, one of Fay (`docs/specs/reparer.md`).
    let erin = "\tWhite, Erin was removed from the family of Unknown\n";
    let fay = "\tGreen, Fay was removed from the family of Smith, Adam and Smith, Eve\n";
    let fay_unknown = "\tGreen, Fay was removed from the family of Unknown\n";
    let expected = expected
        .replace("Gramps ID", "ID")
        .replacen("9 broken child", "11 broken child", 1)
        .replacen(erin, &erin.repeat(2), 1)
        .replacen(fay, &format!("{fay}{fay_unknown}"), 1);
    assert_eq!(printed, expected);
    let mut after = tree["after"].clone();
    // Gramps erases the checksum of a file it cannot read, one on the web included; Saga keeps it.
    for item in tree["initial"].as_array().unwrap() {
        if item[0] == "Media" {
            let media = &mut after["tables"]["Media"][item[1]["handle"].as_str().unwrap()];
            media["checksum"] = item[1]["checksum"].clone();
        }
    }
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

/// Saga's verification: it finds what the repair then corrects, and leaves the tree and the application as they were.
#[test]
fn verify_changes_nothing_and_finds_what_repair_corrects() {
    clock::set_fixed(Some(FIXED_TIME));
    let dir = std::env::temp_dir().join(format!("saga-check-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("broken.saga");
    let mut db = DbGeneric::create(&path, "Broken").unwrap();
    break_tree(&mut db, &common::fixture("check_oracle.json")["tree"]);
    displayer().clear_custom_formats();
    let state = |db: &DbGeneric| {
        let formats = displayer().get_name_format(false, false, false).len();
        (
            saga_db::dump::dump(db),
            db.name_formats.clone(),
            db.get_event_roles(),
            formats,
        )
    };
    let before = state(&db);
    let env = FileEnv::from_vars(std::env::vars().collect());

    let found = verify(&mut db, env.clone()).unwrap();
    assert_eq!(state(&db), before);
    for (problem, name) in [
        (Problem::ParentMissing, "a missing parent"),
        (Problem::ChildMissing, "a missing child"),
        (Problem::ParentsSwapped, "swapped parents"),
        (Problem::EmptyRecord, "an empty record"),
        (Problem::NameFormat, "a name format"),
        (Problem::NoteLink, "a link of a note"),
        (Problem::PlaceNames, "the names of a place"),
        (Problem::ControlCharacters, "control characters"),
        (Problem::FileMissing, "a missing file"),
        (Problem::RoleTwice, "a role"),
    ] {
        assert!(
            found.findings.iter().any(|f| f.problem == problem),
            "{name}: {:#?}",
            found.findings
        );
    }

    let notes: Vec<Note> = db.iter_objects::<Note>().map(Result::unwrap).collect();
    clock::set_fixed(Some(FIXED_TIME + 1000.));
    let done = repair(&mut db, env.clone()).unwrap().unwrap();
    assert_eq!(done.findings, found.findings);
    assert_eq!(done.text, found.text);
    // A note without a problem is not touched, its change time included.
    let wrong: Vec<&str> = done
        .findings
        .iter()
        .filter_map(|f| f.record.as_ref())
        .map(|(_, handle)| handle.as_str())
        .collect();
    for note in notes {
        let handle = note.handle().unwrap();
        if !wrong.contains(&handle.as_str()) {
            assert_eq!(db.get_from_handle::<Note>(handle).unwrap(), note);
        }
    }

    let left = verify(&mut db, env).unwrap();
    assert!(
        left.findings
            .iter()
            .all(|f| f.problem == Problem::FileMissing),
        "{:#?}",
        left.findings
    );
    db.close().unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
}
