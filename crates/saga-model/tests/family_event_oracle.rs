//! Compares `Event` and `Family` with gramps/gen/lib on the cases that `port/tools/oracle/family_event_fixture.py` recorded. JSON values are compared as text, so that a missing, extra or reordered key is a difference.
//!
//! Two recorded deviations are applied to the Gramps values before comparing (see `port/notes.md`, M2): a missing Gramps ID is "" in the text data (Gramps `None`), and `Family.remove_handle_references("Place", …)` clears the place of an LDS ordinance to "" (Gramps `None`).

mod common;

use saga_model::baseobj::{BaseObject, FromState};
use saga_model::citationbase::CitationBase;
use saga_model::event::Event;
use saga_model::family::Family;
use saga_model::json_utils;
use saga_model::notebase::NoteBase;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::tableobj::get_secondary_fields;
use serde_json::{Value, json};

const FIXTURE: &str = include_str!("data/family_event_oracle.json");
const HANDLES: [&str; 4] = ["h1", "h2", "h3", ""];
const CLASSES: [&str; 8] = [
    "Event", "Person", "Place", "Citation", "Media", "Note", "Tag", "Family",
];
const PATTERNS: [&str; 11] = [
    "", "ten", "TEN", "Birth", "birth", "Marriage", "E00", "é", "London", "a", "zz",
];

fn fixture() -> Value {
    serde_json::from_str(FIXTURE).unwrap()
}

/// Strict comparison: same text, so keys in the same order.
fn check(what: &str, got: &Value, want: &Value, failures: &mut Vec<String>) {
    let (got_text, want_text) = (got.to_string(), want.to_string());
    if got_text != want_text {
        failures.push(format!("{what}:\n  got  {got}\n  want {want}"));
    }
}

fn from<T: FromState>(data: &Value) -> T {
    let mut obj = T::default();
    obj.unserialize(data).unwrap();
    obj
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect()
}

/// The deviation of the text data: Gramps `None` is "".
fn text_none_as_empty(text: &Value) -> Value {
    Value::Array(
        text.as_array()
            .unwrap()
            .iter()
            .map(|v| if v.is_null() { json!("") } else { v.clone() })
            .collect(),
    )
}

/// The deviation of `Family.remove_handle_references("Place", …)`: the place of an LDS ordinance is "", not `None`.
fn lds_place_none_as_empty(serialized: &Value) -> Value {
    let mut serialized = serialized.clone();
    for lds_ord in serialized[9].as_array_mut().unwrap() {
        if lds_ord[4].is_null() {
            lds_ord[4] = json!("");
        }
    }
    serialized
}

trait Oracle: FromState + BaseObject + BasicPrimaryObject + CitationBase + NoteBase + Clone {
    /// What the state holds that the tuple does not: `Family.complete`, which `serialize` leaves out.
    fn set_state_only_fields(&mut self, _state: &Value) {}
}
impl Oracle for Event {}
impl Oracle for Family {
    fn set_state_only_fields(&mut self, state: &Value) {
        self.complete = state["complete"].as_i64().unwrap();
    }
}

fn objects<T: Oracle + 'static>(case: &Value, failures: &mut Vec<String>) -> T {
    let what = format!("{} {}", T::CLASS_NAME, case["serialized"]);
    let mut obj: T = from(&case["serialized"]);
    obj.set_state_only_fields(&case["dict"]);
    check(
        &format!("{what} serialize"),
        &obj.serialize(),
        &case["serialized"],
        failures,
    );
    check(
        &format!("{what} object_to_dict"),
        &json_utils::object_to_dict(&obj),
        &case["dict"],
        failures,
    );
    let mut restored = T::default();
    restored.set_object_state(&case["dict"]).unwrap();
    check(
        &format!("{what} set_object_state"),
        &restored.get_object_state(),
        &case["dict"],
        failures,
    );
    let built = json_utils::data_to_object(&case["dict"]).unwrap();
    check(
        &format!("{what} data_to_object"),
        &built.get_object_state(),
        &case["dict"],
        failures,
    );
    let text = json_utils::object_to_string(&obj);
    check(
        &format!("{what} string_to_object"),
        &json_utils::string_to_object(&text).unwrap().serialize(),
        &case["serialized"],
        failures,
    );
    check(
        &format!("{what} text"),
        &json!(obj.get_text_data_list()),
        &text_none_as_empty(&case["text"]),
        failures,
    );
    check(
        &format!("{what} referenced"),
        &json!(obj.get_referenced_handles()),
        &case["referenced"],
        failures,
    );
    check(
        &format!("{what} recursive"),
        &json!(obj.get_referenced_handles_recursively()),
        &case["recursive"],
        failures,
    );
    let matches: Vec<Value> = PATTERNS
        .iter()
        .map(|p| json!([obj.matches_string(p, false), obj.matches_string(p, true)]))
        .collect();
    check(
        &format!("{what} matches"),
        &json!(matches),
        &case["matches"],
        failures,
    );
    let has_reference: Vec<Vec<bool>> = CLASSES
        .iter()
        .map(|c| {
            HANDLES
                .iter()
                .map(|h| obj.has_handle_reference(c, h))
                .collect()
        })
        .collect();
    check(
        &format!("{what} has_handle_reference"),
        &json!(has_reference),
        &case["has_reference"],
        failures,
    );
    let has_citation: Vec<bool> = HANDLES
        .iter()
        .map(|h| obj.has_citation_reference(h))
        .collect();
    check(
        &format!("{what} has_citation_reference"),
        &json!(has_citation),
        &case["has_citation"],
        failures,
    );
    let has_note: Vec<bool> = HANDLES.iter().map(|h| obj.has_note_reference(h)).collect();
    check(
        &format!("{what} has_note_reference"),
        &json!(has_note),
        &case["has_note"],
        failures,
    );
    for m in case["mutations"].as_array().unwrap() {
        let mut work = obj.clone();
        let (classname, h1, h2) = (
            m["class"].as_str().unwrap(),
            m["h1"].as_str().unwrap(),
            m["h2"].as_str().unwrap(),
        );
        let list = strings(&m["list"]);
        let op = m["op"].as_str().unwrap();
        match op {
            "remove" => work.remove_handle_references(classname, &list),
            "replace" => work.replace_handle_reference(classname, h1, h2),
            "replace_citation" => work.replace_citation_references(h1, h2),
            "remove_citation" => work.remove_citation_references(&list),
            "replace_note" => work.replace_note_references(h1, h2),
            "remove_note" => work.remove_note_references(&list),
            other => panic!("unknown op {other}"),
        }
        let removes = T::CLASS_NAME == "Family" && op == "remove";
        let want = if removes && classname == "Place" {
            lds_place_none_as_empty(&m["result"])
        } else if removes && classname == "Family" {
            common::without_links_left("Family", "Family", &list, &m["result"])
        } else {
            m["result"].clone()
        };
        check(&format!("{what} {m}"), &work.serialize(), &want, failures);
    }
    obj
}

