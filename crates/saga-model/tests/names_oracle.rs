//! Compares `Surname`, `SurnameBase`, `Name`, `LdsOrd`, `LdsOrdBase`, `PersonRef`, `ChildRef` and `GenderStats` with gramps/gen/lib on what `port/tools/oracle/names_fixture.py` recorded: random objects (serialization, state, text data, referenced handles, `matches_string`, the methods of each class), pairs (`is_equivalent`, `merge` both ways), the list merges of the mixins, `GenderStats` sequences and the schemas.
//!
//! States and schemas are compared as JSON text, so that the order of the keys counts.

use saga_model::baseobj::{BaseObject, Equivalence, FromState};
use saga_model::childref::ChildRef;
use saga_model::genderstats::{GenderStats, get_key_from_name};
use saga_model::json_utils;
use saga_model::ldsord::LdsOrd;
use saga_model::ldsordbase::LdsOrdBase;
use saga_model::name::Name;
use saga_model::person::Gender;
use saga_model::personref::PersonRef;
use saga_model::secondaryobj::SecondaryObject;
use saga_model::surname::Surname;
use saga_model::surnamebase::SurnameBase;
use serde_json::{Value, json};

const FIXTURE: &str = include_str!("data/names_oracle.json");

fn fixture() -> Value {
    serde_json::from_str(FIXTURE).expect("fixture")
}

fn from_tuple<T: FromState>(data: &Value) -> T {
    let mut obj = T::default();
    obj.unserialize(data)
        .unwrap_or_else(|e| panic!("unserialize {data}: {e}"));
    obj
}

fn handles_value(obj: &dyn BaseObject) -> Value {
    Value::Array(
        obj.get_referenced_handles_recursively()
            .into_iter()
            .map(|(c, h)| json!([c, h]))
            .collect(),
    )
}

/// What every class is checked for: round trips, state, text data, handles, `matches_string`.
fn check_common<T: FromState + BaseObject>(rec: &Value) -> T {
    let ser = &rec["serialize"];
    let obj: T = from_tuple(ser);
    assert_eq!(&obj.serialize(), ser, "serialize");
    let dict = &rec["dict"];
    assert_eq!(
        json_utils::object_to_dict(&obj).to_string(),
        dict.to_string(),
        "object_to_dict of {ser}"
    );
    let mut from_state = T::default();
    from_state.set_object_state(dict).expect("set_object_state");
    assert_eq!(&from_state.serialize(), ser, "set_object_state of {dict}");
    let from_data = json_utils::data_to_object(dict).expect("data_to_object");
    assert_eq!(&from_data.serialize(), ser, "data_to_object of {dict}");
    let text: Vec<String> = serde_json::from_value(rec["text"].clone()).unwrap();
    assert_eq!(obj.get_text_data_list(), text, "text data of {ser}");
    assert_eq!(handles_value(&obj), rec["handles"], "handles of {ser}");
    for m in rec["matches"].as_array().unwrap() {
        let pattern = m[0].as_str().unwrap();
        assert_eq!(
            json!([
                pattern,
                obj.matches_string(pattern, false),
                obj.matches_string(pattern, true)
            ]),
            *m,
            "matches_string of {ser}"
        );
    }
    obj
}

