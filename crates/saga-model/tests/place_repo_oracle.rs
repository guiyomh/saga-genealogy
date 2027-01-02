//! Compares `Place` and `Repository` with gramps/gen/lib on the cases that `port/tools/oracle/place_repo_fixture.py` recorded, strictly: a missing or extra key of a state is a difference. Also checks the round trips `unserialize(serialize())`, `set_object_state(get_object_state())`, `json_utils::data_to_object` and `string_to_object`.

mod common;

use saga_model::baseobj::{BaseObject, FromState, Handle};
use saga_model::citationbase::{CitationBase, IndirectCitationBase};
use saga_model::json_utils;
use saga_model::notebase::NoteBase;
use saga_model::place::Place;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::repo::Repository;
use saga_model::tableobj::get_secondary_fields;
use serde_json::{Value, json};

const FIXTURE: &str = include_str!("data/place_repo_oracle.json");

struct Diff(Vec<String>);

impl Diff {
    /// serde_json compares maps without order: the text is compared, which checks the order of the keys too.
    fn check(&mut self, what: impl std::fmt::Display, got: &Value, expected: &Value) {
        if serde_json::to_string(got).ok() != serde_json::to_string(expected).ok() {
            self.0
                .push(format!("{what}:\n  got      {got}\n  expected {expected}"));
        }
    }
}

fn from_state<T: FromState>(state: &Value) -> T {
    let mut obj = T::default();
    obj.set_object_state(state).expect("state");
    obj
}

fn str_of(v: &Value) -> &str {
    v.as_str().expect("string")
}

fn handles(v: &Value) -> Vec<Handle> {
    v.as_array()
        .expect("handles")
        .iter()
        .map(|h| str_of(h).to_owned())
        .collect()
}

/// Gramps lists a missing Gramps ID as `None`, Saga as "".
fn expected_text_data(v: &Value) -> Value {
    Value::Array(
        v.as_array()
            .expect("list")
            .iter()
            .map(|x| if x.is_null() { json!("") } else { x.clone() })
            .collect(),
    )
}

/// What differs between the two classes: their citation mixin and their merge.
trait Case: FromState + BaseObject + BasicPrimaryObject + NoteBase + Clone + 'static {
    fn has_citation(&self, handle: &str) -> bool;
    fn citation_list(&self) -> Vec<Handle>;
    fn replace_citations(&mut self, old: &str, new: &str);
    fn remove_citations(&mut self, list: &[Handle]);
    fn merge_with(&mut self, other: &Self);
    fn extra(&self, _d: &mut Diff, _what: &str, _case: &Value) {}
}

impl Case for Place {
    fn has_citation(&self, handle: &str) -> bool {
        self.has_citation_reference(handle)
    }
    fn citation_list(&self) -> Vec<Handle> {
        self.get_citation_list().clone()
    }
    fn replace_citations(&mut self, old: &str, new: &str) {
        self.replace_citation_references(old, new);
    }
    fn remove_citations(&mut self, list: &[Handle]) {
        self.remove_citation_references(list);
    }
    fn merge_with(&mut self, other: &Self) {
        self.merge(other);
    }
    fn extra(&self, d: &mut Diff, what: &str, case: &Value) {
        let names: Vec<Value> = self
            .get_all_names()
            .into_iter()
            .map(BaseObject::serialize)
            .collect();
        d.check(
            format!("{what} all_names"),
            &json!(names),
            &case["all_names"],
        );
    }
}

impl Case for Repository {
    fn has_citation(&self, handle: &str) -> bool {
        self.has_citation_reference(handle)
    }
    fn citation_list(&self) -> Vec<Handle> {
        self.get_citation_list()
    }
    fn replace_citations(&mut self, old: &str, new: &str) {
        self.replace_citation_references(old, new);
    }
    fn remove_citations(&mut self, list: &[Handle]) {
        self.remove_citation_references(list);
    }
    fn merge_with(&mut self, other: &Self) {
        self.merge(other);
    }
}

