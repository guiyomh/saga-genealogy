//! `saga_calc::ReadDb` over `DbGeneric` against Gramps' `DbReadBase` over SQLite, on example.gramps (`port/tools/oracle/dbread_fixture.py`).

mod common;

use saga_calc::ReadDb;
use saga_calc::dbread::DbIter;
use saga_db::DbError;
use saga_model::baseobj::Handle;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::tableobj::TableObject;
use serde_json::{Value, json};

/// A lookup that gives an optional string.
type Lookup<'a> = Box<dyn Fn(&str) -> Option<String> + 'a>;

/// What one table gives through the read interface.
struct TableRead<'a> {
    count: usize,
    iter: DbIter<'a, Handle>,
    objects: Vec<Handle>,
    handles: Vec<Handle>,
    by_id: Lookup<'a>,
    gramps_id: Lookup<'a>,
}

fn by_id<T: TableObject>(found: Result<Option<T>, DbError>) -> Option<Handle> {
    found
        .expect("lookup by ID")
        .and_then(|obj| obj.handle().cloned())
}

macro_rules! table {
    ($db:expr, $get:ident, $get_id:ident, $handles:ident, $iter_handles:ident, $iter:ident, $count:ident) => {
        TableRead {
            count: $db.$count(),
            iter: $db.$iter_handles(),
            objects: $db
                .$iter()
                .take(8)
                .map(|obj| obj.expect("iterate").handle().cloned().unwrap_or_default())
                .collect(),
            handles: $db.$handles(),
            by_id: Box::new(|gid| by_id($db.$get_id(gid))),
            gramps_id: Box::new(|h| $db.$get(h).expect("get by handle").gramps_id().cloned()),
        }
    };
}

fn read_table<'a>(db: &'a dyn ReadDb, name: &str) -> TableRead<'a> {
    match name {
        "Person" => table!(
            db,
            get_person_from_handle,
            get_person_from_gramps_id,
            get_person_handles,
            iter_person_handles,
            iter_people,
            get_number_of_people
        ),
        "Family" => table!(
            db,
            get_family_from_handle,
            get_family_from_gramps_id,
            get_family_handles,
            iter_family_handles,
            iter_families,
            get_number_of_families
        ),
        "Event" => table!(
            db,
            get_event_from_handle,
            get_event_from_gramps_id,
            get_event_handles,
            iter_event_handles,
            iter_events,
            get_number_of_events
        ),
        "Place" => table!(
            db,
            get_place_from_handle,
            get_place_from_gramps_id,
            get_place_handles,
            iter_place_handles,
            iter_places,
            get_number_of_places
        ),
        "Source" => table!(
            db,
            get_source_from_handle,
            get_source_from_gramps_id,
            get_source_handles,
            iter_source_handles,
            iter_sources,
            get_number_of_sources
        ),
        "Citation" => table!(
            db,
            get_citation_from_handle,
            get_citation_from_gramps_id,
            get_citation_handles,
            iter_citation_handles,
            iter_citations,
            get_number_of_citations
        ),
        "Media" => table!(
            db,
            get_media_from_handle,
            get_media_from_gramps_id,
            get_media_handles,
            iter_media_handles,
            iter_media,
            get_number_of_media
        ),
        "Repository" => table!(
            db,
            get_repository_from_handle,
            get_repository_from_gramps_id,
            get_repository_handles,
            iter_repository_handles,
            iter_repositories,
            get_number_of_repositories
        ),
        "Note" => table!(
            db,
            get_note_from_handle,
            get_note_from_gramps_id,
            get_note_handles,
            iter_note_handles,
            iter_notes,
            get_number_of_notes
        ),
        "Tag" => TableRead {
            count: db.get_number_of_tags(),
            iter: db.iter_tag_handles(),
            objects: db
                .iter_tags()
                .take(8)
                .map(|tag| tag.expect("iterate").handle().cloned().unwrap_or_default())
                .collect(),
            handles: db.get_tag_handles(),
            by_id: Box::new(|_| None),
            gramps_id: Box::new(|_| None),
        },
        _ => panic!("unknown table {name}"),
    }
}

#[test]
fn read_interface_matches_gramps() {
    let expected = common::fixture("dbread_oracle.json");
    let db = common::example_db();
    let db: &dyn ReadDb = &db;

    for (name, case) in expected["tables"].as_object().unwrap() {
        let table = read_table(db, name);
        assert_eq!(json!(table.count), case["count"], "{name}: count");
        let iterated: Vec<Handle> = table.iter.collect();
        let keep = case["iter_head"].as_array().unwrap().len();
        assert_eq!(
            json!(iterated[..keep]),
            case["iter_head"],
            "{name}: iteration head"
        );
        assert_eq!(
            json!(iterated[iterated.len() - keep..]),
            case["iter_tail"],
            "{name}: iteration tail"
        );
        let objects_keep = case["objects_head"].as_array().unwrap().len();
        assert_eq!(
            json!(table.objects[..objects_keep]),
            case["objects_head"],
            "{name}: object iteration head"
        );
        let mut sorted = iterated.clone();
        sorted.sort();
        let mut handles = table.handles.clone();
        handles.sort();
        assert_eq!(
            json!(handles == sorted),
            case["handles_sorted"],
            "{name}: handle list"
        );
        for entry in case["sample"].as_array().unwrap() {
            let handle = entry["handle"].as_str().unwrap();
            let mut backlinks: Vec<Value> = db
                .find_backlink_handles(handle, None)
                .into_iter()
                .map(|(class, h)| json!([class, h]))
                .collect();
            backlinks.sort_by_key(|v| v.to_string());
            let mut want = entry["backlinks"].as_array().unwrap().clone();
            want.sort_by_key(|v| v.to_string());
            assert_eq!(backlinks, want, "{name} {handle}: backlinks");
            if name != "Tag" {
                let gid = (table.gramps_id)(handle);
                assert_eq!(json!(gid), entry["gramps_id"], "{name} {handle}: Gramps ID");
                let found = (table.by_id)(gid.as_deref().unwrap_or_default());
                assert_eq!(
                    json!(found),
                    entry["by_id_handle"],
                    "{name} {handle}: by ID"
                );
            }
        }
    }

    assert_eq!(json!(db.get_default_handle()), expected["default_handle"]);
    let initial = db.find_initial_person().unwrap();
    assert_eq!(
        json!(initial.and_then(|p| p.handle().cloned())),
        expected["initial_person"]
    );
    assert_eq!(json!(db.get_mediapath()), expected["mediapath"]);
    assert_eq!(
        json!(db.get_researcher().get_name()),
        expected["researcher_name"]
    );
    assert_eq!(json!(db.get_name_group_keys()), expected["name_group_keys"]);
    assert_eq!(
        json!(db.get_person_from_gramps_id("I99999").unwrap().is_some()),
        expected["missing_id_found"]
    );
}
