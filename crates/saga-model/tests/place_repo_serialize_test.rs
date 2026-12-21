//! Port of the non-database part of gramps/gen/lib/test/serialize_test.py (`PlaceCheck`, `RepositoryCheck`) and gramps/gen/lib/test/schema_test.py (`PlaceTest`, `RepositoryTest`).
//!
//! Gramps checks the schema on the objects of `example/gramps/example.gramps`, read through the XML import, and `DatabaseCheck` round-trips every object of that file: both wait for the XML import of milestone M3. Here the schema check runs on new objects and on the random objects of the oracle fixture (`data/place_repo_oracle.json`). Gramps validates with the `jsonschema` package; the checker of `tests/common` covers the keywords Gramps schemas use and fails on any other.

mod common;

use saga_model::baseobj::{BaseObject, FromState};
use saga_model::json_utils::{data_to_object, object_to_dict};
use saga_model::place::Place;
use saga_model::repo::Repository;
use serde_json::Value;

/// `BaseCheck.test_data_to_object`: the state of a new object has no handle and gives back the same object. Gramps also checks that `data_to_object` returns the very object that `object_to_data` cached (`id`); Saga has no such cache.
fn test_data_to_object<T: FromState + BaseObject>() {
    let object = T::default();
    let data = object_to_dict(&object);
    assert!(data["handle"].is_null());
    let obj = data_to_object(&data).expect("data_to_object");
    assert_eq!(object.serialize(), obj.serialize());
}

mod serialize_test {
    use super::*;

    mod place_check {
        #[test]
        fn test_data_to_object() {
            super::super::test_data_to_object::<super::Place>();
        }
    }

    mod repository_check {
        #[test]
        fn test_data_to_object() {
            super::super::test_data_to_object::<super::Repository>();
        }
    }
}

/// `BaseTest._schema_test`, on the object as the database stores it: Gramps validates objects read from a database, which always have a handle and a Gramps ID, where a new object has `None`, which the schema refuses.
fn schema_test<T: FromState>(obj: &dyn BaseObject) {
    let mut instance = object_to_dict(obj);
    for (key, value) in [("handle", "a1b2c3"), ("gramps_id", "X0001")] {
        if instance[key].is_null() {
            instance[key] = Value::from(value);
        }
    }
    if let Err(e) = common::schema::validate(&T::get_schema(), &instance) {
        panic!("JSON Schema validation error: {e:?}");
    }
}

fn fixture_dicts(class: &str) -> Vec<Value> {
    let fixture: Value =
        serde_json::from_str(include_str!("data/place_repo_oracle.json")).expect("fixture");
    let dicts: Vec<Value> = fixture["cases"][class]
        .as_array()
        .expect("cases")
        .iter()
        .flat_map(|case| [case["dict"].clone(), case["other"].clone()])
        // A reference without a handle (`None`) is refused by the schema, and never stored in a database.
        .filter(|dict| !dict.to_string().contains("\"ref\":null"))
        .collect();
    assert!(dicts.len() >= 100, "{} objects to validate", dicts.len());
    dicts
}

mod schema_test {
    use super::*;

    mod place_test {
        use super::*;

        #[test]
        fn test_schema_new() {
            schema_test::<Place>(&Place::new());
        }

        #[test]
        fn test_schema_random() {
            for dict in fixture_dicts("Place") {
                let obj = data_to_object(&dict).expect("data_to_object");
                schema_test::<Place>(obj.as_ref());
            }
        }

        #[test]
        fn validator_refuses() {
            assert!(
                crate::common::schema::validate(
                    &Place::get_schema(),
                    &object_to_dict(&Place::new())
                )
                .is_err()
            );
            let mut dict = object_to_dict(&Place::new());
            dict["handle"] = Value::from("a1");
            dict["title"] = Value::from(3);
            assert!(crate::common::schema::validate(&Place::get_schema(), &dict).is_err());
        }
    }

    mod repository_test {
        use super::*;

        #[test]
        fn test_schema_new() {
            schema_test::<Repository>(&Repository::new());
        }

        #[test]
        fn test_schema_random() {
            for dict in fixture_dicts("Repository") {
                let obj = data_to_object(&dict).expect("data_to_object");
                schema_test::<Repository>(obj.as_ref());
            }
        }

        #[test]
        fn validator_refuses() {
            let mut dict = object_to_dict(&Repository::new());
            dict["handle"] = Value::from("x".repeat(51));
            assert!(crate::common::schema::validate(&Repository::get_schema(), &dict).is_err());
        }
    }
}
