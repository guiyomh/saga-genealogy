//! Compares `Source`, `Citation` and `Media` with gramps/gen/lib on the cases that `port/tools/oracle/sources_fixture.py` recorded. JSON values are compared as text, so that a missing, extra or reordered key is a difference. Also checks the round trips `unserialize(serialize())`, `set_object_state(get_object_state())` and `json_utils::data_to_object`.
//!
//! Also ports the non-database part of gramps/gen/lib/test/serialize_test.py (`SourceCheck`, `CitationCheck`, `MediaCheck`: a new object goes through `object_to_data` and `data_to_object` unchanged) and of schema_test.py (the schemas themselves are compared with Gramps). Their `DatabaseCheck` parts and the per-object schema validation read `example.gramps`, which needs the XML import of milestone M3.

mod common;

use saga_model::baseobj::{BaseObject, FromState, Handle};
use saga_model::citation::Citation;
use saga_model::citationbase::{CitationBase, IndirectCitationBase};
use saga_model::json_utils;
use saga_model::media::Media;
use saga_model::mediabase::MediaBase;
use saga_model::notebase::NoteBase;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::src::Source;
use saga_model::tableobj::get_secondary_fields;
use saga_model::tagbase::TagBase;
use serde_json::{Value, json};

const FIXTURE: &str = include_str!("data/sources_oracle.json");
const HANDLES: [&str; 4] = ["h1", "h2", "h3", ""];
const PATTERNS: [&str; 12] = [
    "", "ten", "TEN", "Ä", "é", "census", "Unknown", "Book", "a", "zz", "S1", "png",
];
const CLASSNAMES: [&str; 7] = [
    "Citation",
    "Media",
    "Note",
    "Source",
    "Repository",
    "Tag",
    "Person",
];

struct Diff(Vec<String>);

impl Diff {
    /// Strict comparison: same text, so keys in the same order.
    fn check(&mut self, what: impl std::fmt::Display, got: &Value, want: &Value) {
        let (got_text, want_text) = (got.to_string(), want.to_string());
        if got_text != want_text {
            self.0.push(format!("{what}:\n  got  {got}\n  want {want}"));
        }
    }

