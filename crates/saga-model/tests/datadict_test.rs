//! Port of gramps/gen/lib/test/datadict_test.py, the cases that apply to Saga.
//!
//! `DataDict` and `DataList`, Python attribute access to raw data with an `_object` cache, are not ported (`port/notes.md`, M5): Saga's raw data is a `serde_json::Value`. The cases that check what the data holds are ported on it; those that check Python's identity of the cached object (`test_person`, `test_family`) or the behaviour of a Python list subclass (`DataListTest` but `test_data`) have no counterpart.

use saga_model::family::Family;
use saga_model::json_utils::object_to_data;
use saga_model::person::Person;
use serde_json::json;

/// `DataDictTest.test_person_to_data`: the data holds no cached object.
#[test]
fn test_person_to_data() {
    let p = Person::default();
    let d = object_to_data(&p);
    assert!(d.get("_object").is_none());
}

/// `DataDictTest.test_family_to_data`.
#[test]
fn test_family_to_data() {
    let p = Family::default();
    let d = object_to_data(&p);
    assert!(d.get("_object").is_none());
}

/// `DataListTest.test_data`: a list of data holds the data, whose attributes read as the object's.
#[test]
fn test_data() {
    let p = Person::default();
    let p_data = object_to_data(&p);
    let dl = json!([p_data.clone()]);
    assert!(dl[0].is_object());
    assert_eq!(dl[0], p_data);
    assert_eq!(dl[0]["gender"], json!(2));
}
