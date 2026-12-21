//! Compares the Gramps types of `saga_model` with gramps/gen/lib/grampstype.py and its subclasses, on the table that `port/tools/oracle/grampstype_fixture.py` produced from Gramps 6.0.8.

use saga_model::grampstype::GrampsType;
use saga_model::styledtexttagtype::{StyleKind, StyleValue};
use saga_model::{
    AttributeType, ChildRefType, EventRoleType, EventType, FamilyRelType, MarkerType,
    NameOriginType, NameType, NoteType, PlaceType, RepositoryType, SourceMediaType,
    SrcAttributeType, StyledTextTagType, UrlType,
};
use serde_json::{Value, json};

const FIXTURE: &str = include_str!("data/grampstype_oracle.json");

fn fixture() -> Value {
    serde_json::from_str(FIXTURE).expect("fixture is JSON")
}

fn int(v: &Value) -> i32 {
    i32::try_from(v.as_i64().expect("integer")).expect("i32")
}

fn text(v: &Value) -> &str {
    v.as_str().expect("string")
}

fn pair(v: &Value) -> (i32, &str) {
    (int(&v[0]), text(&v[1]))
}

/// The fields the fixture records for an instance (`state` in the script).
fn state<T: GrampsType>(obj: &T) -> Value {
    let (value, string) = obj.serialize();
    json!({
        "value": obj.value(),
        "string": obj.string(),
        "xml": obj.xml_str(),
        "serialize": [value, string],
        "custom": obj.is_custom(),
        "default": obj.is_default(),
    })
}

fn check_state<T: GrampsType>(what: &str, input: &Value, obj: &T, expected: &Value) {
    assert_eq!(&state(obj), expected, "{} {what} {input}", T::NAME);
}

/// An instance of the class named `class`, from its serialized pair, set into `T` as Gramps `T(other)`.
fn from_named_type<T: GrampsType>(class: &str, data: (i32, &str)) -> T {
    match class {
        "AttributeType" => T::from_type(&AttributeType::unserialize(data)),
        "ChildRefType" => T::from_type(&ChildRefType::unserialize(data)),
        "EventRoleType" => T::from_type(&EventRoleType::unserialize(data)),
        "EventType" => T::from_type(&EventType::unserialize(data)),
        "FamilyRelType" => T::from_type(&FamilyRelType::unserialize(data)),
        "MarkerType" => T::from_type(&MarkerType::unserialize(data)),
        "NameOriginType" => T::from_type(&NameOriginType::unserialize(data)),
        "NameType" => T::from_type(&NameType::unserialize(data)),
        "NoteType" => T::from_type(&NoteType::unserialize(data)),
        "PlaceType" => T::from_type(&PlaceType::unserialize(data)),
        "RepositoryType" => T::from_type(&RepositoryType::unserialize(data)),
        "SrcAttributeType" => T::from_type(&SrcAttributeType::unserialize(data)),
        "SourceMediaType" => T::from_type(&SourceMediaType::unserialize(data)),
        "StyledTextTagType" => T::from_type(&StyledTextTagType::unserialize(data)),
        "UrlType" => T::from_type(&UrlType::unserialize(data)),
        other => panic!("unknown class {other}"),
    }
}

