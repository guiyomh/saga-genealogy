//! Compares `Attribute`, `SrcAttribute`, `MediaRef`, `EventRef`, `RepoRef` and the list mixins `AttributeBase`, `SrcAttributeBase`, `MediaBase` and `EventBase` with gramps/gen/lib on the cases that `port/tools/oracle/refs_fixture.py` recorded. JSON values are compared as text, so that a missing, extra or reordered key is a difference.

use saga_model::attrbase::AttributeRootBase;
use saga_model::attribute::Attribute;
use saga_model::baseobj::{BaseObject, Equivalence, FromState};
use saga_model::citationbase::CitationBase;
use saga_model::eventbase::EventBase;
use saga_model::eventref::EventRef;
use saga_model::json_utils;
use saga_model::mediabase::MediaBase;
use saga_model::mediaref::MediaRef;
use saga_model::notebase::NoteBase;
use saga_model::reporef::RepoRef;
use saga_model::secondaryobj::SecondaryObject;
use saga_model::srcattribute::SrcAttribute;
use saga_model::{EventRoleType, GrampsType};
use serde_json::{Value, json};

const FIXTURE: &str = include_str!("data/refs_oracle.json");
const HANDLES: [&str; 4] = ["h1", "h2", "h3", ""];
const PATTERNS: [&str; 10] = [
    "", "ten", "TEN", "Ä", "é", "Unknown", "Primary", "Book", "a", "zz",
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

fn equivalence(e: Equivalence) -> Value {
    json!(e as i32)
}

/// The checks every class shares: serialization, state, round trips, text, handles, search.
fn common<T: FromState + BaseObject + 'static>(case: &Value, failures: &mut Vec<String>) -> T {
    let what = format!("{} {}", T::CLASS_NAME, case["serialized"]);
    let obj: T = from(&case["serialized"]);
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
        &restored.serialize(),
        &case["serialized"],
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
        &case["text"],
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
    obj
}

fn has_citation<T: CitationBase>(obj: &T) -> Value {
    json!(
        HANDLES
            .iter()
            .map(|h| obj.has_citation_reference(h))
            .collect::<Vec<_>>()
    )
}

fn has_note<T: NoteBase>(obj: &T) -> Value {
    json!(
        HANDLES
            .iter()
            .map(|h| obj.has_note_reference(h))
            .collect::<Vec<_>>()
    )
}

type CitationOp<T> = fn(&mut T, &str, &str, &str, &[String]);

/// The citation and note methods that reach the children.
fn mutate<T: NoteBase + BaseObject + Clone>(
    obj: &T,
    m: &Value,
    citations: Option<CitationOp<T>>,
) -> Value {
    let mut work = obj.clone();
    let (h1, h2) = (m["h1"].as_str().unwrap(), m["h2"].as_str().unwrap());
    let list = strings(&m["list"]);
    match m["op"].as_str().unwrap() {
        "replace_note" => work.replace_note_references(h1, h2),
        "remove_note" => work.remove_note(h1),
        "remove_note_refs" => work.remove_note_references(&list),
        op => citations.unwrap_or_else(|| panic!("{op} without citations"))(
            &mut work, op, h1, h2, &list,
        ),
    }
    work.serialize()
}

fn citation_op<T: CitationBase>(obj: &mut T, op: &str, h1: &str, h2: &str, list: &[String]) {
    match op {
        "replace_citation" => obj.replace_citation_references(h1, h2),
        "remove_citation" => obj.remove_citation_references(list),
        _ => unreachable!("{op}"),
    }
}

fn mutations<T: NoteBase + BaseObject + Clone>(
    obj: &T,
    case: &Value,
    citations: Option<CitationOp<T>>,
    failures: &mut Vec<String>,
) {
    for m in case["mutations"].as_array().unwrap() {
        check(
            &format!("{} {} {m}", obj.class_name(), case["serialized"]),
            &mutate(obj, m, citations),
            &m["result"],
            failures,
        );
    }
}

