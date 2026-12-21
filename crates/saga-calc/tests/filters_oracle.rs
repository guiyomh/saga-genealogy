//! The filter framework against Gramps: `port/tools/oracle/filters_fixture.py` loads a synthetic `custom_filters.xml` with Gramps 6.0.8 and records what it prints, the filters it reads, the text it saves and what each filter matches on the example database.

mod common;

use std::sync::Arc;

use common::{fixture, shared_example_db};
use saga_calc::filters::{self, Error, FilterList, GenericFilter};
use saga_db::DbError;
use serde_json::{Value, json};

/// The Python name of the exception of an error.
fn error_name(err: &Error) -> &'static str {
    match err {
        Error::Filter(_) => "FilterError",
        Error::Db(DbError::Handle(_)) => "HandleError",
        Error::Db(_) | Error::Display(_) => "Exception",
        Error::Raise(name, _) => name,
    }
}

/// What a result or an error is in the fixture.
fn outcome<T: Into<Value>>(result: Result<T, Error>) -> Value {
    match result {
        Ok(value) => value.into(),
        Err(err) => json!({ "error": error_name(&err) }),
    }
}

/// `describe` of the fixture: the filters of the list, by namespace.
fn describe(fl: &FilterList) -> Value {
    let namespaces: Vec<Value> = fl
        .namespaces()
        .iter()
        .map(|namespace| {
            let filters: Vec<Value> = fl
                .get_filters(namespace)
                .iter()
                .map(|f| {
                    let rules: Vec<Value> = f
                        .get_rules()
                        .iter()
                        .map(|r| {
                            json!({
                                "class": r.class().class_name,
                                "list": r.list(),
                                "use_regex": r.use_regex(),
                                "use_case": r.use_case(),
                                "display_values": outcome(r.display_values()),
                            })
                        })
                        .collect();
                    json!({
                        "name": f.get_name(),
                        "op": f.get_logical_op(),
                        "invert": f.invert,
                        "comment": f.get_comment(),
                        "rules": rules,
                    })
                })
                .collect();
            json!({ "namespace": namespace, "filters": filters })
        })
        .collect();
    Value::Array(namespaces)
}

/// What Gramps prints for the messages of a list.
fn printed(fl: &FilterList) -> String {
    fl.messages().iter().map(|m| format!("{m}\n")).collect()
}

/// `apply` of the fixture: the handles, sorted, or the exception.
fn apply(f: &GenericFilter, id_list: Option<&[String]>, tree: bool) -> Value {
    outcome(f.apply(shared_example_db(), id_list, tree).map(|mut res| {
        if !tree {
            res.sort();
        }
        res
    }))
}

#[test]
fn filters_match_gramps() {
    let expected = fixture("filters_oracle.json");
    let fl = Arc::new(FilterList::new(""));
    fl.load_string(expected["xml"].as_str().unwrap()).unwrap();
    assert_eq!(printed(&fl), expected["printed"]);
    assert_eq!(describe(&fl), expected["filters"]);
    assert_eq!(fl.to_xml(), expected["saved"]);

    filters::set_custom_filters(Some(fl.clone()));
    let mut by_name = Vec::new();
    for namespace in fl.namespaces() {
        for f in fl.get_filters(&namespace) {
            by_name.push((f.get_name(), f));
        }
    }
    let find = |name: &str| by_name.iter().find(|(n, _)| n == name).unwrap().1.clone();
    for (name, f) in &by_name {
        assert_eq!(apply(f, None, false), expected["results"][name], "{name}");
    }
    for (name, result) in expected["tree"].as_object().unwrap() {
        assert_eq!(apply(&find(name), None, true), *result, "tree {name}");
    }
    let ids: Vec<String> = serde_json::from_value(expected["id_list"]["ids"].clone()).unwrap();
    assert_eq!(
        apply(&find("b ids"), Some(&ids), false),
        expected["id_list"]["b ids"]
    );
    filters::set_custom_filters(None);
}

#[test]
fn other_documents_match_gramps() {
    let expected = fixture("filters_oracle.json");
    for (name, case) in expected["others"].as_object().unwrap() {
        let fl = FilterList::new("");
        let result = fl.load_string(case["xml"].as_str().unwrap());
        let error = match &result {
            Ok(()) => Value::Null,
            Err(err) => json!(error_name(err)),
        };
        assert_eq!(error, case["error"], "{name}");
        assert_eq!(printed(&fl), case["printed"], "{name}");
        assert_eq!(describe(&fl), case["filters"], "{name}");
    }
}