fn check_name(name: Name, extras: &Value) {
    let ser = name.serialize();
    let s = |v: String| Value::String(v);
    assert_eq!(json!(name.is_empty()), extras["is_empty"], "{ser}");
    assert_eq!(s(name.get_name()), extras["get_name"], "{ser}");
    assert_eq!(s(name.get_upper_name()), extras["get_upper_name"], "{ser}");
    assert_eq!(
        s(name.get_regular_name()),
        extras["get_regular_name"],
        "{ser}"
    );
    assert_eq!(
        s(name.get_gedcom_name()),
        extras["get_gedcom_name"],
        "{ser}"
    );
    let parts = name.get_gedcom_parts();
    assert_eq!(
        json!({
            "given": parts.given,
            "surname": parts.surname,
            "suffix": parts.suffix,
            "title": parts.title,
            "surnamelist": parts.surnamelist,
            "prefixes": parts.prefixes,
            "connectors": parts.connectors,
            "nick": parts.nick,
            "famnick": parts.famnick,
        })
        .to_string(),
        extras["get_gedcom_parts"].to_string(),
        "{ser}"
    );
    assert_eq!(s(name.get_surname()), extras["get_surname"], "{ser}");
    assert_eq!(
        s(name.get_upper_surname()),
        extras["get_upper_surname"],
        "{ser}"
    );
    assert_eq!(json!(name.get_surnames()), extras["get_surnames"], "{ser}");
    assert_eq!(json!(name.get_prefixes()), extras["get_prefixes"], "{ser}");
    assert_eq!(
        json!(name.get_connectors()),
        extras["get_connectors"],
        "{ser}"
    );
    let mut c = name.clone();
    assert_eq!(s(c.get_group_name()), extras["get_group_name"], "{ser}");
    assert_eq!(s(c.get_primary()), extras["get_primary"], "{ser}");
    assert_eq!(c.serialize(), extras["after_get_primary"], "{ser}");
    let mut c = name.clone();
    assert_eq!(
        c.get_primary_surname().serialize(),
        extras["get_primary_surname"],
        "{ser}"
    );
    for nr in [0, 1, 2, 5] {
        let mut c = name.clone();
        c.set_primary_surname(nr);
        assert_eq!(
            c.serialize(),
            extras[format!("set_primary_surname_{nr}")],
            "{ser}"
        );
    }
}

fn check_ldsord(o: LdsOrd, extras: &Value) {
    let ser = o.serialize();
    assert_eq!(json!(o.is_empty()), extras["is_empty"], "{ser}");
    assert_eq!(json!(o.type2xml()), extras["type2xml"], "{ser}");
    assert_eq!(json!(o.type2str()), extras["type2str"], "{ser}");
    assert_eq!(json!(o.status2xml()), extras["status2xml"], "{ser}");
    assert_eq!(json!(o.status2str()), extras["status2str"], "{ser}");
}

#[test]
fn objects_match_gramps() {
    let data = fixture();
    let objects = data["objects"].as_array().unwrap();
    assert_eq!(objects.len(), 606);
    for rec in objects {
        let extras = &rec["extras"];
        match rec["class"].as_str().unwrap() {
            "Surname" => {
                let s: Surname = check_common(rec);
                assert_eq!(json!(s.is_empty()), extras["is_empty"]);
            }
            "Name" => check_name(check_common(rec), extras),
            "LdsOrd" => check_ldsord(check_common(rec), extras),
            "PersonRef" => {
                check_common::<PersonRef>(rec);
            }
            "ChildRef" => {
                check_common::<ChildRef>(rec);
            }
            other => panic!("unknown class {other}"),
        }
    }
}

fn check_pair<T: FromState + BaseObject + SecondaryObject + Clone>(
    pair: &Value,
    merge: fn(&mut T, &T),
) {
    let a: T = from_tuple(&pair["a"]);
    let b: T = from_tuple(&pair["b"]);
    let code = match a.is_equivalent(&b) {
        Equivalence::Different => 0,
        Equivalence::Equal => 1,
        Equivalence::Identical => 2,
    };
    assert_eq!(json!(code), pair["equivalent"], "is_equivalent of {pair}");
    let mut ab = a.clone();
    merge(&mut ab, &b);
    assert_eq!(ab.serialize(), pair["a_merge_b"], "a.merge(b) of {pair}");
    let mut ba = b.clone();
    merge(&mut ba, &a);
    assert_eq!(ba.serialize(), pair["b_merge_a"], "b.merge(a) of {pair}");
}

#[test]
fn pairs_match_gramps() {
    let data = fixture();
    for pair in data["pairs"].as_array().unwrap() {
        match pair["class"].as_str().unwrap() {
            "Surname" => check_pair::<Surname>(pair, Surname::merge),
            "Name" => check_pair::<Name>(pair, Name::merge),
            "LdsOrd" => check_pair::<LdsOrd>(pair, LdsOrd::merge),
            "PersonRef" => check_pair::<PersonRef>(pair, PersonRef::merge),
            "ChildRef" => check_pair::<ChildRef>(pair, ChildRef::merge),
            other => panic!("unknown class {other}"),
        }
    }
}

