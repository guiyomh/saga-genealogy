//! Compares `StyledTextTag`, `StyledText`, `Note` and `Tag` with gramps/gen/lib on the cases that `port/tools/oracle/notes_fixture.py` recorded, strictly: a missing or extra key of a state is a difference. Also checks the round trips `unserialize(serialize())`, `set_object_state(get_object_state())` and `json_utils::data_to_object`.

use saga_model::baseobj::{BaseObject, FromState};
use saga_model::json_utils;
use saga_model::note::Note;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::styledtext::{ModArgs, ModValue, StyledText, TextItem};
use saga_model::styledtexttag::StyledTextTag;
use saga_model::tableobj::get_secondary_fields;
use saga_model::tag::Tag;
use serde_json::{Value, json};

const FIXTURE: &str = include_str!("data/notes_oracle.json");

struct Diff(Vec<String>);

impl Diff {
    fn check(&mut self, what: impl std::fmt::Display, got: &Value, expected: &Value) {
        if got != expected {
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

fn int_of(v: &Value) -> i64 {
    v.as_i64().expect("int")
}

/// `get_text_data_list`: Gramps lists a missing Gramps ID as `None`, Saga as "".
fn text_data(obj: &dyn BaseObject) -> Value {
    json!(obj.get_text_data_list())
}

fn expected_text_data(v: &Value) -> Value {
    Value::Array(
        v.as_array()
            .expect("list")
            .iter()
            .map(|x| if x.is_null() { json!("") } else { x.clone() })
            .collect(),
    )
}

/// The checks every object shares, and the round trips.
fn common<T: FromState + BaseObject + 'static>(d: &mut Diff, n: usize, case: &Value) -> T {
    let obj: T = from_state(&case["obj"]);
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
        &text_data(&obj),
        &expected_text_data(&case["text_data"]),
    );
    let referenced: Vec<Value> = obj
        .get_referenced_handles_recursively()
        .into_iter()
        .map(|(c, h)| json!([c, h]))
        .collect();
    d.check(
        format!("{what} referenced"),
        &json!(referenced),
        &case["referenced"],
    );
    for m in case["matches"].as_array().expect("matches") {
        let got = obj.matches_string(str_of(&m[0]), m[1].as_bool().expect("bool"));
        d.check(format!("{what} matches {m}"), &json!(got), &m[2]);
    }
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
        &built.get_object_state(),
        &case["dict"],
    );
    d.check(
        format!("{what} string"),
        &json_utils::string_to_dict(&json_utils::object_to_string(&obj)).expect("json"),
        &case["dict"],
    );
    obj
}

fn result_json(r: Result<StyledText, saga_model::styledtext::PyError>) -> Value {
    match r {
        Ok(t) => t.serialize(),
        Err(e) => json!({"error": e.exception}),
    }
}

fn styled_cases(d: &mut Diff, cases: &Value) {
    for (n, case) in cases.as_array().expect("styled").iter().enumerate() {
        let st: StyledText = common(d, n, case);
        for split in case["split"].as_array().expect("split") {
            let sep = split[0].as_str();
            let got = match st.split(sep, int_of(&split[1])) {
                Ok(parts) => json!(parts.iter().map(BaseObject::serialize).collect::<Vec<_>>()),
                Err(e) => json!({"error": e.exception}),
            };
            d.check(format!("StyledText {n} split {split}"), &got, &split[2]);
        }
        let joiner: StyledText = from_state(&case["joiner"]);
        let styled_items: Vec<Option<StyledText>> = case["items"]
            .as_array()
            .expect("items")
            .iter()
            .map(|i| i.is_object().then(|| from_state(i)))
            .collect();
        let items: Vec<TextItem<'_>> = case["items"]
            .as_array()
            .expect("items")
            .iter()
            .zip(&styled_items)
            .map(|(raw, styled)| match styled {
                Some(s) => TextItem::Styled(s),
                None => TextItem::Str(str_of(raw)),
            })
            .collect();
        d.check(
            format!("StyledText {n} join"),
            &joiner.join(&items).serialize(),
            &case["join"],
        );
        let args = &case["replace_args"];
        d.check(
            format!("StyledText {n} replace {args}"),
            &result_json(st.replace(str_of(&args[0]), &joiner, int_of(&args[1]))),
            &case["replace"],
        );
        let mut other: StyledText = from_state(&case["other"]);
        let total = st.add(&mut other);
        d.check(
            format!("StyledText {n} add"),
            &json!([total.serialize(), other.serialize(), st.serialize()]),
            &case["add"],
        );
        d.check(
            format!("StyledText {n} add_str"),
            &st.add_str(str_of(&case["plain"])).serialize(),
            &case["add_str"],
        );
        let other: StyledText = from_state(&case["other"]);
        let mut twice = StyledText::default();
        twice.unserialize(&st.serialize()).expect("unserialize");
        twice.unserialize(&other.serialize()).expect("unserialize");
        d.check(
            format!("StyledText {n} unserialize twice"),
            &twice.serialize(),
            &case["unserialize_twice"],
        );
        d.check(
            format!("StyledText {n} comparisons"),
            &json!([st.lt(&other), st.le(&other), st.gt(&other), st.ge(&other)]),
            &case["lt"],
        );
    }
}

