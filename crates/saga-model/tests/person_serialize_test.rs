//! Port of the `Person` part of gramps/gen/lib/test/serialize_test.py (`PersonCheck`) and gramps/gen/lib/test/schema_test.py (`PersonTest`) that needs no database.
//!
//! The `DatabaseCheck` cases of `serialize_test.py` and the cases of `schema_test.py` run on the persons of `example.gramps`, which need the XML import of milestone M3; here `PersonTest` runs on the random persons of `port/tools/oracle/person_fixture.py` instead. `json_utils.object_to_data` returns a `DataDict` whose `_object` cache makes `data_to_object` give back the same object (`id` equality): Saga has no such cache, so only the serialization is compared.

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
    use serde_json::Value;

    /// The JSON Schema keywords the Gramps schemas use (`type`, `enum`, `properties`, `items`, `maxLength`, `minimum`, `maximum`, `minItems`, `maxItems`, `oneOf`), checked as `jsonschema.validate` does; `title` and `format` (not asserted by default) are annotations. Returns the path and the reason of each violation.
    pub fn violations(
        instance: &Value,
        schema: &Value,
        path: &str,
        out: &mut Vec<(String, String)>,
    ) {
        let Some(schema) = schema.as_object() else {
            return;
        };
        for key in schema.keys() {
            assert!(
                [
                    "type",
                    "enum",
                    "properties",
                    "items",
                    "maxLength",
                    "minimum",
                    "maximum",
                    "minItems",
                    "maxItems",
                    "oneOf",
                    "title",
                    "format"
                ]
                .contains(&key.as_str()),
                "keyword {key} not checked"
            );
        }
        if let Some(t) = schema.get("type") {
            let types: Vec<&str> = match t {
                Value::Array(list) => list.iter().filter_map(Value::as_str).collect(),
                Value::String(s) => vec![s.as_str()],
                _ => Vec::new(),
            };
            if !types.iter().any(|t| has_type(instance, t)) {
                out.push((
                    path.to_owned(),
                    format!("{instance} is not of type {types:?}"),
                ));
                return;
            }
        }
        if let Some(Value::Array(values)) = schema.get("enum") {
            if !values.contains(instance) {
                out.push((path.to_owned(), format!("{instance} not in {values:?}")));
            }
        }
        if let (Some(Value::Object(props)), Value::Object(obj)) =
            (schema.get("properties"), instance)
        {
            for (key, sub) in props {
                if let Some(value) = obj.get(key) {
                    violations(value, sub, &format!("{path}/{key}"), out);
                }
            }
        }
        if let (Some(items), Value::Array(list)) = (schema.get("items"), instance) {
            for (i, item) in list.iter().enumerate() {
                violations(item, items, &format!("{path}/{i}"), out);
            }
        }
        if let (Some(max), Value::String(s)) =
            (schema.get("maxLength").and_then(Value::as_u64), instance)
        {
            if s.chars().count() as u64 > max {
                out.push((path.to_owned(), format!("{s:?} is longer than {max}")));
            }
        }
        if let Some(n) = instance.as_f64().filter(|_| instance.is_number()) {
            if schema
                .get("minimum")
                .and_then(Value::as_f64)
                .is_some_and(|m| n < m)
            {
                out.push((path.to_owned(), format!("{n} is below the minimum")));
            }
            if schema
                .get("maximum")
                .and_then(Value::as_f64)
                .is_some_and(|m| n > m)
            {
                out.push((path.to_owned(), format!("{n} is above the maximum")));
            }
        }
        if let Value::Array(list) = instance {
            let len = list.len() as u64;
            if schema
                .get("minItems")
                .and_then(Value::as_u64)
                .is_some_and(|m| len < m)
                || schema
                    .get("maxItems")
                    .and_then(Value::as_u64)
                    .is_some_and(|m| len > m)
            {
                out.push((path.to_owned(), format!("{len} items")));
            }
        }
        if let Some(Value::Array(choices)) = schema.get("oneOf") {
            let valid = choices
                .iter()
                .filter(|choice| {
                    let mut errors = Vec::new();
                    violations(instance, choice, path, &mut errors);
                    errors.is_empty()
                })
                .count();
            if valid != 1 {
                out.push((
                    path.to_owned(),
                    format!("{instance} matches {valid} of oneOf"),
                ));
            }
        }
    }

    fn has_type(instance: &Value, t: &str) -> bool {
        match t {
            "null" => instance.is_null(),
            "boolean" => instance.is_boolean(),
            "string" => instance.is_string(),
            "integer" => instance.is_i64() || instance.is_u64(),
            "number" => instance.is_number(),
            "array" => instance.is_array(),
            "object" => instance.is_object(),
            _ => panic!("type {t}"),
        }
    }

    mod person_test {
        use saga_model::baseobj::{BaseObject, FromState};
        use saga_model::json_utils;
        use saga_model::person::Person;
        use serde_json::{Value, json};

        use super::violations;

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