    fn finish(self) {
        assert!(
            self.0.is_empty(),
            "{} differences, first ones:\n{}",
            self.0.len(),
            self.0
                .iter()
                .take(10)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
}

fn from<T: FromState>(data: &Value) -> T {
    let mut obj = T::default();
    obj.unserialize(data).unwrap();
    obj
}

fn strings(value: &Value) -> Vec<Handle> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect()
}

/// What the three classes do differently: the citation side (`CitationBase` or `IndirectCitationBase`), the media side, the date tuple without text and the repository methods.
trait Primary:
    FromState + BaseObject + BasicPrimaryObject + NoteBase + TagBase + Clone + 'static
{
    fn has_citation(&self, handle: &str) -> bool;
    fn replace_citation(&mut self, old: &str, new: &str);
    fn remove_citation(&mut self, list: &[Handle]);
    fn has_media(&self, _handle: &str) -> Option<bool> {
        None
    }
    fn replace_media(&mut self, _old: &str, _new: &str) {}
    fn remove_media(&mut self, _list: &[Handle]) {}
    fn serialized_no_text(&self) -> Option<Value> {
        None
    }
    fn merge_with(&mut self, other: &Self);
}

impl Primary for Source {
    fn has_citation(&self, handle: &str) -> bool {
        IndirectCitationBase::has_citation_reference(self, handle)
    }
    fn replace_citation(&mut self, old: &str, new: &str) {
        IndirectCitationBase::replace_citation_references(self, old, new);
    }
    fn remove_citation(&mut self, list: &[Handle]) {
        IndirectCitationBase::remove_citation_references(self, list);
    }
    fn has_media(&self, handle: &str) -> Option<bool> {
        Some(self.has_media_reference(handle))
    }
    fn replace_media(&mut self, old: &str, new: &str) {
        self.replace_media_references(old, new);
    }
    fn remove_media(&mut self, list: &[Handle]) {
        self.remove_media_references(list);
    }
    fn merge_with(&mut self, other: &Self) {
        self.merge(other);
    }
}

impl Primary for Citation {
    fn has_citation(&self, handle: &str) -> bool {
        IndirectCitationBase::has_citation_reference(self, handle)
    }
    fn replace_citation(&mut self, old: &str, new: &str) {
        IndirectCitationBase::replace_citation_references(self, old, new);
    }
    fn remove_citation(&mut self, list: &[Handle]) {
        IndirectCitationBase::remove_citation_references(self, list);
    }
    fn has_media(&self, handle: &str) -> Option<bool> {
        Some(self.has_media_reference(handle))
    }
    fn replace_media(&mut self, old: &str, new: &str) {
        self.replace_media_references(old, new);
    }
    fn remove_media(&mut self, list: &[Handle]) {
        self.remove_media_references(list);
    }
    fn serialized_no_text(&self) -> Option<Value> {
        Some(self.serialize_with(true))
    }
    fn merge_with(&mut self, other: &Self) {
        self.merge(other);
    }
}

impl Primary for Media {
    fn has_citation(&self, handle: &str) -> bool {
        CitationBase::has_citation_reference(self, handle)
    }
    fn replace_citation(&mut self, old: &str, new: &str) {
        CitationBase::replace_citation_references(self, old, new);
    }
    fn remove_citation(&mut self, list: &[Handle]) {
        CitationBase::remove_citation_references(self, list);
    }
    fn serialized_no_text(&self) -> Option<Value> {
        Some(self.serialize_with(true))
    }
    fn merge_with(&mut self, other: &Self) {
        self.merge(other);
    }
}

fn object_case<T: Primary>(case: &Value, d: &mut Diff) {
    let what = format!("{} {}", T::CLASS_NAME, case["serialized"]);
    let obj: T = from(&case["serialized"]);
    d.check(
        format!("{what} serialize"),
        &obj.serialize(),
        &case["serialized"],
    );
    if let Some(no_text) = obj.serialized_no_text() {
        d.check(
            format!("{what} serialize(no_text_date)"),
            &no_text,
            &case["serialized_no_text"],
        );
    }
    d.check(
        format!("{what} object_to_dict"),
        &json_utils::object_to_dict(&obj),
        &case["dict"],
    );
    let mut restored = T::default();
    restored.set_object_state(&case["dict"]).unwrap();
    d.check(
        format!("{what} set_object_state"),
        &restored.serialize(),
        &case["serialized"],
    );
    let built = json_utils::data_to_object(&case["dict"]).unwrap();
    d.check(
        format!("{what} data_to_object"),
        &built.get_object_state(),
        &case["dict"],
    );
    let text = json_utils::object_to_string(&obj);
    d.check(
        format!("{what} string_to_object"),
        &json_utils::string_to_object(&text).unwrap().serialize(),
        &case["serialized"],
    );
    d.check(
        format!("{what} text"),
        &json!(obj.get_text_data_list()),
        &case["text"],
    );
    d.check(
        format!("{what} referenced"),
        &json!(obj.get_referenced_handles()),
        &case["referenced"],
    );
    d.check(
        format!("{what} recursive"),
        &json!(obj.get_referenced_handles_recursively()),
        &case["recursive"],
    );
    let matches: Vec<Value> = PATTERNS
        .iter()
        .map(|p| json!([obj.matches_string(p, false), obj.matches_string(p, true)]))
        .collect();
    d.check(format!("{what} matches"), &json!(matches), &case["matches"]);
    for (classname, want_row) in CLASSNAMES
        .iter()
        .zip(case["has_handle"].as_array().unwrap())
    {
        for (handle, want) in HANDLES.iter().zip(want_row.as_array().unwrap()) {
            // Gramps raises here (`Citation`, "Note", notes present); Saga answers, see `port/notes.md`, M2.
            if want.is_object() {
                continue;
            }
            d.check(
                format!("{what} has_handle_reference({classname}, {handle})"),
                &json!(obj.has_handle_reference(classname, handle)),
                want,
            );
        }
    }
    let has_note: Vec<bool> = HANDLES.iter().map(|h| obj.has_note_reference(h)).collect();
    d.check(
        format!("{what} has_note"),
        &json!(has_note),
        &case["has_note"],
    );
    let has_cit: Vec<bool> = HANDLES.iter().map(|h| obj.has_citation(h)).collect();
    d.check(
        format!("{what} has_citation"),
        &json!(has_cit),
        &case["has_citation"],
    );
    if !case["has_media"].is_null() {
        let has_media: Vec<Option<bool>> = HANDLES.iter().map(|h| obj.has_media(h)).collect();
        d.check(
            format!("{what} has_media"),
            &json!(has_media),
            &case["has_media"],
        );
    }
    for m in case["mutations"].as_array().unwrap() {
        let mut work = obj.clone();
        let (h1, h2) = (m["h1"].as_str().unwrap(), m["h2"].as_str().unwrap());
        let classname = m["classname"].as_str().unwrap();
        let list = strings(&m["list"]);
        let op = m["op"].as_str().unwrap();
        match op {
            "remove_handle" => work.remove_handle_references(classname, &list),
            "replace_handle" => work.replace_handle_reference(classname, h1, h2),
            "replace_note" => work.replace_note_references(h1, h2),
            "remove_note" => work.remove_note(h1),
            "remove_note_refs" => work.remove_note_references(&list),
            "replace_citation" => work.replace_citation(h1, h2),
            "remove_citation" => work.remove_citation(&list),
            "replace_tag" => work.replace_tag_references(h1, h2),
            "replace_media" => work.replace_media(h1, h2),
            "remove_media" => work.remove_media(&list),
            "replace_repo" | "remove_repo" => {
                let mut src: Source = from(&work.serialize());
                if op == "replace_repo" {
                    src.replace_repo_references(h1, h2);
                } else {
                    src.remove_repo_references(&list);
                }
                work = from(&src.serialize());
            }
            other => panic!("unknown op {other}"),
        }
        let expected = if op == "remove_handle" {
            common::without_links_left(T::CLASS_NAME, classname, &list, &m["result"])
        } else {
            m["result"].clone()
        };
        d.check(format!("{what} {m}"), &work.serialize(), &expected);
    }
}

fn merge_case<T: Primary>(case: &Value, d: &mut Diff) {
    let mut a: T = from(&case["a"]);
    let b: T = from(&case["b"]);
    a.merge_with(&b);
    d.check(
        format!("{} merge {} {}", T::CLASS_NAME, case["a"], case["b"]),
        &a.serialize(),
        &case["merged"],
    );
}

#[test]
fn objects_match_gramps() {
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    let mut d = Diff(Vec::new());
    for case in fixture["objects"].as_array().unwrap() {
        match case["class"].as_str().unwrap() {
            "Source" => object_case::<Source>(case, &mut d),
            "Citation" => object_case::<Citation>(case, &mut d),
            "Media" => object_case::<Media>(case, &mut d),
            other => panic!("unknown class {other}"),
        }
    }
    for case in fixture["repo_replaces"].as_array().unwrap() {
        let mut src: Source = from(&case["start"]);
        src.replace_repo_references(case["h1"].as_str().unwrap(), case["h2"].as_str().unwrap());
        d.check(
            format!("replace_repo_references {case}"),
            &src.serialize(),
            &case["end"],
        );
    }
    d.finish();
}

#[test]
fn merges_match_gramps() {
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    let mut d = Diff(Vec::new());
    for case in fixture["merges"].as_array().unwrap() {
        match case["class"].as_str().unwrap() {
            "Source" => merge_case::<Source>(case, &mut d),
            "Citation" => merge_case::<Citation>(case, &mut d),
            "Media" => merge_case::<Media>(case, &mut d),
            other => panic!("unknown class {other}"),
        }
    }
    d.finish();
}

#[test]
fn set_path_matches_gramps() {
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    let mut d = Diff(Vec::new());
    for case in fixture["paths"].as_array().unwrap() {
        let mut media = Media::new();
        media.set_path(case[0].as_str().unwrap());
        // `//srv/share` is a share there, which `..` does not leave.
        let share = json!("//srv/share/f.png");
        let want = if cfg!(windows) && case[0] == "//srv/share/../f.png" {
            &share
        } else {
            &case[1]
        };
        d.check(
            format!("set_path({})", case[0]),
            &json!(media.get_path()),
            want,
        );
    }
    d.finish();
}

fn fields<T: FromState>() -> Value {
    json!(
        get_secondary_fields::<T>()
            .into_iter()
            .map(|(k, t, m)| json!([k, t, m]))
            .collect::<Vec<_>>()
    )
}

#[test]
fn schemas_match_gramps() {
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    let mut d = Diff(Vec::new());
    let schemas = &fixture["schemas"];
    d.check("Source schema", &Source::get_schema(), &schemas["Source"]);
    d.check(
        "Citation schema",
        &Citation::get_schema(),
        &schemas["Citation"],
    );
    d.check("Media schema", &Media::get_schema(), &schemas["Media"]);
    let secondary = &fixture["secondary_fields"];
    d.check("Source fields", &fields::<Source>(), &secondary["Source"]);
    d.check(
        "Citation fields",
        &fields::<Citation>(),
        &secondary["Citation"],
    );
    d.check("Media fields", &fields::<Media>(), &secondary["Media"]);
    d.finish();
}

/// gramps/gen/lib/test/serialize_test.py, `BaseCheck.test_data_to_object`, for `SourceCheck`, `CitationCheck` and `MediaCheck`: the state of a new object has no handle and gives back the same object. (Gramps also checks that `data_to_object` returns the very object `object_to_data` was given, through the cache of `DataDict`, which Saga does not have.)
mod serialize_test {
    use super::*;

    fn base_check<T: FromState + BaseObject>() {
        let object = T::default();
        let data = json_utils::object_to_dict(&object);
        assert_eq!(data["handle"], Value::Null);
        let obj = json_utils::data_to_object(&data).unwrap();
        assert_eq!(object.serialize(), obj.serialize());
    }

    #[test]
    fn source_check() {
        base_check::<Source>();
    }

    #[test]
    fn citation_check() {
        base_check::<Citation>();
    }

    #[test]
    fn media_check() {
        base_check::<Media>();
    }
}