#[derive(Default)]
struct SurnameHolder {
    surnames: Vec<Surname>,
}

impl SurnameBase for SurnameHolder {
    fn surname_list(&self) -> &Vec<Surname> {
        &self.surnames
    }
    fn surname_list_mut(&mut self) -> &mut Vec<Surname> {
        &mut self.surnames
    }
}

#[derive(Default)]
struct LdsOrdHolder {
    ords: Vec<LdsOrd>,
}

impl LdsOrdBase for LdsOrdHolder {
    fn lds_ord_list(&self) -> &Vec<LdsOrd> {
        &self.ords
    }
    fn lds_ord_list_mut(&mut self) -> &mut Vec<LdsOrd> {
        &mut self.ords
    }
}

#[test]
fn mixin_merges_match_gramps() {
    let data = fixture();
    for case in data["mixins"].as_array().unwrap() {
        if case["kind"] == "surname" {
            let mut mine = SurnameHolder::default();
            mine.unserialize_surname_list(&case["mine"]).unwrap();
            let mut theirs = SurnameHolder::default();
            theirs.unserialize_surname_list(&case["theirs"]).unwrap();
            assert_eq!(mine.serialize_surname_list(), case["mine"]);
            mine.merge_surname_list(&theirs);
            assert_eq!(mine.serialize_surname_list(), case["result"], "{case}");
        } else {
            let mut mine = LdsOrdHolder::default();
            mine.unserialize_lds_ord_list(&case["mine"]).unwrap();
            let mut theirs = LdsOrdHolder::default();
            theirs.unserialize_lds_ord_list(&case["theirs"]).unwrap();
            assert_eq!(mine.serialize_lds_ord_list(), case["mine"]);
            mine.merge_lds_ord_list(&theirs);
            assert_eq!(mine.serialize_lds_ord_list(), case["result"], "{case}");
        }
    }
}

#[test]
fn genderstats_match_gramps() {
    let data = fixture();
    for seq in data["genderstats"].as_array().unwrap() {
        let mut gs = GenderStats::new(None);
        for op in seq["ops"].as_array().unwrap() {
            let name = op[1].as_str().unwrap();
            let counting = op[0] == "count_name";
            let Ok(gender) = Gender::try_from(op[2].as_i64().unwrap()) else {
                // Gramps also counts under the code 7, which is no gender: the name becomes known and no count moves. A `Gender` cannot hold 7, so the test does the same with a count and its undo.
                let key = if counting {
                    get_key_from_name(name)
                } else {
                    name.to_owned()
                };
                if !(counting && key.is_empty()) {
                    gs.set_stats(&key, Gender::Male, false);
                    gs.set_stats(&key, Gender::Male, true);
                }
                continue;
            };
            if counting {
                gs.count_name(name, gender);
            } else {
                gs.set_stats(name, gender, true);
            }
        }
        let stats: Vec<Value> = gs
            .save_stats()
            .iter()
            .map(|(k, (m, f, u))| json!([k, [m, f, u]]))
            .collect();
        assert_eq!(Value::Array(stats), seq["stats"], "{seq}");
        for g in seq["guesses"].as_array().unwrap() {
            let name = g[0].as_str().unwrap();
            let (m, f, u) = gs.name_stats(name);
            assert_eq!(
                json!([name, gs.guess_gender(name).code(), [m, f, u]]),
                *g,
                "{seq}"
            );
        }
    }
}

#[test]
fn schemas_match_gramps() {
    let data = fixture();
    let schemas = &data["schemas"];
    let ours = [
        ("Surname", Surname::get_schema()),
        ("Name", Name::get_schema()),
        ("LdsOrd", LdsOrd::get_schema()),
        ("PersonRef", PersonRef::get_schema()),
        ("ChildRef", ChildRef::get_schema()),
    ];
    for (class, schema) in ours {
        assert_eq!(schema.to_string(), schemas[class].to_string(), "{class}");
    }
}
