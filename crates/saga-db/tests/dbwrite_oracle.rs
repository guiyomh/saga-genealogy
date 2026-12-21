//! The `DbWriteBase` methods of gramps/gen/db/base.py (`saga_db::write`) against Gramps, on the steps `port/tools/oracle/dbwrite_fixture.py` recorded on example.gramps: each step's transaction description or exception, then the people and families the steps changed, those they removed, the home person and `set_birth_death_index` of everyone.

use std::path::Path;

use saga_db::clock;
use saga_db::exceptions::DbException;
use saga_db::generic::{DbError, DbGeneric};
use saga_model::baseobj::BaseObject;
use saga_model::childreftype::ChildRefType;
use saga_model::family::Family;
use saga_model::grampstype::GrampsType;
use saga_model::person::Person;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_xml::importxml::{ImportOptions, import_data};
use serde_json::{Value, json};

/// `gramps_cli.FIXED_TIME`.
const FIXED_TIME: f64 = 1775692800.0;

fn oracle() -> Value {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/dbwrite_oracle.json"
    ))
    .expect("run `just oracle` to write tests/data/dbwrite_oracle.json");
    serde_json::from_str(&text).expect("valid JSON")
}

fn example_db() -> DbGeneric {
    let example =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../upstream/data/tests/example.gramps");
    let mut db = DbGeneric::new();
    import_data(
        &mut db,
        &example.to_string_lossy(),
        &ImportOptions::default(),
    )
    .expect("import example.gramps");
    db
}

fn person(db: &DbGeneric, gid: &str) -> Person {
    db.get_person_from_gramps_id(gid)
        .expect("read")
        .expect("person")
}

fn family(db: &DbGeneric, gid: &str) -> Family {
    db.get_family_from_gramps_id(gid)
        .expect("read")
        .expect("family")
}

fn handle_of<T: BasicPrimaryObject>(obj: &T) -> String {
    obj.get_handle().cloned().expect("handle")
}

/// `object_to_dict` without the change time, as the fixture records it.
fn state<T: BaseObject>(obj: &T) -> Value {
    let mut value = obj.get_object_state();
    value.as_object_mut().expect("object").remove("change");
    value
}

fn arg<'a>(step: &'a Value, key: &str) -> &'a str {
    step[key].as_str().expect(key)
}

fn run(db: &mut DbGeneric, step: &Value) -> Value {
    let mut trans = db.transaction_begin("step", false);
    let result: Result<(), DbError> = match arg(step, "op") {
        "add_child_to_family" => {
            let mut fam = family(db, arg(step, "family"));
            let mut child = person(db, arg(step, "child"));
            let mrel = ChildRefType::from_value(step["mrel"].as_i64().expect("mrel") as i32);
            let frel = ChildRefType::from_value(step["frel"].as_i64().expect("frel") as i32);
            db.add_child_to_family(&mut fam, &mut child, mrel, frel, &mut trans);
            Ok(())
        }
        "remove_child_from_family" => {
            let child = handle_of(&person(db, arg(step, "child")));
            let fam = handle_of(&family(db, arg(step, "family")));
            db.remove_child_from_family(&child, &fam, &mut trans)
        }
        "remove_parent_from_family" => {
            let parent = handle_of(&person(db, arg(step, "person")));
            let fam = handle_of(&family(db, arg(step, "family")));
            db.remove_parent_from_family(&parent, &fam, &mut trans)
        }
        "delete_person_from_database" => {
            let p = person(db, arg(step, "person"));
            db.delete_person_from_database(&p, &mut trans)
        }
        "remove_family_relationships" => {
            let fam = handle_of(&family(db, arg(step, "family")));
            db.remove_family_relationships(&fam, &mut trans)
        }
        other => panic!("unknown step {other}"),
    };
    let mut out = step.clone();
    let out_map = out.as_object_mut().expect("step");
    out_map.remove("description");
    out_map.remove("error");
    match result {
        Ok(()) => {
            out_map.insert("description".into(), json!(trans.get_description()));
            db.transaction_commit(&mut trans).expect("commit");
        }
        Err(DbError::Exception(DbException::TransactionCancel(_))) => {
            db.transaction_abort(&mut trans);
            out_map.insert("error".into(), json!("DbTransactionCancel"));
        }
        Err(err) => panic!("{err}"),
    }
    out
}

#[test]
fn write_methods_match_gramps() {
    clock::set_fixed(Some(FIXED_TIME));
    let oracle = oracle();
    let mut db = example_db();
    let before_people: Vec<String> = db.get_person_gramps_ids();
    let before_families: Vec<String> = db.get_family_gramps_ids();
    for step in oracle["steps"].as_array().expect("steps") {
        assert_eq!(&run(&mut db, step), step);
    }
    for (gid, expected) in oracle["people"].as_object().expect("people") {
        assert_eq!(&state(&person(&db, gid)), expected, "person {gid}");
    }
    for (gid, expected) in oracle["families"].as_object().expect("families") {
        assert_eq!(&state(&family(&db, gid)), expected, "family {gid}");
    }
    let after_people = db.get_person_gramps_ids();
    let mut removed: Vec<&String> = before_people
        .iter()
        .filter(|g| !after_people.contains(g))
        .collect();
    removed.sort();
    assert_eq!(json!(removed), oracle["removed_people"]);
    let after_families = db.get_family_gramps_ids();
    let mut removed: Vec<&String> = before_families
        .iter()
        .filter(|g| !after_families.contains(g))
        .collect();
    removed.sort();
    assert_eq!(json!(removed), oracle["removed_families"]);
    assert_eq!(json!(db.get_default_handle()), oracle["home"]);
    for (gid, expected) in oracle["indexes"].as_object().expect("indexes") {
        let mut p = person(&db, gid);
        db.set_birth_death_index(&mut p).expect("index");
        assert_eq!(
            json!([p.birth_ref_index, p.death_ref_index]),
            *expected,
            "{gid}"
        );
    }
}