fn report(failures: Vec<String>) {
    assert!(
        failures.is_empty(),
        "{} differences:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn objects_match_gramps() {
    let data = fixture();
    let mut failures = Vec::new();
    for case in data["objects"].as_array().unwrap() {
        match case["class"].as_str().unwrap() {
            "Event" => {
                let obj: Event = objects(case, &mut failures);
                let what = format!("Event {}", case["serialized"]);
                check(
                    &format!("{what} no_text_date"),
                    &obj.serialize_event(true),
                    &case["no_text_date"],
                    &mut failures,
                );
                check(
                    &format!("{what} is_empty"),
                    &json!(obj.is_empty()),
                    &case["is_empty"],
                    &mut failures,
                );
            }
            "Family" => {
                objects::<Family>(case, &mut failures);
            }
            other => panic!("unknown class {other}"),
        }
    }
    report(failures);
}

#[test]
fn merges_match_gramps() {
    let data = fixture();
    let mut failures = Vec::new();
    for case in data["merges"].as_array().unwrap() {
        let what = format!("{} {} / {}", case["class"], case["a"], case["b"]);
        let (ab, ba) = match case["class"].as_str().unwrap() {
            "Event" => {
                let (a, b): (Event, Event) = (from(&case["a"]), from(&case["b"]));
                check(
                    &format!("{what} are_equal"),
                    &json!(a.are_equal(Some(&b))),
                    &case["are_equal"],
                    &mut failures,
                );
                check(
                    &format!("{what} are_equal(None)"),
                    &json!(a.are_equal(None)),
                    &case["are_equal_none"],
                    &mut failures,
                );
                let (mut ab, mut ba) = (a.clone(), b.clone());
                ab.merge(&b);
                ba.merge(&a);
                (ab.serialize(), ba.serialize())
            }
            "Family" => {
                let (a, b): (Family, Family) = (from(&case["a"]), from(&case["b"]));
                let (mut ab, mut ba) = (a.clone(), b.clone());
                ab.merge(&b);
                ba.merge(&a);
                (ab.serialize(), ba.serialize())
            }
            other => panic!("unknown class {other}"),
        };
        check(
            &format!("{what} a.merge(b)"),
            &ab,
            &case["ab"],
            &mut failures,
        );
        check(
            &format!("{what} b.merge(a)"),
            &ba,
            &case["ba"],
            &mut failures,
        );
    }
    report(failures);
}

fn secondary_fields<T: FromState>() -> Value {
    json!(
        get_secondary_fields::<T>()
            .into_iter()
            .map(|(name, t, max)| json!([name, t, max]))
            .collect::<Vec<_>>()
    )
}

#[test]
fn schemas_match_gramps() {
    let data = fixture();
    let mut failures = Vec::new();
    check(
        "Event",
        &Event::get_schema(),
        &data["schemas"]["Event"],
        &mut failures,
    );
    check(
        "Family",
        &Family::get_schema(),
        &data["schemas"]["Family"],
        &mut failures,
    );
    check(
        "Event secondary fields",
        &secondary_fields::<Event>(),
        &data["secondary_fields"]["Event"],
        &mut failures,
    );
    check(
        "Family secondary fields",
        &secondary_fields::<Family>(),
        &data["secondary_fields"]["Family"],
        &mut failures,
    );
    report(failures);
}

/// `Event.set_object_state` fails without `type` or `description`, as Gramps does (`KeyError`); `Family` keeps what the state does not give.
#[test]
fn required_state_keys() {
    let mut event = Event::new();
    assert!(
        event
            .set_object_state(&json!({"type": {"_class": "EventType", "value": 12, "string": ""}}))
            .is_err()
    );
    assert!(
        event
            .set_object_state(&json!({"description": "x"}))
            .is_err()
    );
    let mut family = Family::new();
    family.complete = 1;
    family.set_object_state(&json!({"private": true})).unwrap();
    assert!(family.private);
    assert_eq!(family.complete, 1);
}
