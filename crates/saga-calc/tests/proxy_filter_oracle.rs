//! `FilterProxyDb` (gramps/gen/proxy/filter.py) against Gramps: `port/tools/oracle/proxy_filter_fixture.py` records what the proxy shows of example.gramps with no filter, a person filter, the three filters, and a proxy over another.
//!
//! Gramps' `FilterProxyDb.get_<type>_from_gramps_id` calls `get_raw_<type>_from_id_data`, which Gramps' databases do not have, so it raises `AttributeError`; Saga reads the object of that ID as `get_<type>_from_handle` gives it, which the test checks against the object Gramps gives by handle (`port/notes.md`, M6).

mod common;

use common::{args, fixture, shared_example_db};
use saga_calc::ReadDb;
use saga_calc::filters::rules::{event, note, person};
use saga_calc::filters::{GenericFilter, Namespace};
use saga_calc::proxy::FilterProxyDb;
use saga_db::DbError;
use saga_model::baseobj::{BaseObject, Handle};
use serde_json::{Value, json};

/// The filters of the fixture: `IsAncestorOf(["I0044", "1"])`, event `HasType(["Birth"])`, note `RegExpIdOf(["N000[0-4]"])`.
fn filters() -> (GenericFilter, GenericFilter, GenericFilter) {
    let mut people = GenericFilter::new(Namespace::Person);
    people.add_rule(person::isancestorof::CLASS.new_rule(args(&["I0044", "1"]), false, false));
    let mut events = GenericFilter::new(Namespace::Event);
    events.add_rule(event::hastype::CLASS.new_rule(args(&["Birth"]), false, false));
    let mut notes = GenericFilter::new(Namespace::Note);
    notes.add_rule(note::REG_EXP_ID_OF.new_rule(args(&["N000[0-4]"]), true, false));
    (people, events, notes)
}

/// The serialized object, or `None` (null) for a hidden one.
fn data<T: BaseObject>(obj: Result<T, DbError>) -> Value {
    match obj {
        Ok(obj) => obj.serialize(),
        Err(DbError::Handle(_)) => Value::Null,
        Err(err) => panic!("{err}"),
    }
}

/// A lookup by handle or ID.
type Lookup<T> = Box<dyn Fn(&str) -> T>;

/// What a database gives for one table.
struct Table {
    count: usize,
    handles: Vec<Handle>,
    iter_handles: Vec<Handle>,
    iter_objects: Vec<Handle>,
    get: Lookup<Value>,
    has: Lookup<bool>,
    by_id: Lookup<Value>,
    gramps_id: Lookup<Option<String>>,
}

macro_rules! table {
    ($db:expr, $get:ident, $get_id:ident, $has:ident, $handles:ident, $iter_handles:ident, $iter:ident, $count:ident) => {{
        let db: &'static dyn ReadDb = $db;
        let mut iter_objects: Vec<Handle> =
            db.$iter().map(|obj| obj.unwrap().handle.unwrap()).collect();
        iter_objects.sort();
        let mut iter_handles: Vec<Handle> = db.$iter_handles().collect();
        iter_handles.sort();
        let mut handles = db.$handles();
        handles.sort();
        Table {
            count: db.$count(),
            handles,
            iter_handles,
            iter_objects,
            get: Box::new(move |h| data(db.$get(h))),
            has: Box::new(move |h| db.$has(h)),
            by_id: Box::new(move |id| match db.$get_id(id).unwrap() {
                Some(obj) => obj.serialize(),
                None => Value::Null,
            }),
            gramps_id: Box::new(move |h| db.$get(h).ok().and_then(|obj| obj.gramps_id)),
        }
    }};
}

