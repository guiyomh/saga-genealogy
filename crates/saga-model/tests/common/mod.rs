//! A JSON Schema checker for the keywords the Gramps schemas use, shared by the ports of gramps/gen/lib/test/schema_test.py: Gramps validates with the `jsonschema` package, which has no counterpart installed here.

#![allow(dead_code)]

use serde_json::Value;

pub(crate) mod schema {
    use serde_json::Value;

    /// The JSON Schema keywords the Gramps schemas use (`type`, `enum`, `properties`, `items`, `maxLength`, `minimum`, `maximum`, `minItems`, `maxItems`, `oneOf`), checked as `jsonschema.validate` does; `title` and `format` (not asserted by default) are annotations. Returns the path and the reason of each violation.
    pub(crate) fn violations(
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

    /// `jsonschema.validate` as a result: `Ok` when `instance` is valid against `schema`, the violations otherwise.
    pub(crate) fn validate(schema: &Value, instance: &Value) -> Result<(), Vec<(String, String)>> {
        let mut out = Vec::new();
        violations(instance, schema, "", &mut out);
        if out.is_empty() { Ok(()) } else { Err(out) }
    }
}

/// Gramps' answer when it removes links, without those it leaves behind and Saga removes too: the citations of the image of a source or of a citation and of the address of a repository, and the family of an LDS ordinance of a family.
pub(crate) fn without_links_left(
    class: &str,
    classname: &str,
    victims: &[String],
    answer: &Value,
) -> Value {
    let gone = |handle: &Value| {
        handle
            .as_str()
            .is_some_and(|h| victims.iter().any(|v| v == h))
    };
    let mut answer = answer.clone();
    let list = match (class, classname) {
        ("Source", "Citation") => 6,
        ("Citation", "Citation") => 7,
        ("Repository", "Citation") => 5,
        ("Family", "Family") => 9,
        _ => return answer,
    };
    for item in answer[list].as_array_mut().expect("list") {
        if class == "Family" {
            if gone(&item[5]) {
                item[5] = Value::Null;
            }
            continue;
        }
        let drop = |cites: &mut Value| cites.as_array_mut().expect("list").retain(|h| !gone(h));
        drop(&mut item[1]);
        if class != "Repository" {
            for attribute in item[3].as_array_mut().expect("list") {
                drop(&mut attribute[1]);
            }
        }
    }
    answer
}
