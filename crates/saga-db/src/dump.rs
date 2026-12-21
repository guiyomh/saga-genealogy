//! The database as JSON, in the form `port/tools/oracle/gramps_cli.py` writes Gramps' database (`dump`), so that the two compare.
//!
//! Not a Gramps module: the oracle's view of a database, used by the tests of every file format.

use saga_model::baseobj::BaseObject;
use serde_json::{Map, Value, json};

use crate::dbconst::ObjKey;
use crate::generic::DbGeneric;

/// The tables in the order of `gramps_cli.TABLES`.
const TABLES: [ObjKey; 10] = [
    ObjKey::Person,
    ObjKey::Family,
    ObjKey::Source,
    ObjKey::Event,
    ObjKey::Media,
    ObjKey::Place,
    ObjKey::Repository,
    ObjKey::Note,
    ObjKey::Tag,
    ObjKey::Citation,
];

/// `gramps_cli.dump`: every object's state by class then handle, and the metadata importers set.
pub fn dump(db: &DbGeneric) -> Value {
    let mut tables = Map::new();
    for key in TABLES {
        let mut handles = db.get_handles(key);
        handles.sort();
        let mut rows = Map::new();
        for handle in handles {
            let data = db
                .get_raw_data(key, &handle)
                .cloned()
                .unwrap_or(Value::Null);
            rows.insert(handle, data);
        }
        tables.insert(key.class_name().to_owned(), Value::Object(rows));
    }
    let mut name_groups = Map::new();
    for surname in db.get_name_group_keys() {
        let group = db.get_name_group_mapping(&surname);
        name_groups.insert(surname, Value::from(group));
    }
    let bookmarks = [
        ("", &db.bookmarks),
        ("family_", &db.family_bookmarks),
        ("event_", &db.event_bookmarks),
        ("place_", &db.place_bookmarks),
        ("source_", &db.source_bookmarks),
        ("citation_", &db.citation_bookmarks),
        ("repo_", &db.repo_bookmarks),
        ("media_", &db.media_bookmarks),
        ("note_", &db.note_bookmarks),
    ];
    let bookmarks: Map<String, Value> = bookmarks
        .iter()
        .map(|(kind, list)| ((*kind).to_owned(), json!(list.get())))
        .collect();
    json!({
        "tables": tables,
        "researcher": db.get_researcher().get_object_state(),
        "default_person_handle": db.get_default_handle(),
        "mediapath": db.get_mediapath(),
        "name_groups": name_groups,
        "bookmarks": bookmarks,
    })
}
