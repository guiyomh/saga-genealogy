//! The family, event, media and note rules against Gramps: `port/tools/oracle/filters_famev_fixture.py` applies each rule, with the argument lists Gramps' tests do not try and to the rules they do not test, to example.gramps with Gramps 6.0.8.

mod common;

use std::sync::Arc;

use common::{fixture, shared_example_db};
use saga_calc::filters::{self, Error, FilterList, GenericFilter, Namespace, rules};
use saga_db::DbError;
use serde_json::json;

/// The Python name of the exception of an error.
fn error_name(err: &Error) -> &'static str {
    match err {
        Error::Filter(_) => "FilterError",
        Error::Db(DbError::Handle(_)) => "HandleError",
        Error::Db(_) | Error::Display(_) => "Exception",
        Error::Raise(name, _) => name,
    }
}

#[test]
fn rules_match_gramps() {
    let expected = fixture("filters_famev_oracle.json");
    let fl = Arc::new(FilterList::new(""));
    fl.load_string(expected["custom_filters"].as_str().unwrap())
        .unwrap();
    filters::set_custom_filters(Some(fl));
    let db = shared_example_db();
    for case in expected["cases"].as_array().unwrap() {
        let class = rules::lookup(
            case["module"].as_str().unwrap(),
            case["class"].as_str().unwrap(),
        )
        .unwrap();
        let args: Vec<String> = serde_json::from_value(case["args"].clone()).unwrap();
        let rule = class.new_rule(args, case["use_regex"].as_bool().unwrap(), false);
        let mut filter =
            GenericFilter::new(Namespace::from_name(case["namespace"].as_str().unwrap()).unwrap());
        filter.add_rule(rule);
        let result = match filter.apply(db, None, false) {
            Ok(mut handles) => {
                handles.sort();
                json!(handles)
            }
            Err(err) => json!({ "error": error_name(&err) }),
        };
        assert_eq!(result, case["result"], "{case}");
    }
    filters::set_custom_filters(None);
}

/// The rule classes of this group are found by name, as the filter parser finds them.
#[test]
fn rules_are_found_by_name() {
    let expected = fixture("filters_famev_oracle.json");
    for case in expected["cases"].as_array().unwrap() {
        let (module, name) = (
            case["module"].as_str().unwrap(),
            case["class"].as_str().unwrap(),
        );
        let class = rules::lookup(module, name).unwrap();
        assert_eq!((class.module, class.class_name), (module, name));
    }
}