fn check_type<T: GrampsType>(record: &Value) {
    let name = T::NAME;
    assert_eq!(text(&record["class"]), name);
    assert_eq!(int(&record["custom"]), T::CUSTOM, "{name} _CUSTOM");
    assert_eq!(int(&record["default"]), T::DEFAULT, "{name} _DEFAULT");
    let blacklist: Vec<i32> = match &record["blacklist"] {
        Value::Null => Vec::new(),
        list => list.as_array().unwrap().iter().map(int).collect(),
    };
    assert_eq!(blacklist, T::BLACKLIST, "{name} _BLACKLIST");
    let datamap: Vec<Value> = T::DATAMAP
        .iter()
        .map(|row| json!([row.value, row.translated(), row.xml]))
        .collect();
    assert_eq!(&Value::from(datamap), &record["datamap"], "{name} _DATAMAP");
    check_state("new", &Value::Null, &T::new(), &record["new"]);

    let i2s: Vec<Value> = T::i2s_map()
        .into_iter()
        .map(|(k, v)| json!([k, v]))
        .collect();
    assert_eq!(&Value::from(i2s), &record["i2s"], "{name} _I2SMAP");
    let s2i: Vec<Value> = T::s2i_map()
        .into_iter()
        .map(|(k, v)| json!([k, v]))
        .collect();
    assert_eq!(&Value::from(s2i), &record["s2i"], "{name} _S2IMAP");
    let i2e: Vec<Value> = T::i2e_map()
        .into_iter()
        .map(|(k, v)| json!([k, v]))
        .collect();
    assert_eq!(&Value::from(i2e), &record["i2e"], "{name} _I2EMAP");
    let e2i: Vec<Value> = T::e2i_map()
        .into_iter()
        .map(|(k, v)| json!([k, v]))
        .collect();
    assert_eq!(&Value::from(e2i), &record["e2i"], "{name} _E2IMAP");
    assert_eq!(
        json!(T::get_standard_names()),
        record["standard_names"],
        "{name}"
    );
    assert_eq!(
        json!(T::get_standard_xml()),
        record["standard_xml"],
        "{name}"
    );
    let menu: Vec<Value> = T::get_menu()
        .into_iter()
        .map(|(l, c)| json!([l, c]))
        .collect();
    assert_eq!(&Value::from(menu), &record["menu"], "{name} get_menu");
    let menu_xml: Vec<Value> = T::get_menu_standard_xml()
        .iter()
        .map(|(l, c)| json!([l, c]))
        .collect();
    assert_eq!(
        &Value::from(menu_xml),
        &record["menu_standard_xml"],
        "{name}"
    );

    for case in record["from_int"].as_array().unwrap() {
        check_state(
            "set(int)",
            &case[0],
            &T::from_value(int(&case[0])),
            &case[1],
        );
    }
    for case in record["from_str"].as_array().unwrap() {
        check_state(
            "set(str)",
            &case[0],
            &T::from_string(text(&case[0])),
            &case[1],
        );
    }
    for case in record["from_xml_str"].as_array().unwrap() {
        check_state(
            "set_from_xml_str",
            &case[0],
            &T::from_xml_str(text(&case[0])),
            &case[1],
        );
    }
    for case in record["from_tuple"].as_array().unwrap() {
        let tuple = case[0].as_array().unwrap();
        let input = match tuple.as_slice() {
            [] => None,
            [code] => Some((int(code), None)),
            [code, string] => Some((int(code), Some(text(string)))),
            _ => panic!("tuple {tuple:?}"),
        };
        check_state("set(tuple)", &case[0], &T::from_tuple(input), &case[1]);
    }
    for case in record["unserialize"].as_array().unwrap() {
        check_state(
            "unserialize",
            &case[0],
            &T::unserialize(pair(&case[0])),
            &case[1],
        );
    }
    for case in record["object_state"].as_array().unwrap() {
        let input = json!({"value": case[0], "string": "State text"});
        let obj = T::from_object_state(&input).expect("state");
        check_state("set_object_state", &case[0], &obj, &case[1]["state"]);
        let mut got = obj.get_object_state();
        // Gramps names the subclass; the fixture holds Gramps class names, as `NAME`.
        assert_eq!(got["_class"], case[1]["get"]["_class"]);
        got["_class"] = case[1]["get"]["_class"].clone();
        assert_eq!(got, case[1]["get"], "{name} get_object_state");
    }
    for case in record["from_type"].as_array().unwrap() {
        let obj: T = from_named_type(text(&case[0]), pair(&case[1]));
        check_state(
            &format!("set({})", text(&case[0])),
            &case[1],
            &obj,
            &case[2],
        );
    }
    for row in record["eq"].as_array().unwrap() {
        let left = T::unserialize(pair(&row["left"]));
        for case in row["int"].as_array().unwrap() {
            let expected = case[1].as_bool().unwrap();
            assert_eq!(
                left.eq_int(int(&case[0])),
                expected,
                "{name} {left:?} == {}",
                case[0]
            );
        }
        for case in row["str"].as_array().unwrap() {
            let expected = case[1].as_bool().unwrap();
            assert_eq!(
                left.eq_str(text(&case[0])),
                expected,
                "{name} {left:?} == {}",
                case[0]
            );
        }
        for case in row["tuple"].as_array().unwrap() {
            let expected = case[1].as_bool().unwrap();
            assert_eq!(
                left.eq_tuple(pair(&case[0])),
                expected,
                "{name} {left:?} == {}",
                case[0]
            );
        }
        for case in row["type"].as_array().unwrap() {
            let right = T::unserialize(pair(&case[0]));
            let (eq, ne) = (case[1].as_bool().unwrap(), case[2].as_bool().unwrap());
            assert_eq!(left.eq_type(&right), eq, "{name} {left:?} == {right:?}");
            assert_eq!(
                left == right,
                eq,
                "{name} {left:?} == {right:?} (PartialEq)"
            );
            assert_eq!(left != right, ne, "{name} {left:?} != {right:?}");
        }
    }
}