#[test]
fn objects_match_gramps() {
    let data = fixture();
    let mut failures = Vec::new();
    for case in data["objects"].as_array().unwrap() {
        match case["class"].as_str().unwrap() {
            "Attribute" => {
                let obj: Attribute = common(case, &mut failures);
                check(
                    "Attribute has_citation",
                    &has_citation(&obj),
                    &case["has_citation"],
                    &mut failures,
                );
                check(
                    "Attribute has_note",
                    &has_note(&obj),
                    &case["has_note"],
                    &mut failures,
                );
                mutations(&obj, case, Some(citation_op::<Attribute>), &mut failures);
            }
            "SrcAttribute" => {
                common::<SrcAttribute>(case, &mut failures);
            }
            "MediaRef" => {
                let obj: MediaRef = common(case, &mut failures);
                check(
                    "MediaRef has_citation",
                    &has_citation(&obj),
                    &case["has_citation"],
                    &mut failures,
                );
                check(
                    "MediaRef has_note",
                    &has_note(&obj),
                    &case["has_note"],
                    &mut failures,
                );
                mutations(&obj, case, Some(citation_op::<MediaRef>), &mut failures);
            }
            "EventRef" => {
                let obj: EventRef = common(case, &mut failures);
                check(
                    "EventRef has_citation",
                    &has_citation(&obj),
                    &case["has_citation"],
                    &mut failures,
                );
                check(
                    "EventRef has_note",
                    &has_note(&obj),
                    &case["has_note"],
                    &mut failures,
                );
                mutations(&obj, case, Some(citation_op::<EventRef>), &mut failures);
            }
            "RepoRef" => {
                let obj: RepoRef = common(case, &mut failures);
                check(
                    "RepoRef has_note",
                    &has_note(&obj),
                    &case["has_note"],
                    &mut failures,
                );
                mutations(&obj, case, None, &mut failures);
            }
            other => panic!("unknown class {other}"),
        }
    }
    assert!(
        failures.is_empty(),
        "{} differences:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

fn merge_case<T: FromState + SecondaryObject + Clone>(case: &Value, failures: &mut Vec<String>) {
    let a: T = from(&case["a"]);
    let b: T = from(&case["b"]);
    let what = format!("{} {} / {}", T::CLASS_NAME, case["a"], case["b"]);
    check(
        &format!("{what} is_equivalent"),
        &equivalence(a.is_equivalent(&b)),
        &case["equivalent"],
        failures,
    );
    check(
        &format!("{what} is_equal"),
        &json!(a.is_equal(&b)),
        &case["is_equal"],
        failures,
    );
    let mut merged = a.clone();
    merged.merge(&b);
    check(
        &format!("{what} merge"),
        &merged.serialize(),
        &case["merged"],
        failures,
    );
}

#[test]
fn equivalence_and_merge_match_gramps() {
    let data = fixture();
    let mut failures = Vec::new();
    for case in data["merges"].as_array().unwrap() {
        match case["class"].as_str().unwrap() {
            "Attribute" => merge_case::<Attribute>(case, &mut failures),
            "SrcAttribute" => merge_case::<SrcAttribute>(case, &mut failures),
            "MediaRef" => merge_case::<MediaRef>(case, &mut failures),
            "EventRef" => merge_case::<EventRef>(case, &mut failures),
            "RepoRef" => merge_case::<RepoRef>(case, &mut failures),
            other => panic!("unknown class {other}"),
        }
    }
    assert!(
        failures.is_empty(),
        "{} differences:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[derive(Default)]
struct Attributes(Vec<Attribute>);

impl AttributeRootBase for Attributes {
    type Attr = Attribute;
    fn attribute_list(&self) -> &Vec<Attribute> {
        &self.0
    }
    fn attribute_list_mut(&mut self) -> &mut Vec<Attribute> {
        &mut self.0
    }
}

#[derive(Default)]
struct SrcAttributes(Vec<SrcAttribute>);

impl AttributeRootBase for SrcAttributes {
    type Attr = SrcAttribute;
    fn attribute_list(&self) -> &Vec<SrcAttribute> {
        &self.0
    }
    fn attribute_list_mut(&mut self) -> &mut Vec<SrcAttribute> {
        &mut self.0
    }
}

#[derive(Default)]
struct Media(Vec<MediaRef>);

impl MediaBase for Media {
    fn media_list(&self) -> &Vec<MediaRef> {
        &self.0
    }
    fn media_list_mut(&mut self) -> &mut Vec<MediaRef> {
        &mut self.0
    }
}

#[derive(Default)]
struct Events(Vec<EventRef>);

impl EventBase for Events {
    fn event_ref_list(&self) -> &Vec<EventRef> {
        &self.0
    }
    fn event_ref_list_mut(&mut self) -> &mut Vec<EventRef> {
        &mut self.0
    }
}

fn list<T: FromState>(value: &Value) -> Vec<T> {
    value.as_array().unwrap().iter().map(from).collect()
}

#[test]
fn list_mixins_match_gramps() {
    let data = fixture();
    let mut failures = Vec::new();
    for case in data["bases"].as_array().unwrap() {
        let what = format!("{} {} {}", case["kind"], case["op"], case);
        let h1 = case["h1"].as_str().unwrap_or_default();
        let h2 = case["h2"].as_str().unwrap_or_default();
        let handles = if case["list"].is_array() {
            strings(&case["list"])
        } else {
            Vec::new()
        };
        let (end, result) = match case["kind"].as_str().unwrap() {
            "attribute" => {
                let mut holder = Attributes(list(&case["start"]));
                let other = Attributes(list(&case["other"]));
                holder.merge_attribute_list(&other);
                (holder.serialize_attribute_list(), Value::Null)
            }
            "src_attribute" => {
                let mut holder = SrcAttributes(list(&case["start"]));
                let other = SrcAttributes(list(&case["other"]));
                holder.merge_attribute_list(&other);
                (holder.serialize_attribute_list(), Value::Null)
            }
            "media" => {
                let mut holder = Media(list(&case["start"]));
                let other = Media(list(&case["other"]));
                let mut result = Value::Null;
                match case["op"].as_str().unwrap() {
                    "has" => result = json!(holder.has_media_reference(h1)),
                    "remove" => holder.remove_media_references(&handles),
                    "replace" => holder.replace_media_references(h1, h2),
                    "merge" => holder.merge_media_list(&other),
                    "add" => other
                        .0
                        .iter()
                        .for_each(|r| holder.add_media_reference(r.clone())),
                    op => panic!("{op}"),
                }
                (holder.serialize_media_list(), result)
            }
            "event" => {
                let mut holder = Events(list(&case["start"]));
                let other = Events(list(&case["other"]));
                let mut result = Value::Null;
                match case["op"].as_str().unwrap() {
                    "has" => result = json!(holder.has_event_reference(h1)),
                    "remove" => holder.remove_event_references(&handles),
                    "replace" => holder.replace_event_references(h1, h2),
                    "add" => other.0.iter().for_each(|r| holder.add_event_ref(r.clone())),
                    "primary" => {
                        let role = &case["role"];
                        let role = EventRoleType::unserialize((
                            role[0].as_i64().unwrap() as i32,
                            role[1].as_str().unwrap(),
                        ));
                        result = json!(
                            holder
                                .get_primary_event_ref_list(&role)
                                .map(BaseObject::serialize)
                                .collect::<Vec<_>>()
                        );
                    }
                    op => panic!("{op}"),
                }
                (holder.serialize_event_ref_list(), result)
            }
            other => panic!("unknown kind {other}"),
        };
        check(&format!("{what} end"), &end, &case["end"], &mut failures);
        check(
            &format!("{what} result"),
            &result,
            &case["result"],
            &mut failures,
        );
    }
    assert!(
        failures.is_empty(),
        "{} differences:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn schemas_match_gramps() {
    let data = fixture();
    let schemas = &data["schemas"];
    let mut failures = Vec::new();
    check(
        "Attribute",
        &Attribute::get_schema(),
        &schemas["Attribute"],
        &mut failures,
    );
    check(
        "SrcAttribute",
        &SrcAttribute::get_schema(),
        &schemas["SrcAttribute"],
        &mut failures,
    );
    check(
        "MediaRef",
        &MediaRef::get_schema(),
        &schemas["MediaRef"],
        &mut failures,
    );
    check(
        "EventRef",
        &EventRef::get_schema(),
        &schemas["EventRef"],
        &mut failures,
    );
    check(
        "RepoRef",
        &RepoRef::get_schema(),
        &schemas["RepoRef"],
        &mut failures,
    );
    assert!(
        failures.is_empty(),
        "{} differences:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// `set_object_state` of `MediaRef` and `EventRef` fails without `rect` or `role`, as Gramps does (`KeyError`).
#[test]
fn required_state_keys() {
    let mut media_ref = MediaRef::default();
    assert!(
        media_ref
            .set_object_state(&json!({"private": true}))
            .is_err()
    );
    let mut event_ref = EventRef::default();
    assert!(
        event_ref
            .set_object_state(&json!({"private": true}))
            .is_err()
    );
    assert!(GrampsType::is_default(&event_ref.role));
}