fn table(db: &'static dyn ReadDb, name: &str) -> Table {
    match name {
        "Person" => table!(
            db,
            get_person_from_handle,
            get_person_from_gramps_id,
            has_person_handle,
            get_person_handles,
            iter_person_handles,
            iter_people,
            get_number_of_people
        ),
        "Family" => table!(
            db,
            get_family_from_handle,
            get_family_from_gramps_id,
            has_family_handle,
            get_family_handles,
            iter_family_handles,
            iter_families,
            get_number_of_families
        ),
        "Event" => table!(
            db,
            get_event_from_handle,
            get_event_from_gramps_id,
            has_event_handle,
            get_event_handles,
            iter_event_handles,
            iter_events,
            get_number_of_events
        ),
        "Place" => table!(
            db,
            get_place_from_handle,
            get_place_from_gramps_id,
            has_place_handle,
            get_place_handles,
            iter_place_handles,
            iter_places,
            get_number_of_places
        ),
        "Source" => table!(
            db,
            get_source_from_handle,
            get_source_from_gramps_id,
            has_source_handle,
            get_source_handles,
            iter_source_handles,
            iter_sources,
            get_number_of_sources
        ),
        "Citation" => table!(
            db,
            get_citation_from_handle,
            get_citation_from_gramps_id,
            has_citation_handle,
            get_citation_handles,
            iter_citation_handles,
            iter_citations,
            get_number_of_citations
        ),
        "Media" => table!(
            db,
            get_media_from_handle,
            get_media_from_gramps_id,
            has_media_handle,
            get_media_handles,
            iter_media_handles,
            iter_media,
            get_number_of_media
        ),
        "Repository" => table!(
            db,
            get_repository_from_handle,
            get_repository_from_gramps_id,
            has_repository_handle,
            get_repository_handles,
            iter_repository_handles,
            iter_repositories,
            get_number_of_repositories
        ),
        "Note" => table!(
            db,
            get_note_from_handle,
            get_note_from_gramps_id,
            has_note_handle,
            get_note_handles,
            iter_note_handles,
            iter_notes,
            get_number_of_notes
        ),
        "Tag" => {
            let mut handles = db.get_tag_handles();
            handles.sort();
            let mut iter_handles: Vec<Handle> = db.iter_tag_handles().collect();
            iter_handles.sort();
            let mut iter_objects: Vec<Handle> =
                db.iter_tags().map(|t| t.unwrap().handle.unwrap()).collect();
            iter_objects.sort();
            Table {
                count: db.get_number_of_tags(),
                handles,
                iter_handles,
                iter_objects,
                get: Box::new(move |h| data(db.get_tag_from_handle(h))),
                has: Box::new(move |h| db.has_tag_handle(h)),
                by_id: Box::new(|_| Value::Null),
                gramps_id: Box::new(|_| None),
            }
        }
        _ => unreachable!("{name}"),
    }
}

/// Compare what a proxy shows with a case of the fixture.
fn check(case: &str, proxy: &'static dyn ReadDb, expected: &Value) {
    let base: &'static dyn ReadDb = shared_example_db();
    for (name, exp) in expected["tables"].as_object().unwrap() {
        let shown = table(proxy, name);
        let all = table(base, name);
        assert_eq!(json!(shown.count), exp["count"], "{case} {name}: count");
        if exp["shown"].is_null() {
            let hidden: Vec<&Handle> = all
                .handles
                .iter()
                .filter(|h| shown.handles.binary_search(h).is_err())
                .collect();
            assert_eq!(json!(hidden), exp["hidden"], "{case} {name}: hidden");
        } else {
            assert_eq!(json!(shown.handles), exp["shown"], "{case} {name}: shown");
        }
        assert_eq!(
            json!(shown.iter_handles == shown.handles),
            exp["iter_handles_same"],
            "{case} {name}: iter handles"
        );
        assert_eq!(
            json!(shown.iter_objects == shown.handles),
            exp["iter_objects_same"],
            "{case} {name}: iter objects"
        );
        for entry in exp["sample"].as_array().unwrap() {
            let handle = entry["handle"].as_str().unwrap();
            assert_eq!(
                json!((shown.has)(handle)),
                entry["has"],
                "{case} {name} {handle}: has"
            );
            assert_eq!(
                (shown.get)(handle),
                entry["data"],
                "{case} {name} {handle}: data"
            );
            if let Some(gramps_id) = entry["gramps_id"].as_str() {
                assert_eq!((all.gramps_id)(handle).as_deref(), Some(gramps_id));
                assert_eq!(entry["by_id"], json!({ "error": "AttributeError" }));
                assert_eq!(
                    (shown.by_id)(gramps_id),
                    entry["data"],
                    "{case} {name} {gramps_id}: by ID"
                );
            }
        }
    }
    assert_eq!(
        json!(proxy.get_default_handle()),
        expected["default_handle"],
        "{case}: default handle"
    );
    assert_eq!(
        json!(proxy.get_default_person().unwrap().and_then(|p| p.handle)),
        expected["default_person"],
        "{case}: default person"
    );
    assert_eq!(
        json!(proxy.find_initial_person().unwrap().and_then(|p| p.handle)),
        expected["initial_person"],
        "{case}: initial person"
    );
}

/// A proxy for the whole test thread, as `table` keeps closures over it.
fn leak(proxy: FilterProxyDb<'static>) -> &'static dyn ReadDb {
    Box::leak(Box::new(proxy))
}

#[test]
fn filter_proxy_matches_gramps() {
    let expected = fixture("proxy_filter_oracle.json");
    let db: &'static dyn ReadDb = shared_example_db();
    let (people, events, notes) = filters();
    check(
        "none",
        leak(FilterProxyDb::new(db, None, None, None).unwrap()),
        &expected["none"],
    );
    check(
        "person",
        leak(FilterProxyDb::new(db, Some(&people), None, None).unwrap()),
        &expected["person"],
    );
    check(
        "all",
        leak(FilterProxyDb::new(db, Some(&people), Some(&events), Some(&notes)).unwrap()),
        &expected["all"],
    );
    let inner = leak(FilterProxyDb::new(db, Some(&people), None, None).unwrap());
    check(
        "chained",
        leak(FilterProxyDb::new(inner, None, Some(&events), Some(&notes)).unwrap()),
        &expected["chained"],
    );
}
