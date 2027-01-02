//! Compares the base classes of gramps/gen/lib (`BaseObject.matches_regexp` and `create`, the `PrimaryObject` dispatch of handle references) with Gramps, on objects of every primary class recorded by `port/tools/oracle/foundation_fixture.py`.
//!
//! Where Gramps raises (`Citation.has_handle_reference("Note", …)`, `Person.remove_handle_references("Event", …)` with a birth or death index past the end), the case is a recorded deviation of that class: it is counted and skipped.

mod common;

use common::without_links_left;
use saga_model::baseobj::{BaseObject, FromState};
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::family::Family;
use saga_model::media::Media;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::repo::Repository;
use saga_model::src::Source;
use serde_json::{Value, json};

const FIXTURE: &str = include_str!("data/foundation_oracle.json");

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .expect("list")
        .iter()
        .map(|s| s.as_str().expect("string").to_owned())
        .collect()
}

fn check<T: FromState + BaseObject + BasicPrimaryObject + Clone>(
    case: &Value,
    n: usize,
    out: &mut Vec<String>,
    skipped: &mut usize,
) {
    let class = case["class"].as_str().expect("class");
    let mut obj = T::default();
    obj.set_object_state(&case["state"])
        .unwrap_or_else(|e| panic!("case {n} {class}: {e}"));
    let at = |what: String| format!("case {n} {class}: {what}");

    for row in case["regexp"].as_array().expect("regexp") {
        let (pattern, cs, expected) = (
            row[0].as_str().expect("pattern"),
            row[1].as_bool().expect("cs"),
            &row[2],
        );
        let ours = obj.matches_regexp(pattern, cs).expect("pattern compiles");
        if json!(ours) != *expected {
            out.push(at(format!(
                "matches_regexp({pattern:?}, {cs}): Gramps {expected}, Saga {ours}"
            )));
        }
    }

    let created = T::create(&obj.serialize())
        .expect("create")
        .map(|o| o.serialize());
    if created.as_ref() != Some(&case["create"]) {
        out.push(at(format!(
            "create(serialize()): Gramps {}, Saga {created:?}",
            case["create"]
        )));
    }

    for row in case["has"].as_array().expect("has") {
        let (c, h, expected) = (
            row[0].as_str().expect("class"),
            row[1].as_str().expect("handle"),
            &row[2],
        );
        if expected.get("exception").is_some() {
            *skipped += 1;
            continue;
        }
        let ours = obj.has_handle_reference(c, h);
        if json!(ours) != *expected {
            out.push(at(format!(
                "has_handle_reference({c}, {h:?}): Gramps {expected}, Saga {ours}"
            )));
        }
    }

    for row in case["remove"].as_array().expect("remove") {
        let (c, victims, expected) = (row[0].as_str().expect("class"), strings(&row[1]), &row[2]);
        if expected.get("exception").is_some() {
            *skipped += 1;
            continue;
        }
        let mut other = obj.clone();
        other.remove_handle_references(c, &victims);
        let expected = without_links_left(class, c, &victims, expected);
        if other.serialize() != expected {
            out.push(at(format!(
                "remove_handle_references({c}, {victims:?}):\n  Gramps {expected}\n  Saga   {}",
                other.serialize()
            )));
        }
    }

    for row in case["replace"].as_array().expect("replace") {
        let (c, old, new, expected) = (
            row[0].as_str().expect("class"),
            row[1].as_str().expect("old"),
            row[2].as_str().expect("new"),
            &row[3],
        );
        if expected.get("exception").is_some() {
            *skipped += 1;
            continue;
        }
        let mut other = obj.clone();
        other.replace_handle_reference(c, old, new);
        if other.serialize() != *expected {
            out.push(at(format!("replace_handle_reference({c}, {old:?}, {new:?}):\n  Gramps {expected}\n  Saga   {}", other.serialize())));
        }
    }
}

#[test]
fn foundation_matches_gramps() {
    let fixture: Value = serde_json::from_str(FIXTURE).expect("fixture");
    let (mut out, mut skipped) = (Vec::new(), 0);
    let cases = fixture["cases"].as_array().expect("cases");
    for (n, case) in cases.iter().enumerate() {
        match case["class"].as_str().expect("class") {
            "Person" => check::<Person>(case, n, &mut out, &mut skipped),
            "Family" => check::<Family>(case, n, &mut out, &mut skipped),
            "Event" => check::<Event>(case, n, &mut out, &mut skipped),
            "Place" => check::<Place>(case, n, &mut out, &mut skipped),
            "Repository" => check::<Repository>(case, n, &mut out, &mut skipped),
            "Source" => check::<Source>(case, n, &mut out, &mut skipped),
            "Citation" => check::<Citation>(case, n, &mut out, &mut skipped),
            "Media" => check::<Media>(case, n, &mut out, &mut skipped),
            "Note" => check::<Note>(case, n, &mut out, &mut skipped),
            other => panic!("unknown class {other}"),
        }
    }
    assert!(cases.len() >= 135, "{} objects", cases.len());
    assert!(
        out.is_empty(),
        "{} mismatches ({skipped} Gramps exceptions skipped), first:\n{}",
        out.len(),
        out.iter().take(15).cloned().collect::<Vec<_>>().join("\n")
    );
}

/// `BaseObject.create` gives `None` for empty data (`None`, an empty list or tuple), as Gramps tests `if data:`.
#[test]
fn create_of_empty_data_is_none() {
    assert!(Person::create(&Value::Null).expect("create").is_none());
    assert!(Person::create(&json!([])).expect("create").is_none());
    assert!(Note::create(&json!([])).expect("create").is_none());
}

/// `TableObject.get_change_display`. Gramps raises a `TypeError` for any change time but 0 (it calls `str()` with an encoding on a `str`), and nothing in Gramps calls the method; Saga writes the time as `time.strftime("%x %X")` does in the C locale, in UTC. Expected values from Python's `time.strftime("%m/%d/%y %H:%M:%S", time.gmtime(t))`.
#[test]
fn get_change_display() {
    use saga_model::tableobj::TableObject;
    let mut person = Person::new();
    assert_eq!(person.get_change_display(), "");
    for (t, expected) in [
        (1_766_300_000, "12/21/25 06:53:20"),
        (86_399, "01/01/70 23:59:59"),
        (951_782_400, "02/29/00 00:00:00"),
        (4_102_444_799, "12/31/99 23:59:59"),
    ] {
        person.set_change_time(t);
        assert_eq!(person.get_change_display(), expected, "{t}");
    }
}
