//! The rebuild tools of gramps/plugins/tool/ (`rebuild.py`, `rebuildrefmap.py`, `rebuildgenderstat.py`) on example.gramps, against Gramps (`port/tools/oracle/rebuild_fixture.py`).

mod common;

use saga_calc::tool::rebuild::rebuild;
use saga_calc::tool::rebuildgenderstat::rebuild_gender_stat;
use saga_calc::tool::rebuildrefmap::rebuild_ref_map;
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use serde_json::{Value, json};

const KEYS: [ObjKey; 10] = [
    ObjKey::Person,
    ObjKey::Family,
    ObjKey::Event,
    ObjKey::Place,
    ObjKey::Source,
    ObjKey::Citation,
    ObjKey::Media,
    ObjKey::Repository,
    ObjKey::Note,
    ObjKey::Tag,
];

/// Every row of the reference table, sorted: `[obj_handle, obj_class, ref_handle, ref_class]`.
fn references(db: &DbGeneric) -> Vec<Value> {
    let mut rows = Vec::new();
    for key in KEYS {
        for handle in db.get_handles(key) {
            for (ref_class, ref_handle) in db.storage().get_references(&handle).unwrap() {
                rows.push(json!([handle, key.class_name(), ref_handle, ref_class]));
            }
        }
    }
    rows.sort_by_key(|row| row.to_string());
    rows
}

fn sorted(rows: &[Value]) -> Vec<Value> {
    let mut rows = rows.to_vec();
    rows.sort_by_key(|row| row.to_string());
    rows
}

#[test]
fn rebuild_ref_map_matches_gramps() {
    let fixture = common::fixture("rebuild_oracle.json");
    let mut db = common::example_db();
    let lines = rebuild_ref_map(&mut db).unwrap();
    assert_eq!(
        lines,
        [
            "Rebuilding reference maps...",
            "All reference maps have been rebuilt."
        ]
    );
    let expected = sorted(fixture["references"].as_array().unwrap());
    assert_eq!(references(&db), expected);
}

#[test]
fn rebuild_keeps_every_object_and_its_id() {
    let fixture = common::fixture("rebuild_oracle.json");
    let mut db = common::example_db();
    let before = saga_db::dump::dump(&db);
    let lines = rebuild(&mut db).unwrap();
    assert_eq!(
        lines,
        [
            "Rebuilding Secondary Indexes...",
            "All secondary indexes have been rebuilt."
        ]
    );
    assert_eq!(saga_db::dump::dump(&db), before);
    let found = KEYS.iter().filter(|key| **key != ObjKey::Tag).all(|key| {
        db.get_saga_ids(*key)
            .iter()
            .all(|id| db.get_raw_from_id_data(*key, id).is_some())
    });
    assert_eq!(Value::Bool(found), fixture["ids_found"]);
}

#[test]
fn rebuild_gender_stat_matches_gramps() {
    let fixture = common::fixture("rebuild_oracle.json");
    let mut db = common::example_db();
    let lines = rebuild_gender_stat(&mut db).unwrap();
    assert_eq!(lines.len(), 2);
    let stats: Vec<Value> = db
        .gender_stats
        .stats
        .iter()
        .map(|(name, (a, b, c))| json!([name, [a, b, c]]))
        .collect();
    assert_eq!(Value::Array(stats), fixture["gender_stats"]);
}

#[test]
fn rebuild_tools_do_nothing_on_a_read_only_tree() {
    let mut db = DbGeneric::new();
    db.readonly = true;
    assert!(rebuild(&mut db).unwrap().is_empty());
    assert!(rebuild_ref_map(&mut db).unwrap().is_empty());
    assert!(rebuild_gender_stat(&mut db).unwrap().is_empty());
}

#[test]
fn rebuilds_on_a_sqlite_tree() {
    let dir = std::env::temp_dir().join(format!("saga-rebuild-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("rebuild.saga");
    let _ = std::fs::remove_file(&path);
    let mut db = DbGeneric::create(&path, "rebuild").unwrap();
    let example = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/data/tests/example.gramps");
    saga_xml::importxml::import_data(
        &mut db,
        &example.to_string_lossy(),
        &saga_xml::importxml::ImportOptions::default(),
    )
    .unwrap();
    let before = references(&db);
    rebuild_ref_map(&mut db).unwrap();
    assert_eq!(references(&db), before);
    rebuild(&mut db).unwrap();
    assert!(db.get_person_from_saga_id("I0001").unwrap().is_some());
    assert!(db.get_place_from_saga_id("P0001").unwrap().is_some());
    db.close().unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
}
