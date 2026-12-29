//! The database replayed against Gramps' own (`DbGeneric` over SQLite), on the session `port/tools/oracle/db_fixture.py` recorded in `data/db_oracle.json`: ID templates, then every operation's result, every transaction's records and the final dump.

use saga_db::dbconst::ObjKey;
use saga_db::dump::dump;
use saga_db::generic::{DbError, DbGeneric, DbObject, validated_id_prefix};
use saga_db::pyformat::{PyFormatError, percent_int};
use saga_db::{DbTxn, clock, id};
use saga_model::baseobj::{BaseObject, FromState};
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::family::Family;
use saga_model::media::Media;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::repo::Repository;
use saga_model::researcher::Researcher;
use saga_model::src::Source;
use saga_model::tag::Tag;
use serde_json::{Value, json};

/// `saga_cli.FIXED_TIME`.
const FIXED_TIME: f64 = 1775692800.0;

fn oracle() -> Value {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/db_oracle.json"
    ))
    .expect("run `just oracle` to write tests/data/db_oracle.json");
    serde_json::from_str(&text).expect("valid JSON")
}

fn error_name(err: &PyFormatError) -> &'static str {
    match err {
        PyFormatError::Type(_) => "TypeError",
        PyFormatError::Value(_) => "ValueError",
    }
}

fn opt_str(v: &Value) -> Option<&str> {
    v.as_str()
}