fn check_cases<T: Case>(d: &mut Diff, cases: &Value) {
    for (n, case) in cases.as_array().expect("cases").iter().enumerate() {
        let obj: T = from_state(&case["dict"]);
        let what = format!("{} {n}", T::CLASS_NAME);
        d.check(
            format!("{what} serialize"),
            &obj.serialize(),
            &case["serialize"],
        );
        d.check(
            format!("{what} dict"),
            &json_utils::object_to_dict(&obj),
            &case["dict"],
        );
        d.check(
            format!("{what} text_data"),
            &json!(obj.get_text_data_list()),
            &expected_text_data(&case["text_data"]),
        );
        let referenced: Vec<Value> = obj
            .get_referenced_handles_recursively()
            .into_iter()
            .map(|(c, h)| json!([c, h]))
            .collect();
        // Gramps lists `("Place", None)` for a `PlaceRef` without a handle; Saga lists nothing (port/notes.md, M2).
        let expected: Vec<Value> = case["referenced"]
            .as_array()
            .expect("referenced")
            .iter()
            .filter(|pair| !pair[1].is_null())
            .cloned()
            .collect();
        d.check(
            format!("{what} referenced"),
            &json!(referenced),
            &json!(expected),
        );
        for m in case["matches"].as_array().expect("matches") {
            let got = obj.matches_string(str_of(&m[0]), m[1].as_bool().expect("bool"));
            d.check(format!("{what} matches {m}"), &json!(got), &m[2]);
        }
        for h in case["has"].as_array().expect("has") {
            let got = obj.has_handle_reference(str_of(&h[0]), str_of(&h[1]));
            d.check(format!("{what} has {h}"), &json!(got), &h[2]);
        }
        for r in case["remove"].as_array().expect("remove") {
            let mut o = obj.clone();
            let gone = handles(&r[1]);
            o.remove_handle_references(str_of(&r[0]), &gone);
            d.check(
                format!("{what} remove {} {}", r[0], r[1]),
                &o.serialize(),
                &common::without_links_left(T::CLASS_NAME, str_of(&r[0]), &gone, &r[2]),
            );
        }
        for r in case["replace"].as_array().expect("replace") {
            let mut o = obj.clone();
            o.replace_handle_reference(str_of(&r[0]), str_of(&r[1]), str_of(&r[2]));
            d.check(
                format!("{what} replace {} {} {}", r[0], r[1], r[2]),
                &o.serialize(),
                &r[3],
            );
        }
        let cit = &case["citation"];
        for h in cit["has"].as_array().expect("has") {
            d.check(
                format!("{what} has_citation_reference {}", h[0]),
                &json!(obj.has_citation(str_of(&h[0]))),
                &h[1],
            );
        }
        d.check(
            format!("{what} get_citation_list"),
            &json!(obj.citation_list()),
            &cit["list"],
        );
        let r = &cit["replace"];
        let mut o = obj.clone();
        o.replace_citations(str_of(&r[0]), str_of(&r[1]));
        d.check(
            format!("{what} replace_citation_references"),
            &o.serialize(),
            &r[2],
        );
        let r = &cit["remove"];
        let mut o = obj.clone();
        o.remove_citations(&handles(&r[0]));
        d.check(
            format!("{what} remove_citation_references"),
            &o.serialize(),
            &r[1],
        );
        for h in case["note_has"].as_array().expect("note_has") {
            d.check(
                format!("{what} has_note_reference {}", h[0]),
                &json!(obj.has_note_reference(str_of(&h[0]))),
                &h[1],
            );
        }
        obj.extra(d, &what, case);
        let other: T = from_state(&case["other"]);
        let mut merged = obj.clone();
        merged.merge_with(&other);
        d.check(format!("{what} merge"), &merged.serialize(), &case["merge"]);
        // Round trips.
        let mut again = T::default();
        again.unserialize(&obj.serialize()).expect("unserialize");
        d.check(
            format!("{what} unserialize"),
            &again.serialize(),
            &case["serialize"],
        );
        let back: T = from_state(&obj.get_object_state());
        d.check(
            format!("{what} set_object_state"),
            &back.get_object_state(),
            &case["dict"],
        );
        let built = json_utils::data_to_object(&case["dict"]).expect("data_to_object");
        d.check(
            format!("{what} data_to_object"),
            &built.serialize(),
            &case["serialize"],
        );
        let parsed = json_utils::string_to_object(&json_utils::object_to_string(&obj))
            .expect("string_to_object");
        d.check(
            format!("{what} string_to_object"),
            &parsed.get_object_state(),
            &case["dict"],
        );
    }
}

fn fields<T: FromState>() -> Value {
    json!(
        get_secondary_fields::<T>()
            .into_iter()
            .map(|(k, t, m)| json!([k, t, m]))
            .collect::<Vec<_>>()
    )
}

fn report(d: Diff) {
    assert!(
        d.0.is_empty(),
        "{} differences with Gramps; first ones:\n{}",
        d.0.len(),
        d.0.iter().take(8).cloned().collect::<Vec<_>>().join("\n")
    );
}

#[test]
fn places_match_gramps() {
    let fixture: Value = serde_json::from_str(FIXTURE).expect("fixture");
    let mut d = Diff(Vec::new());
    check_cases::<Place>(&mut d, &fixture["cases"]["Place"]);
    report(d);
}

#[test]
fn repositories_match_gramps() {
    let fixture: Value = serde_json::from_str(FIXTURE).expect("fixture");
    let mut d = Diff(Vec::new());
    check_cases::<Repository>(&mut d, &fixture["cases"]["Repository"]);
    report(d);
}

#[test]
fn new_objects_schemas_and_fields_match_gramps() {
    let fixture: Value = serde_json::from_str(FIXTURE).expect("fixture");
    let mut d = Diff(Vec::new());
    let new = &fixture["new"];
    d.check(
        "Place()",
        &Place::new().serialize(),
        &new["Place"]["serialize"],
    );
    d.check(
        "Place() dict",
        &Place::new().get_object_state(),
        &new["Place"]["dict"],
    );
    d.check(
        "Repository()",
        &Repository::new().serialize(),
        &new["Repository"]["serialize"],
    );
    d.check(
        "Repository() dict",
        &Repository::new().get_object_state(),
        &new["Repository"]["dict"],
    );
    let schemas = &fixture["schemas"];
    d.check("Place schema", &Place::get_schema(), &schemas["Place"]);
    d.check(
        "Repository schema",
        &Repository::get_schema(),
        &schemas["Repository"],
    );
    let sf = &fixture["secondary_fields"];
    d.check("Place secondary fields", &fields::<Place>(), &sf["Place"]);
    d.check(
        "Repository secondary fields",
        &fields::<Repository>(),
        &sf["Repository"],
    );
    report(d);
}