#[test]
fn grampstype_matches_gramps() {
    let data = fixture();
    let types = data["types"].as_array().unwrap();
    assert_eq!(types.len(), 15);
    for record in types {
        match text(&record["class"]) {
            "AttributeType" => check_type::<AttributeType>(record),
            "ChildRefType" => check_type::<ChildRefType>(record),
            "EventRoleType" => check_type::<EventRoleType>(record),
            "EventType" => check_type::<EventType>(record),
            "FamilyRelType" => check_type::<FamilyRelType>(record),
            "MarkerType" => check_type::<MarkerType>(record),
            "NameOriginType" => check_type::<NameOriginType>(record),
            "NameType" => check_type::<NameType>(record),
            "NoteType" => check_type::<NoteType>(record),
            "PlaceType" => check_type::<PlaceType>(record),
            "RepositoryType" => check_type::<RepositoryType>(record),
            "SrcAttributeType" => check_type::<SrcAttributeType>(record),
            "SourceMediaType" => check_type::<SourceMediaType>(record),
            "StyledTextTagType" => check_type::<StyledTextTagType>(record),
            "UrlType" => check_type::<UrlType>(record),
            other => panic!("unknown class {other}"),
        }
    }
}

#[test]
fn attribute_type2base_matches_gramps() {
    let data = fixture();
    for case in data["extras"]["attribute_type2base"].as_array().unwrap() {
        let obj = if case[0] == "custom" {
            AttributeType::from_string("My own type")
        } else {
            AttributeType::from_value(int(&case[0]))
        };
        let expected = case[1].as_str().map(str::to_owned);
        assert_eq!(obj.type2base(), expected, "type2base {}", case[0]);
    }
}

#[test]
fn event_type_extras_match_gramps() {
    let data = fixture();
    for row in data["extras"]["event"].as_array().unwrap() {
        let obj = EventType::unserialize(pair(&row["value"]));
        let predicates = [
            obj.is_birth(),
            obj.is_baptism(),
            obj.is_death(),
            obj.is_burial(),
            obj.is_birth_fallback(),
            obj.is_death_fallback(),
            obj.is_marriage(),
            obj.is_marriage_fallback(),
            obj.is_divorce(),
            obj.is_divorce_fallback(),
            obj.is_relationship_event(),
        ];
        assert_eq!(json!(predicates), row["predicates"], "{obj:?}");
        assert_eq!(
            obj.get_abbreviation(),
            text(&row["abbreviation"]),
            "{obj:?}"
        );
        for case in row["is_type"].as_array().unwrap() {
            let expected = case[1].as_bool().unwrap();
            assert_eq!(
                obj.is_type(text(&case[0])),
                expected,
                "{obj:?} is_type {}",
                case[0]
            );
        }
    }
}

#[test]
fn event_role_type_extras_match_gramps() {
    let data = fixture();
    for row in data["extras"]["event_role"].as_array().unwrap() {
        let obj = EventRoleType::unserialize(pair(&row[0]));
        assert_eq!(obj.is_primary(), row[1].as_bool().unwrap(), "{obj:?}");
        assert_eq!(obj.is_family(), row[2].as_bool().unwrap(), "{obj:?}");
    }
}

#[test]
fn note_type_ignore_list_matches_gramps() {
    let data = fixture();
    for case in data["extras"]["note_ignore_list"].as_array().unwrap() {
        let exception: Vec<i32> = match &case[0] {
            Value::Null => Vec::new(),
            list => list.as_array().unwrap().iter().map(int).collect(),
        };
        assert_eq!(
            json!(NoteType::get_ignore_list(&exception)),
            case[1],
            "{}",
            case[0]
        );
    }
}

#[test]
fn styled_text_tag_type_styles_match_gramps() {
    let data = fixture();
    let kinds: Vec<Value> = StyledTextTagType::STYLE_TYPE
        .iter()
        .map(|(code, kind)| {
            let name = match kind {
                StyleKind::Bool => "bool",
                StyleKind::Str => "str",
                StyleKind::Int => "int",
            };
            json!([code, name])
        })
        .collect();
    assert_eq!(Value::from(kinds), data["extras"]["style_type"]);
    let defaults: Vec<Value> = StyledTextTagType::style_default()
        .into_iter()
        .map(|(code, value)| match value {
            StyleValue::Bool(b) => json!([code, b]),
            StyleValue::Str(s) => json!([code, s]),
            StyleValue::Int(i) => json!([code, i]),
        })
        .collect();
    assert_eq!(Value::from(defaults), data["extras"]["style_default"]);
}
