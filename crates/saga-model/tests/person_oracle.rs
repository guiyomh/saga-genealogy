//! Compares `Person` and `GenderStats` with gramps/gen/lib on what `port/tools/oracle/person_fixture.py` recorded: random persons with every kind of child object (serialization, state, text data, referenced handles, `matches_string`, `has_handle_reference`, the citation and note searches, the nickname, the birth, death and main parent family), mutations on copies (handle references removed and replaced, birth and death set, family lists, gender, citation and note references), pairs (`merge` and the `_merge_*` helpers), `GenderStats.count_person` and `uncount_person` sequences, and the schema.
//!
//! States and schemas are compared as JSON text, so that the order of the keys counts.

use saga_model::baseobj::{BaseObject, FromState, Handle};
use saga_model::citationbase::CitationBase;
use saga_model::eventref::EventRef;
use saga_model::genderstats::GenderStats;
use saga_model::json_utils;
use saga_model::notebase::NoteBase;
use saga_model::person::Gender;
use saga_model::person::Person;
use saga_model::primaryobj::BasicPrimaryObject;
use serde_json::{Value, json};

const FIXTURE: &str = include_str!("data/person_oracle.json");

fn fixture() -> Value {
    serde_json::from_str(FIXTURE).expect("fixture")
}

fn from_tuple<T: FromState>(data: &Value) -> T {
    let mut obj = T::default();
    obj.unserialize(data)
        .unwrap_or_else(|e| panic!("unserialize {data}: {e}"));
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

fn str_arg(value: &Value) -> &str {
    value.as_str().unwrap()
}

fn handle_pairs(list: Vec<(String, Handle)>) -> Value {
    Value::Array(list.into_iter().map(|(c, h)| json!([c, h])).collect())
}

fn optional(obj: Option<&EventRef>) -> Value {
    obj.map_or(Value::Null, BaseObject::serialize)
}

#[test]
fn persons_match_gramps() {
    let data = fixture();
    let patterns = strings(&data["patterns"]);
    let classes = strings(&data["classes"]);
    let pool = strings(&data["pool"]);
    let notes = strings(&data["notes"]);
    for rec in data["objects"].as_array().unwrap() {
        let ser = &rec["serialized"];
        let person: Person = from_tuple(ser);
        assert_eq!(&person.serialize(), ser, "serialize");

        let dict = &rec["dict"];
        assert_eq!(
            json_utils::object_to_dict(&person).to_string(),
            dict.to_string(),
            "object_to_dict of {ser}"
        );
        let mut from_state = Person::default();
        from_state.set_object_state(dict).expect("set_object_state");
        assert_eq!(&from_state.serialize(), ser, "set_object_state of {dict}");
        let from_data = json_utils::data_to_object(dict).expect("data_to_object");
        assert_eq!(&from_data.serialize(), ser, "data_to_object of {dict}");
        let from_string =
            json_utils::string_to_object(&json_utils::object_to_string(&person)).expect("string");
        assert_eq!(&from_string.serialize(), ser, "string_to_object of {dict}");

        // Gramps lists a missing Gramps ID as None; Saga as "", which `matches_string` skips alike.
        let text: Vec<String> = rec["text"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t.as_str().unwrap_or("").to_owned())
            .collect();
        assert_eq!(person.get_text_data_list(), text, "text of {ser}");
        assert_eq!(
            handle_pairs(person.get_referenced_handles()),
            rec["referenced"],
            "referenced of {ser}"
        );
        assert_eq!(
            handle_pairs(person.get_referenced_handles_recursively()),
            rec["recursive"],
            "recursive of {ser}"
        );
        for (pattern, expected) in patterns.iter().zip(rec["matches"].as_array().unwrap()) {
            assert_eq!(
                json!([
                    person.matches_string(pattern, false),
                    person.matches_string(pattern, true)
                ]),
                *expected,
                "matches_string({pattern:?}) of {ser}"
            );
        }
        for (cls, expected) in classes.iter().zip(rec["has_reference"].as_array().unwrap()) {
            let got: Vec<bool> = pool
                .iter()
                .map(|h| person.has_handle_reference(cls, h))
                .collect();
            assert_eq!(
                json!(got),
                *expected,
                "has_handle_reference({cls}) of {ser}"
            );
        }
        let has_citation: Vec<bool> = notes
            .iter()
            .map(|h| person.has_citation_reference(h))
            .collect();
        assert_eq!(json!(has_citation), rec["has_citation"], "{ser}");
        let has_note: Vec<bool> = notes.iter().map(|h| person.has_note_reference(h)).collect();
        assert_eq!(json!(has_note), rec["has_note"], "{ser}");
        assert_eq!(json!(person.get_nick_name()), rec["nick_name"], "{ser}");
        assert_eq!(optional(person.get_birth_ref()), rec["birth_ref"], "{ser}");
        assert_eq!(optional(person.get_death_ref()), rec["death_ref"], "{ser}");
        assert_eq!(
            json!(person.get_main_parents_family_handle()),
            rec["main_parents"],
            "{ser}"
        );

        for m in rec["mutations"].as_array().unwrap() {
            check_mutation(&person, m);
        }
    }
}

fn check_mutation(person: &Person, m: &Value) {
    let mut work = person.clone();
    let op = m["op"].as_str().unwrap();
    let args = m["args"].as_array().unwrap();
    let mut ret = Value::Null;
    match op {
        "remove" => work.remove_handle_references(str_arg(&args[0]), &strings(&args[1])),
        "replace" => {
            work.replace_handle_reference(str_arg(&args[0]), str_arg(&args[1]), str_arg(&args[2]));
        }
        "birth" | "death" => {
            let event_ref = (!args[0].is_null()).then(|| from_tuple::<EventRef>(&args[0]));
            if op == "birth" {
                work.set_birth_ref(event_ref);
            } else {
                work.set_death_ref(event_ref);
            }
        }
        "set_preferred_family_handle" => {
            ret = json!(work.set_preferred_family_handle(str_arg(&args[0])));
        }
        "set_main_parent_family_handle" => {
            ret = json!(work.set_main_parent_family_handle(str_arg(&args[0])));
        }
        "remove_family_handle" => ret = json!(work.remove_family_handle(str_arg(&args[0]))),
        "remove_parent_family_handle" => {
            ret = json!(work.remove_parent_family_handle(str_arg(&args[0])));
        }
        "add_family_handle" => work.add_family_handle(str_arg(&args[0]).to_owned()),
        "add_parent_family_handle" => {
            work.add_parent_family_handle(str_arg(&args[0]).to_owned());
        }
        "gender" => {
            // `Person.set_gender` raises `ValueError` for a code that is none of the four: here the code has no `Gender`.
            let gender = Gender::try_from(args[0].as_i64().unwrap());
            ret = json!(gender.map(|gender| work.set_gender(gender)).is_ok());
        }
        "replace_citation_references" => {
            work.replace_citation_references(str_arg(&args[0]), str_arg(&args[1]));
        }
        "remove_citation_references" => work.remove_citation_references(&strings(&args[0])),
        "replace_note_references" => {
            work.replace_note_references(str_arg(&args[0]), str_arg(&args[1]));
        }
        "remove_note_references" => work.remove_note_references(&strings(&args[0])),
        other => panic!("unknown mutation {other}"),
    }
    let mut expected = m["result"].clone();
    if op == "remove" && args[0] == "Place" {
        // Gramps sets the place of the ordinance to None; `LdsOrd.place` is a string, so Saga sets "". See `port/notes.md`, M2.
        for ordinance in expected[14].as_array_mut().unwrap() {
            if ordinance[4].is_null() {
                ordinance[4] = json!("");
            }
        }
    }
    assert_eq!(ret, m["ret"], "{op}{args:?} on {}", person.serialize());
    assert_eq!(
        work.serialize(),
        expected,
        "{op}{args:?} on {}",
        person.serialize()
    );
}

#[test]
fn merges_match_gramps() {
    let data = fixture();
    for rec in data["merges"].as_array().unwrap() {
        let a: Person = from_tuple(&rec["a"]);
        let b: Person = from_tuple(&rec["b"]);
        let run = |f: &dyn Fn(&mut Person, &Person)| {
            let mut work = a.clone();
            f(&mut work, &b);
            work.serialize()
        };
        let what = format!("{} with {}", rec["a"], rec["b"]);
        assert_eq!(run(&|w, b| w.merge(b)), rec["merge"], "merge of {what}");
        assert_eq!(
            run(&|w, b| w.merge_alternate_names(b)),
            rec["_merge_alternate_names"],
            "_merge_alternate_names of {what}"
        );
        assert_eq!(
            run(&|w, b| w.merge_event_ref_list(b)),
            rec["_merge_event_ref_list"],
            "_merge_event_ref_list of {what}"
        );
        assert_eq!(
            run(&|w, b| w.merge_person_ref_list(b)),
            rec["_merge_person_ref_list"],
            "_merge_person_ref_list of {what}"
        );
    }
}

#[test]
fn genderstats_count_person_matches_gramps() {
    let data = fixture();
    for steps in data["gender_stats"].as_array().unwrap() {
        let mut stats = GenderStats::new(None);
        for step in steps.as_array().unwrap() {
            let person: Option<Person> =
                (!step["person"].is_null()).then(|| from_tuple(&step["person"]));
            if step["undo"].as_bool().unwrap() {
                stats.uncount_person(person.as_ref());
            } else {
                stats.count_person(person.as_ref(), false);
            }
            let got: Vec<Value> = stats
                .save_stats()
                .iter()
                .map(|(k, (m, f, u))| json!([k, [m, f, u]]))
                .collect();
            assert_eq!(Value::Array(got), step["stats"], "{step}");
        }
    }
}

#[test]
fn schema_matches_gramps() {
    let data = fixture();
    assert_eq!(Person::get_schema().to_string(), data["schema"].to_string());
}

/// A deviation from Gramps, recorded in `port/notes.md`: the gender is one of four values, and a stored code that is none of them is read as unknown instead of being kept.
#[test]
fn a_gender_is_one_of_four_values() {
    for code in 0..4 {
        assert_eq!(Gender::try_from(code).unwrap().code(), code);
        assert_eq!(Gender::of_stored(code).code(), code);
    }
    for code in [-1, 4, 99] {
        assert!(Gender::try_from(code).is_err(), "{code}");
        assert_eq!(Gender::of_stored(code), Gender::Unknown, "{code}");
    }
    assert_eq!(Gender::default(), Gender::Unknown);
    assert_eq!(Person::default().get_gender(), Gender::Unknown);
}
