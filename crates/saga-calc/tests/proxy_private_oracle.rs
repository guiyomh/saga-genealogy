//! `PrivateProxyDb` against Gramps: `port/tools/oracle/proxy_private_fixture.py` records what Gramps' proxy shows of the example database, as it is and with objects and parts of objects marked private.

mod common;

use std::collections::BTreeMap;

use common::{example_db, fixture};
use saga_calc::ReadDb;
use saga_calc::proxy::PrivateProxyDb;
use saga_db::generic::{DbGeneric, DbObject};
use saga_db::txn::DbTxn;
use saga_model::baseobj::BaseObject;
use serde_json::{Value, json};

/// `gramps_cli.FIXED_TIME`: the change time of the objects the fixture commits.
const FIXED_TIME: f64 = 1775692800.0;

/// `mark_parts` of the fixture: one `private` flag in three of the parts of a state, in the order of the state.
fn mark_parts(state: &mut Value, n: &mut usize, root: bool) {
    match state {
        Value::Object(map) => {
            for (key, value) in map.iter_mut() {
                if key != "private" {
                    mark_parts(value, n, false);
                }
            }
            if !root && let Some(private) = map.get_mut("private") {
                *n += 1;
                if *n % 3 == 0 {
                    *private = Value::Bool(true);
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                mark_parts(item, n, false);
            }
        }
        _ => {}
    }
}

/// `mark` of the fixture for one type: the handles of the objects changed.
fn mark_type<T: DbObject + BaseObject>(
    db: &mut DbGeneric,
    handles: Vec<String>,
    get: impl Fn(&DbGeneric, &str) -> T,
) -> Vec<String> {
    let mut edits = Vec::new();
    for (index, handle) in handles.into_iter().enumerate() {
        let mut state = get(db, &handle).get_object_state();
        let original = state.clone();
        if index % 11 == 3 {
            state["private"] = Value::Bool(true);
        }
        if index % 13 == 0 {
            mark_parts(&mut state, &mut 0, true);
        }
        if state == original {
            continue;
        }
        let mut obj = T::default();
        obj.set_object_state(&state).unwrap();
        let mut trans = DbTxn::new("mark", false);
        db.commit(&mut obj, &mut trans, Some(FIXED_TIME));
        edits.push(handle);
    }
    edits
}

/// `mark` of the fixture: `[type, handle]` of the objects changed.
fn mark(db: &mut DbGeneric) -> Vec<Value> {
    let mut edits = Vec::new();
    macro_rules! mark {
        ($name:literal, $handles:ident, $get:ident) => {
            let mut handles = db.$handles();
            handles.sort();
            for handle in mark_type(db, handles, |db, h| db.$get(h).unwrap()) {
                edits.push(json!([$name, handle]));
            }
        };
    }
    mark!("person", get_person_handles, get_person_from_handle);
    mark!("family", get_family_handles, get_family_from_handle);
    mark!("event", get_event_handles, get_event_from_handle);
    mark!("place", get_place_handles, get_place_from_handle);
    mark!("source", get_source_handles, get_source_from_handle);
    mark!("citation", get_citation_handles, get_citation_from_handle);
    mark!("media", get_media_handles, get_media_from_handle);
    mark!(
        "repository",
        get_repository_handles,
        get_repository_from_handle
    );
    mark!("note", get_note_handles, get_note_from_handle);
    edits
}

/// `record` of the fixture: what the proxy shows of the database.
fn record(base: &DbGeneric) -> Value {
    let db = PrivateProxyDb::new(base);
    let mut data = serde_json::Map::new();
    macro_rules! record {
        ($name:literal, $handles:ident, $get:ident, $get_id:ident, $has:ident, $count:ident, $iter:ident) => {{
            let mut handles = db.$handles();
            handles.sort();
            let mut changed = BTreeMap::new();
            for handle in &handles {
                let state = db.$get(handle).unwrap().get_object_state();
                if state != ReadDb::$get(base, handle).unwrap().get_object_state() {
                    changed.insert(handle.clone(), state);
                }
            }
            let mut all = ReadDb::$handles(base);
            all.sort();
            let hidden: Vec<String> = all.into_iter().filter(|h| !handles.contains(h)).collect();
            let by_id: Vec<bool> = hidden
                .iter()
                .map(|h| {
                    let gramps_id = ReadDb::$get(base, h).unwrap().gramps_id.unwrap_or_default();
                    db.$get_id(&gramps_id).unwrap().is_none()
                })
                .collect();
            let has: Vec<bool> = hidden.iter().map(|h| db.$has(h)).collect();
            let backlinks: BTreeMap<String, Vec<Vec<String>>> = hidden
                .iter()
                .take(5)
                .map(|h| {
                    let mut links: Vec<Vec<String>> = db
                        .find_backlink_handles(h, None)
                        .into_iter()
                        .map(|(class, handle)| vec![class, handle])
                        .collect();
                    links.sort();
                    (h.clone(), links)
                })
                .collect();
            data.insert(
                $name.to_owned(),
                json!({
                    "count": db.$count(),
                    "handles": handles,
                    "changed": changed,
                    "hidden": hidden,
                    "hidden_by_id_is_none": by_id,
                    "has_hidden": has,
                    "backlinks": backlinks,
                    "iter_count": db.$iter().count(),
                }),
            );
        }};
    }
    record!(
        "person",
        get_person_handles,
        get_person_from_handle,
        get_person_from_gramps_id,
        has_person_handle,
        get_number_of_people,
        iter_people
    );
    record!(
        "family",
        get_family_handles,
        get_family_from_handle,
        get_family_from_gramps_id,
        has_family_handle,
        get_number_of_families,
        iter_families
    );
    record!(
        "event",
        get_event_handles,
        get_event_from_handle,
        get_event_from_gramps_id,
        has_event_handle,
        get_number_of_events,
        iter_events
    );
    record!(
        "place",
        get_place_handles,
        get_place_from_handle,
        get_place_from_gramps_id,
        has_place_handle,
        get_number_of_places,
        iter_places
    );
    record!(
        "source",
        get_source_handles,
        get_source_from_handle,
        get_source_from_gramps_id,
        has_source_handle,
        get_number_of_sources,
        iter_sources
    );
    record!(
        "citation",
        get_citation_handles,
        get_citation_from_handle,
        get_citation_from_gramps_id,
        has_citation_handle,
        get_number_of_citations,
        iter_citations
    );
    record!(
        "media",
        get_media_handles,
        get_media_from_handle,
        get_media_from_gramps_id,
        has_media_handle,
        get_number_of_media,
        iter_media
    );
    record!(
        "repository",
        get_repository_handles,
        get_repository_from_handle,
        get_repository_from_gramps_id,
        has_repository_handle,
        get_number_of_repositories,
        iter_repositories
    );
    record!(
        "note",
        get_note_handles,
        get_note_from_handle,
        get_note_from_gramps_id,
        has_note_handle,
        get_number_of_notes,
        iter_notes
    );
    let person = db.get_default_person().unwrap();
    data.insert(
        "default".to_owned(),
        json!({
            "handle": db.get_default_handle(),
            "person": person.map(|p| p.get_object_state()),
        }),
    );
    Value::Object(data)
}

/// Compare type by type, for readable failures.
fn assert_same(actual: &Value, expected: &Value, case: &str) {
    for (key, value) in expected.as_object().unwrap() {
        for (field, expected) in value.as_object().unwrap() {
            assert_eq!(&actual[key][field], expected, "{case} {key} {field}");
        }
    }
}

#[test]
fn private_proxy_matches_gramps() {
    let expected = fixture("proxy_private_oracle.json");
    let mut db = example_db();
    assert_same(&record(&db), &expected["example"], "example");
    let edits = mark(&mut db);
    assert_eq!(Value::Array(edits), expected["edits"]);
    assert_same(&record(&db), &expected["marked"], "marked");
}