fn mod_value(v: &Value) -> ModValue {
    if let Some(s) = v.get("styled") {
        ModValue::Styled(from_state(s))
    } else if let Some(i) = v.get("int") {
        ModValue::Int(int_of(i))
    } else {
        ModValue::Str(str_of(&v["str"]).to_owned())
    }
}

fn mod_cases(d: &mut Diff, cases: &Value) {
    for (n, case) in cases.as_array().expect("mod").iter().enumerate() {
        let template: StyledText = from_state(&case["template"]);
        let args = &case["args"];
        let mut margs = if let Some(v) = args.get("single") {
            ModArgs::Single(mod_value(v))
        } else if let Some(v) = args.get("tuple") {
            ModArgs::Tuple(v.as_array().expect("tuple").iter().map(mod_value).collect())
        } else {
            ModArgs::Map(
                args["map"]
                    .as_array()
                    .expect("map")
                    .iter()
                    .map(|kv| (str_of(&kv[0]).to_owned(), mod_value(&kv[1])))
                    .collect(),
            )
        };
        let what = format!("mod {n} {:?}", template.string);
        d.check(
            &what,
            &result_json(template.mod_format(&mut margs)),
            &case["result"],
        );
        let params: Vec<&ModValue> = match &margs {
            ModArgs::Single(v) => vec![v],
            ModArgs::Tuple(v) => v.iter().collect(),
            ModArgs::Map(v) => v.iter().map(|(_, v)| v).collect(),
        };
        let after: Vec<Value> = params
            .iter()
            .map(|p| match p {
                ModValue::Styled(t) => t.serialize(),
                _ => Value::Null,
            })
            .collect();
        d.check(
            format!("{what} params after"),
            &json!(after),
            &case["params_after"],
        );
    }
}

fn handles(v: &Value) -> Vec<String> {
    v.as_array()
        .expect("handles")
        .iter()
        .map(|h| str_of(h).to_owned())
        .collect()
}

fn note_cases(d: &mut Diff, cases: &Value) {
    for (n, case) in cases.as_array().expect("notes").iter().enumerate() {
        let note: Note = common(d, n, case);
        let links: Vec<Value> = note
            .get_links()
            .into_iter()
            .map(|(a, b, c, e)| json!([a, b, c, e]))
            .collect();
        d.check(format!("Note {n} links"), &json!(links), &case["links"]);
        for h in case["has"].as_array().expect("has") {
            let got = note.has_handle_reference(str_of(&h[0]), str_of(&h[1]));
            d.check(format!("Note {n} has {h}"), &json!(got), &h[2]);
        }
        let r = &case["remove"];
        let mut removed = note.clone();
        removed.remove_handle_references(str_of(&r[0]), &handles(&r[1]));
        d.check(
            format!("Note {n} remove {}", r[1]),
            &removed.serialize(),
            &r[2],
        );
        let r = &case["replace"];
        let mut replaced = note.clone();
        replaced.replace_handle_reference(str_of(&r[0]), str_of(&r[1]), str_of(&r[2]));
        d.check(format!("Note {n} replace"), &replaced.serialize(), &r[3]);
        let other: Note = from_state(&case["other"]);
        let mut merged = note.clone();
        merged.merge(&other);
        d.check(
            format!("Note {n} merge"),
            &merged.serialize(),
            &case["merge"],
        );
        d.check(format!("Note {n} get"), &json!(note.get()), &case["get"]);
    }
}

fn tag_cases(d: &mut Diff, cases: &Value) {
    for (n, case) in cases.as_array().expect("tags").iter().enumerate() {
        let tag: Tag = common(d, n, case);
        let other: Tag = from_state(&case["other"]);
        d.check(
            format!("Tag {n} is_empty"),
            &json!(tag.is_empty()),
            &case["is_empty"],
        );
        d.check(
            format!("Tag {n} are_equal"),
            &json!([tag.are_equal(Some(&other)), tag.are_equal(None)]),
            &case["are_equal"],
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

#[test]
fn notes_match_gramps() {
    let fixture: Value = serde_json::from_str(FIXTURE).expect("fixture");
    let mut d = Diff(Vec::new());
    styled_cases(&mut d, &fixture["styled"]);
    mod_cases(&mut d, &fixture["mod"]);
    note_cases(&mut d, &fixture["notes"]);
    tag_cases(&mut d, &fixture["tags"]);
    let schemas = &fixture["schemas"];
    d.check(
        "StyledTextTag schema",
        &StyledTextTag::get_schema(),
        &schemas["StyledTextTag"],
    );
    d.check(
        "StyledText schema",
        &StyledText::get_schema(),
        &schemas["StyledText"],
    );
    d.check("Note schema", &Note::get_schema(), &schemas["Note"]);
    d.check("Tag schema", &Tag::get_schema(), &schemas["Tag"]);
    d.check(
        "Note secondary fields",
        &fields::<Note>(),
        &fixture["secondary_fields"]["Note"],
    );
    d.check(
        "Tag secondary fields",
        &fields::<Tag>(),
        &fixture["secondary_fields"]["Tag"],
    );
    assert!(
        d.0.is_empty(),
        "{} differences with Gramps; first ones:\n{}",
        d.0.len(),
        d.0.iter().take(8).cloned().collect::<Vec<_>>().join("\n")
    );
}
