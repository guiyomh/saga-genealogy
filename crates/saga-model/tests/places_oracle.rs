//! Compares `Location`, `Url`, `Address`, `PlaceName`, `PlaceRef`, `Researcher`, `UrlBase` and `AddressBase` with gramps/gen/lib on the objects that `port/tools/oracle/places_fixture.py` recorded: serialization, state, text, handles, `matches_string`, the classes' own methods, `is_equivalent` and `merge` on pairs, the list merges of the mixins, and the schemas. Strict: a missing or extra key is a difference.

use saga_model::baseobj::{BaseObject, Equivalence, FromState};
use saga_model::json_utils;
use saga_model::locationbase::LocationBase;
use saga_model::secondaryobj::SecondaryObject;
use saga_model::{Address, AddressBase, Location, PlaceName, PlaceRef, Researcher, Url, UrlBase};
use serde_json::{Value, json};

const FIXTURE: &str = include_str!("data/places_oracle.json");

fn fixture() -> Value {
    serde_json::from_str(FIXTURE).expect("fixture is JSON")
}

/// An object from its serialized tuple, which must serialize back to it.
fn load<T: FromState + BaseObject>(data: &Value) -> T {
    let mut obj = T::default();
    obj.unserialize(data)
        .unwrap_or_else(|e| panic!("unserialize {data}: {e}"));
    assert_eq!(&obj.serialize(), data, "unserialize/serialize round trip");
    obj
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .expect("list")
        .iter()
        .map(|s| s.as_str().expect("string").to_owned())
        .collect()
}

fn equivalence(v: &Value) -> Equivalence {
    match v.as_i64() {
        Some(0) => Equivalence::Different,
        Some(1) => Equivalence::Equal,
        Some(2) => Equivalence::Identical,
        _ => panic!("bad equivalence {v}"),
    }
}

/// What every class records.
fn check_common<T: FromState + BaseObject>(rec: &Value, patterns: &[(String, bool)]) -> T {
    let obj: T = load(&rec["serialize"]);
    let what = &rec["serialize"];
    let state = json_utils::object_to_dict(&obj);
    assert_eq!(state, rec["dict"], "state of {what}");
    // serde_json compares maps without order; the order of the keys is checked on the text.
    assert_eq!(
        state.to_string(),
        rec["dict"].to_string(),
        "key order of {what}"
    );
    assert_eq!(
        obj.get_text_data_list(),
        strings(&rec["text"]),
        "text of {what}"
    );

    let mut from_state = T::default();
    from_state
        .set_object_state(&rec["dict"])
        .unwrap_or_else(|e| panic!("set_object_state {}: {e}", rec["dict"]));
    assert_eq!(&from_state.serialize(), what, "set_object_state round trip");
    let from_dict = json_utils::data_to_object(&rec["dict"]).expect("data_to_object");
    assert_eq!(&from_dict.serialize(), what, "data_to_object round trip");
    let text = json_utils::object_to_string(&obj);
    let from_text = json_utils::string_to_object(&text).expect("string_to_object");
    assert_eq!(&from_text.serialize(), what, "string_to_object round trip");

    if let Some(handles) = rec.get("handles") {
        // Gramps lists `("Place", None)` for a `PlaceRef` without a handle; Saga lists nothing (port/notes.md, M2).
        let expected: Vec<(String, String)> = handles
            .as_array()
            .expect("list")
            .iter()
            .filter(|pair| !pair[1].is_null())
            .map(|pair| {
                (
                    pair[0].as_str().expect("class").to_owned(),
                    pair[1].as_str().expect("handle").to_owned(),
                )
            })
            .collect();
        assert_eq!(
            obj.get_referenced_handles_recursively(),
            expected,
            "handles of {what}"
        );
    }
    if let Some(matches) = rec.get("matches") {
        let got: Vec<bool> = patterns
            .iter()
            .map(|(p, c)| obj.matches_string(p, *c))
            .collect();
        assert_eq!(json!(got), *matches, "matches_string of {what}");
    }
    obj
}

fn check_location_base(obj: &dyn LocationBase, rec: &Value) {
    assert_eq!(obj.get_address_lines(), strings(&rec["address_lines"]));
}