#[test]
fn id_templates_match_gramps() {
    let data = oracle();
    let mut failures = Vec::new();
    for case in data["templates"].as_array().expect("templates") {
        let prefix = validated_id_prefix(opt_str(&case["val"]), "I");
        if prefix != case["prefix"] {
            failures.push(format!(
                "{}: prefix {prefix:?} != {}",
                case["val"], case["prefix"]
            ));
            continue;
        }
        for (number, expected) in case["applied"].as_object().expect("applied") {
            let got = match percent_int(&prefix, number.parse().expect("number")) {
                Ok(text) => json!(text),
                Err(err) => json!({"error": error_name(&err)}),
            };
            if &got != expected {
                failures.push(format!("{prefix:?} % {number}: {got} != {expected}"));
            }
        }
        let mut db = DbGeneric::new();
        db.set_id_prefix(ObjKey::Person, Some(&prefix));
        for (gid, expected) in case["id2user_format"].as_object().expect("id2user_format") {
            let got = match db.id2user_format(ObjKey::Person, gid) {
                Ok(text) => json!(text),
                Err(DbError::Format(err)) => json!({"error": error_name(&err)}),
                Err(err) => json!({"error": err.to_string()}),
            };
            if &got != expected {
                failures.push(format!(
                    "{prefix:?} id2user_format({gid:?}): {got} != {expected}"
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} differences:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// The operations of one class, generic over the class.
fn replay_class<T: DbObject>(db: &mut DbGeneric, trans: &mut DbTxn, op: &Value) -> Option<Value> {
    let state = |v: &Value| {
        let mut obj = T::default();
        obj.set_object_state(v).expect("state");
        obj
    };
    Some(match op["op"].as_str().expect("op") {
        "add" => {
            let mut obj = state(&op["obj"]);
            let set_gid = op["set_gid"].as_bool().unwrap_or(true);
            let handle = db.add(&mut obj, trans, set_gid).expect("add");
            json!({"handle": handle, "saga_id": obj.db_saga_id()})
        }
        "commit" => {
            let mut obj = state(&op["obj"]);
            db.commit(&mut obj, trans, op["change_time"].as_f64());
            Value::Null
        }
        "remove" => {
            db.remove(T::KEY, op["handle"].as_str().expect("handle"), trans);
            Value::Null
        }
        "set_prefix" => {
            db.set_id_prefix(T::KEY, opt_str(&op["val"]));
            Value::Null
        }
        "find_next" => match db.find_next_saga_id(T::KEY) {
            Ok(gid) => json!(gid),
            Err(DbError::Format(err)) => json!({"error": error_name(&err)}),
            Err(err) => panic!("{err}"),
        },
        "get_from_handle" => {
            match db.get_from_handle::<T>(op["handle"].as_str().expect("handle")) {
                Ok(obj) => obj.get_object_state(),
                Err(DbError::Handle(_)) => json!({"error": "HandleError"}),
                Err(err) => panic!("{err}"),
            }
        }
        "has_handle" => json!(db.has_handle(T::KEY, op["handle"].as_str().expect("handle"))),
        "get_from_saga_id" => db
            .get_from_saga_id::<T>(op["saga_id"].as_str().expect("saga_id"))
            .expect("get_from_saga_id")
            .map_or(Value::Null, |o| o.get_object_state()),
        "has_saga_id" => {
            json!(db.has_saga_id(T::KEY, op["saga_id"].as_str().expect("saga_id")))
        }
        "handles" => json!(db.get_handles(T::KEY)),
        "iter_handles" => json!(
            db.iter_raw_data(T::KEY)
                .map(|row| row.unwrap().0)
                .collect::<Vec<_>>()
        ),
        "count" => json!(db.get_number_of(T::KEY)),
        "saga_ids" => json!(db.get_saga_ids(T::KEY)),
        _ => return None,
    })
}

fn replay(db: &mut DbGeneric, trans: &mut DbTxn, op: &Value) -> Value {
    let by_class = match op["class"].as_str() {
        Some("Person") => replay_class::<Person>(db, trans, op),
        Some("Family") => replay_class::<Family>(db, trans, op),
        Some("Source") => replay_class::<Source>(db, trans, op),
        Some("Event") => replay_class::<Event>(db, trans, op),
        Some("Media") => replay_class::<Media>(db, trans, op),
        Some("Place") => replay_class::<Place>(db, trans, op),
        Some("Repository") => replay_class::<Repository>(db, trans, op),
        Some("Note") => replay_class::<Note>(db, trans, op),
        Some("Tag") => replay_class::<Tag>(db, trans, op),
        Some("Citation") => replay_class::<Citation>(db, trans, op),
        _ => None,
    };
    if let Some(result) = by_class {
        return result;
    }
    let name = |k: &str| op[k].as_str().expect(k).to_owned();
    match op["op"].as_str().expect("op") {
        "backlinks" => {
            let include: Option<Vec<&str>> = op["include"]
                .as_array()
                .map(|a| a.iter().filter_map(Value::as_str).collect());
            let found = db.find_backlink_handles(&name("handle"), include.as_deref());
            json!(
                found
                    .into_iter()
                    .map(|(c, h)| json!([c, h]))
                    .collect::<Vec<_>>()
            )
        }
        "tag_from_name" => db
            .get_tag_from_name(&name("name"))
            .expect("tag")
            .map_or(Value::Null, |t| t.get_object_state()),
        "set_name_group_mapping" => {
            db.set_name_group_mapping(&name("name"), opt_str(&op["group"]));
            Value::Null
        }
        "get_name_group_mapping" => json!(db.get_name_group_mapping(&name("name"))),
        "has_name_group_key" => json!(db.has_name_group_key(&name("name"))),
        "get_name_group_keys" => json!(db.get_name_group_keys()),
        "set_default_person_handle" => {
            db.set_default_person_handle(opt_str(&op["handle"]));
            Value::Null
        }
        "get_default_handle" => json!(db.get_default_handle()),
        "set_mediapath" => {
            db.set_mediapath(opt_str(&op["path"]));
            Value::Null
        }
        "get_mediapath" => json!(db.own_mediapath()),
        "set_researcher" => {
            let mut owner = Researcher::default();
            owner.set_object_state(&op["owner"]).expect("researcher");
            db.set_researcher(&owner);
            db.get_researcher().get_object_state()
        }
        "bookmark_append" => {
            db.bookmarks.append(name("handle"));
            json!(db.bookmarks.get())
        }
        other => panic!("unknown operation {other}"),
    }
}

/// `normalize` of db_fixture.py: the random IDs `_add_base` gives become "<random>".
fn normalize(value: Value) -> Value {
    match value {
        Value::String(s) if is_random_id(&s) => json!("<random>"),
        Value::Array(items) => Value::Array(items.into_iter().map(normalize).collect()),
        Value::Object(map) => {
            Value::Object(map.into_iter().map(|(k, v)| (k, normalize(v))).collect())
        }
        other => other,
    }
}

fn is_random_id(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("0.") else {
        return false;
    };
    let (digits, exponent) = rest.split_once("e-").unwrap_or((rest, "0"));
    !digits.is_empty()
        && digits.chars().all(|c| c.is_ascii_digit())
        && !exponent.is_empty()
        && exponent.chars().all(|c| c.is_ascii_digit())
}

/// A transaction's records as the fixture writes them: those of objects in order, those of the reference table sorted (Gramps adds them in the order of a Python set).
fn records(trans: &DbTxn) -> Value {
    let mut references: Vec<Value> = trans
        .records
        .iter()
        .filter(|r| r.is_reference())
        .map(|r| {
            json!([
                r.trans_type,
                [r.handle, r.ref_handle],
                r.old_data,
                r.new_data
            ])
        })
        .collect();
    references.sort_by_key(|r| serde_json::to_string(r).unwrap());
    json!({
        "msg": trans.msg,
        "batch": trans.batch,
        "records": trans.records.iter().filter(|r| !r.is_reference()).map(|r| normalize(json!([r.obj_type, r.trans_type, r.handle, r.old_data, r.new_data]))).collect::<Vec<_>>(),
        "references": references,
    })
}

#[test]
fn session_matches_gramps() {
    check_session(DbGeneric::new());
}

/// The same session over SQLite, whose orders the memory storage emulates.
#[test]
fn session_on_sqlite_matches_gramps() {
    let storage = saga_db::sqlite::SqliteStorage::in_memory().unwrap();
    check_session(DbGeneric::with_storage(Box::new(storage)));
}

fn check_session(mut db: DbGeneric) {
    let data = oracle();
    let session = &data["session"];
    id::set_det_id(true);
    clock::set_fixed(Some(FIXED_TIME));
    let mut trans = db.transaction_begin("session", false);
    let mut transactions = Vec::new();
    let mut failures = Vec::new();
    for (i, op) in session["ops"].as_array().expect("ops").iter().enumerate() {
        if op["op"] == "new_transaction" {
            transactions.push(records(&trans));
            db.transaction_commit(&mut trans).unwrap();
            trans = db.transaction_begin(
                op["msg"].as_str().expect("msg"),
                op["batch"].as_bool().expect("batch"),
            );
            continue;
        }
        let got = normalize(replay(&mut db, &mut trans, op));
        if got != op["result"] {
            failures.push(format!(
                "#{i} {} {}: {got} != {}",
                op["op"], op["class"], op["result"]
            ));
        }
    }
    // The fixture closes its last transaction with a `new_transaction` operation too.
    assert!(trans.is_empty());
    assert!(
        failures.is_empty(),
        "{} differences:\n{}",
        failures.len(),
        failures.join("\n")
    );
    for (got, expected) in transactions
        .iter()
        .zip(session["transactions"].as_array().expect("transactions"))
    {
        assert_eq!(got, expected, "transaction records");
    }
    assert_eq!(
        transactions.len(),
        session["transactions"].as_array().map_or(0, Vec::len)
    );
    assert_eq!(normalize(dump(&db)), session["dump"], "database dump");
}

#[test]
fn place_import_matches_gramps() {
    use saga_db::libplaceimport::{Location, PlaceImport};
    let data = oracle();
    let case = &data["place_import"];
    id::set_det_id(true);
    clock::set_fixed(Some(FIXED_TIME));
    let mut db = DbGeneric::new();
    let mut trans = db.transaction_begin("places", false);
    let mut importer = PlaceImport::new();
    for step in case["steps"].as_array().expect("steps") {
        if step["op"] == "remove" {
            importer.remove_location(step["handle"].as_str().expect("handle"));
            continue;
        }
        let mut place = Place::new();
        place.title = step["title"].as_str().expect("title").to_owned();
        let handle = db
            .add_place(&mut place, &mut trans, true)
            .expect("add_place");
        assert_eq!(handle, step["handle"]);
        let names: Vec<String> = step["location"]
            .as_array()
            .expect("location")
            .iter()
            .map(|v| v.as_str().unwrap_or("").to_owned())
            .collect();
        let location: Location = names.try_into().expect("seven names");
        importer.store_location(location, handle);
    }
    importer
        .generate_hierarchy(&mut db, &mut trans)
        .expect("generate_hierarchy");
    db.transaction_commit(&mut trans).unwrap();
    assert_eq!(dump(&db), case["dump"]);
}

#[test]
fn make_unknown_matches_gramps() {
    use saga_db::unknown::{UnknownArgs, UnknownObject, create_explanation_note, make_unknown};
    use saga_model::eventtype::EventType;
    use saga_model::primaryobj::BasicPrimaryObject;
    use saga_model::sagatype::SagaType;
    use saga_model::tableobj::TableObject;

    let data = oracle();
    let case = &data["unknown"];
    id::set_det_id(true);
    clock::set_fixed(Some(FIXED_TIME));
    let mut db = DbGeneric::new();
    let mut trans = db.transaction_begin("unknown", false);
    let mut commit =
        |db: &mut DbGeneric, trans: &mut DbTxn, obj: &mut UnknownObject, time: f64| match obj {
            UnknownObject::Person(o) => db.commit_person(o, trans, Some(time)),
            UnknownObject::Family(o) => db.commit_family(o, trans, Some(time)),
            UnknownObject::Event(o) => db.commit_event(o, trans, Some(time)),
            UnknownObject::Place(o) => db.commit_place(o, trans, Some(time)),
            UnknownObject::Source(o) => db.commit_source(o, trans, Some(time)),
            UnknownObject::Citation(o) => db.commit_citation(o, trans, Some(time)),
            UnknownObject::Repository(o) => db.commit_repository(o, trans, Some(time)),
            UnknownObject::Media(o) => db.commit_media(o, trans, Some(time)),
            UnknownObject::Note(o) => db.commit_note(o, trans, Some(time)),
            UnknownObject::Tag(o) => db.commit_tag(o, trans, Some(time)),
        };
    let mut explanation = String::new();
    for step in case["steps"].as_array().expect("steps") {
        match step["op"].as_str().expect("op") {
            "person" => {
                let mut person = Person::default();
                person.set_object_state(&step["state"]).expect("person");
                person.set_handle(None);
                person.set_saga_id(None);
                db.add_person(&mut person, &mut trans, true)
                    .expect("add_person");
            }
            "explanation" => {
                let mut note = create_explanation_note(&mut db).expect("note");
                db.commit_note(&mut note, &mut trans, None);
                assert_eq!(note.get_object_state(), step["state"], "explanation note");
                explanation = note.handle().cloned().unwrap_or_default();
            }
            "make_unknown" => {
                let handle = Some(step["handle"].as_str().expect("handle").to_owned());
                let saga_id = step["saga_id"].as_str().map(str::to_owned);
                macro_rules! new {
                    ($ty:ty, $variant:ident) => {{
                        let mut o = <$ty>::default();
                        o.set_handle(handle.clone());
                        o.set_saga_id(saga_id.clone());
                        UnknownObject::$variant(o)
                    }};
                }
                let obj = match step["class"].as_str().expect("class") {
                    "Person" => new!(Person, Person),
                    "Family" => new!(Family, Family),
                    "Event" => new!(Event, Event),
                    "Place" => new!(Place, Place),
                    "Source" => new!(Source, Source),
                    "Citation" => new!(Citation, Citation),
                    "Repository" => new!(Repository, Repository),
                    "Media" => new!(Media, Media),
                    "Note" => new!(Note, Note),
                    _ => {
                        let mut tag = Tag::default();
                        tag.set_handle(handle.clone());
                        UnknownObject::Tag(tag)
                    }
                };
                let mut args = UnknownArgs::default();
                if let Some(value) = step["event_type"].as_i64() {
                    args.event_type = Some(EventType::from_value(value as i32));
                }
                if step["class"] == "Citation" {
                    let mut source = Source::default();
                    source.set_handle(Some("unksrc01".to_owned()));
                    args.source = Some(source);
                }
                let objs = make_unknown(&mut db, &mut trans, obj, &explanation, &mut commit, args)
                    .expect("make_unknown");
                let classes: Vec<&str> = objs.iter().map(UnknownObject::class_name).collect();
                assert_eq!(json!(classes), step["result"]);
            }
            other => panic!("unknown step {other}"),
        }
    }
    db.transaction_commit(&mut trans).unwrap();
    assert_eq!(dump(&db), case["dump"]);
}

/// The custom type sets the fixture reads, by metadata key.
const CUSTOM_KEYS: [&str; 16] = [
    "event_names",
    "fattr_names",
    "pattr_names",
    "sattr_names",
    "child_refs",
    "family_rels",
    "event_roles",
    "name_types",
    "origin_types",
    "repo_types",
    "note_types",
    "sm_types",
    "url_types",
    "mattr_names",
    "eattr_names",
    "place_types",
];

/// What the fixture records after each step of the undo session.
/// A signal and the handles it carried.
type Signal = (String, Vec<String>);

fn undo_snapshot(db: &DbGeneric, signals: &[Signal]) -> Value {
    let mut handles: Vec<String> = Vec::new();
    for key in saga_db::dbconst::ALL_KEYS {
        handles.extend(db.get_handles(key));
    }
    handles.sort();
    let backlinks: serde_json::Map<String, Value> = handles
        .iter()
        .map(|h| {
            let mut links: Vec<Value> = db
                .find_backlink_handles(h, None)
                .into_iter()
                .map(|(class, handle)| json!([class, handle]))
                .collect();
            links.sort_by_key(|l| serde_json::to_string(l).unwrap());
            (h.clone(), Value::Array(links))
        })
        .collect();
    let custom: serde_json::Map<String, Value> = CUSTOM_KEYS
        .iter()
        .map(|key| {
            let mut values = db.get_custom_types(key);
            values.sort();
            ((*key).to_owned(), json!(values))
        })
        .collect();
    json!({
        "dump": normalize(dump(db)),
        "backlinks": backlinks,
        "surnames": db.get_surname_list(),
        "gender_stats": db.gender_stats.stats.iter().map(|(k, v)| (k.clone(), json!([v.0, v.1, v.2]))).collect::<serde_json::Map<_, _>>(),
        "custom": custom,
        "undo_count": db.get_undodb().undo_count(),
        "redo_count": db.get_undodb().redo_count(),
        "signals": signals.iter().map(|(s, h)| json!([s, h])).collect::<Vec<_>>(),
    })
}

/// Undo and redo, with the reference table, the signals, gender statistics, the surname list and the custom type sets.
#[test]
fn undo_matches_gramps() {
    check_undo(DbGeneric::new());
}

#[test]
fn undo_on_sqlite_matches_gramps() {
    let storage = saga_db::sqlite::SqliteStorage::in_memory().unwrap();
    check_undo(DbGeneric::with_storage(Box::new(storage)));
}

fn check_undo(mut db: DbGeneric) {
    use std::cell::RefCell;
    use std::rc::Rc;

    let data = oracle();
    let case = &data["undo"];
    id::set_det_id(true);
    clock::set_fixed(Some(FIXED_TIME));
    let signals: Rc<RefCell<Vec<Signal>>> = Rc::default();
    for name in [
        "person",
        "family",
        "source",
        "event",
        "media",
        "place",
        "repository",
        "note",
        "tag",
        "citation",
    ] {
        for kind in ["add", "update", "delete"] {
            let signal = format!("{name}-{kind}");
            let log = Rc::clone(&signals);
            let recorded = signal.clone();
            db.connect(
                &signal,
                Box::new(move |handles| {
                    log.borrow_mut().push((recorded.clone(), handles.to_vec()))
                }),
            );
        }
    }
    let mut trans = DbTxn::new("", false);
    let mut transactions = Vec::new();
    for step in case["steps"].as_array().expect("steps") {
        let label = step["label"].as_str().expect("label");
        for op in step["ops"].as_array().expect("ops") {
            match op["op"].as_str().expect("op") {
                "begin" => {
                    trans = db.transaction_begin(
                        op["msg"].as_str().expect("msg"),
                        op["batch"].as_bool().expect("batch"),
                    );
                }
                "commit_transaction" => {
                    transactions.push(records(&trans));
                    db.transaction_commit(&mut trans).unwrap();
                }
                "undo" => assert_eq!(json!(db.undo().unwrap()), op["result"], "{label}"),
                "redo" => assert_eq!(json!(db.redo().unwrap()), op["result"], "{label}"),
                _ => {
                    replay(&mut db, &mut trans, op);
                }
            }
        }
        let got = undo_snapshot(&db, &signals.borrow());
        signals.borrow_mut().clear();
        for field in [
            "dump",
            "backlinks",
            "surnames",
            "gender_stats",
            "custom",
            "undo_count",
            "redo_count",
            "signals",
        ] {
            assert_eq!(got[field], step[field], "{label}: {field}");
        }
    }
    assert_eq!(
        json!(transactions),
        case["transactions"],
        "transaction records"
    );
}
