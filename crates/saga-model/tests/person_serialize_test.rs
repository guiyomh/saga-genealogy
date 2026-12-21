//! Port of the `Person` part of gramps/gen/lib/test/serialize_test.py (`PersonCheck`) and gramps/gen/lib/test/schema_test.py (`PersonTest`) that needs no database.
//!
//! The `DatabaseCheck` cases of `serialize_test.py` and the cases of `schema_test.py` run on the persons of `example.gramps`, which need the XML import of milestone M3; here `PersonTest` runs on the random persons of `port/tools/oracle/person_fixture.py` instead. `json_utils.object_to_data` returns a `DataDict` whose `_object` cache makes `data_to_object` give back the same object (`id` equality): Saga has no such cache, so only the serialization is compared.

mod common;

mod serialize_test {
    mod person_check {
        use saga_model::baseobj::BaseObject;
        use saga_model::json_utils;
        use saga_model::person::Person;

        /// `BaseCheck.test_data_to_object`.
        #[test]
        fn test_data_to_object() {
            let object = Person::new();
            let data = json_utils::object_to_dict(&object);
            assert!(data["handle"].is_null());
            let obj = json_utils::data_to_object(&data).expect("data_to_object");
            assert_eq!(object.serialize(), obj.serialize());
        }
    }
}

mod schema_test {

    mod person_test {
        use saga_model::baseobj::{BaseObject, FromState};
        use saga_model::json_utils;
        use saga_model::person::Person;
        use serde_json::{Value, json};

        use crate::common::schema::violations;

        const FIXTURE: &str = include_str!("data/person_oracle.json");

        /// `BaseTest._schema_test` on every random person. Gramps runs it on the persons of a database, whose handles, Gramps IDs and reference handles are always set; the random persons also hold `None` there, which the schema refuses (it allows only strings), so those are the only violations allowed.
        #[test]
        fn test_schema_person() {
            let data: Value = serde_json::from_str(FIXTURE).expect("fixture");
            let schema = Person::get_schema();
            let mut checked = 0;
            for rec in data["objects"].as_array().unwrap() {
                let mut person = Person::default();
                person.unserialize(&rec["serialized"]).expect("unserialize");
                let instance = json_utils::object_to_dict(&person);
                let mut errors = Vec::new();
                violations(&instance, &schema, "", &mut errors);
                for (path, reason) in &errors {
                    let key = path.rsplit('/').next().unwrap();
                    assert!(
                        ["handle", "gramps_id", "ref", "famc"].contains(&key)
                            && reason.starts_with("null "),
                        "{path}: {reason} in {}",
                        person.serialize()
                    );
                }
                checked += usize::from(errors.is_empty());
            }
            assert!(checked > 10, "only {checked} persons without None");
        }

        /// The checker refuses what the schema refuses.
        #[test]
        fn test_schema_violations_found() {
            let schema = Person::get_schema();
            let mut person = Person::new();
            person.handle = Some("x".repeat(51));
            person.gramps_id = Some("I0001".to_owned());
            let mut instance = person.get_object_state();
            instance["gender"] = json!(4);
            instance["_class"] = json!("Family");
            instance["primary_name"]["first_name"] = json!(3);
            let mut errors = Vec::new();
            violations(&instance, &schema, "", &mut errors);
            let paths: Vec<&str> = errors.iter().map(|(p, _)| p.as_str()).collect();
            assert_eq!(
                paths,
                ["/_class", "/handle", "/gender", "/primary_name/first_name"]
            );
        }
    }
}