#[test]
fn places_match_gramps() {
    let fx = fixture();
    let patterns: Vec<(String, bool)> = fx["patterns"]
        .as_array()
        .expect("patterns")
        .iter()
        .map(|p| {
            (
                p[0].as_str().expect("pattern").to_owned(),
                p[1].as_bool().expect("case"),
            )
        })
        .collect();

    let mut count = 0;
    for rec in fx["objects"].as_array().expect("objects") {
        match rec["class"].as_str().expect("class") {
            "Location" => {
                let obj: Location = check_common(rec, &patterns);
                check_location_base(&obj, rec);
                assert_eq!(json!(obj.is_empty()), rec["is_empty"]);
            }
            "Url" => {
                let obj: Url = check_common(rec, &patterns);
                assert_eq!(
                    json!(obj.get_full_path()),
                    rec["full_path"],
                    "{}",
                    rec["serialize"]
                );
                assert_eq!(
                    json!(obj.parse_path_scheme()),
                    rec["scheme"],
                    "{}",
                    rec["serialize"]
                );
            }
            "Address" => {
                let obj: Address = check_common(rec, &patterns);
                check_location_base(&obj, rec);
            }
            "PlaceName" => {
                let _: PlaceName = check_common(rec, &patterns);
            }
            "PlaceRef" => {
                let _: PlaceRef = check_common(rec, &patterns);
            }
            "Researcher" => {
                let obj: Researcher = check_common(rec, &patterns);
                check_location_base(&obj, rec);
                assert_eq!(json!(obj.is_empty()), rec["is_empty"]);
                assert_eq!(obj.get(), strings(&rec["get"]));
            }
            other => panic!("unknown class {other}"),
        }
        count += 1;
    }
    assert_eq!(count, 1008);
}

fn check_pair<T: FromState + BaseObject + SecondaryObject>(
    pair: &Value,
    merge: Option<fn(&mut T, &T)>,
) {
    let mut a: T = load(&pair["a"]);
    let b: T = load(&pair["b"]);
    assert_eq!(
        a.is_equivalent(&b),
        equivalence(&pair["equivalent"]),
        "is_equivalent of {} and {}",
        pair["a"],
        pair["b"]
    );
    if let Some(merge) = merge {
        merge(&mut a, &b);
        assert_eq!(
            a.serialize(),
            pair["merged"],
            "merge of {} and {}",
            pair["a"],
            pair["b"]
        );
    }
}

#[test]
fn equivalence_and_merge_match_gramps() {
    let fx = fixture();
    for pair in fx["pairs"].as_array().expect("pairs") {
        match pair["class"].as_str().expect("class") {
            "Location" => check_pair::<Location>(pair, Some(Location::merge)),
            "Url" => check_pair::<Url>(pair, Some(Url::merge)),
            "Address" => check_pair::<Address>(pair, Some(Address::merge)),
            "PlaceName" => check_pair::<PlaceName>(pair, None),
            "PlaceRef" => check_pair::<PlaceRef>(pair, None),
            other => panic!("unknown class {other}"),
        }
    }
}

#[derive(Default)]
struct Holder {
    urls: Vec<Url>,
    address_list: Vec<Address>,
}

impl UrlBase for Holder {
    fn urls(&self) -> &Vec<Url> {
        &self.urls
    }
    fn urls_mut(&mut self) -> &mut Vec<Url> {
        &mut self.urls
    }
}

impl AddressBase for Holder {
    fn address_list(&self) -> &Vec<Address> {
        &self.address_list
    }
    fn address_list_mut(&mut self) -> &mut Vec<Address> {
        &mut self.address_list
    }
}

#[test]
fn list_merges_match_gramps() {
    let fx = fixture();
    for case in fx["lists"].as_array().expect("lists") {
        let (mut mine, mut theirs) = (Holder::default(), Holder::default());
        if case["kind"] == "url" {
            mine.unserialize_urls(&case["mine"]).expect("urls");
            theirs.unserialize_urls(&case["theirs"]).expect("urls");
            assert_eq!(mine.serialize_urls(), case["mine"]);
            mine.merge_url_list(&theirs);
            assert_eq!(mine.serialize_urls(), case["merged"], "{case}");
        } else {
            mine.unserialize_addresses(&case["mine"])
                .expect("addresses");
            theirs
                .unserialize_addresses(&case["theirs"])
                .expect("addresses");
            assert_eq!(mine.serialize_addresses(), case["mine"]);
            mine.merge_address_list(&theirs);
            assert_eq!(mine.serialize_addresses(), case["merged"], "{case}");
        }
    }
}

#[test]
fn schemas_match_gramps() {
    let fx = fixture();
    let schemas = &fx["schemas"];
    let ours = json!({
        "Location": Location::get_schema(),
        "Url": Url::get_schema(),
        "Address": Address::get_schema(),
        "PlaceName": PlaceName::get_schema(),
        "PlaceRef": PlaceRef::get_schema(),
    });
    assert_eq!(&ours, schemas);
    // serde_json compares maps without order; the order of the keys is checked on the text.
    assert_eq!(ours.to_string(), schemas.to_string());
}
