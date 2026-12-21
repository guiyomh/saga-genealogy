//! The place, citation, source and repository rules against Gramps: `port/tools/oracle/filters_placesrc_fixture.py` applies each rule, with some arguments, to example.gramps with Gramps 6.0.8, and records what it matches, or the exception it raises, and the rule's arguments afterwards.
//!
//! Gramps has no tests for the citation and source rules, nor for most of the repository rules and some of the place rules; the cases also cover the edge cases of the rules it tests.

mod common;

use std::sync::Arc;

use common::{fixture, shared_example_db};
use saga_calc::filters::rules;
use saga_calc::filters::{self, Error, FilterList, GenericFilter, Namespace};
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
fn place_source_rules_match_gramps() {
    let expected = fixture("filters_placesrc_oracle.json");
    let fl = Arc::new(FilterList::new(""));
    fl.load_string(expected["xml"].as_str().unwrap()).unwrap();
    filters::set_custom_filters(Some(fl));
    let db = shared_example_db();
    for case in expected["cases"].as_array().unwrap() {
        let module = case["module"].as_str().unwrap();
        let name = case["class"].as_str().unwrap();
        let args: Vec<String> = serde_json::from_value(case["args"].clone()).unwrap();
        let class = rules::lookup(module, name).unwrap();
        let rule = class.new_rule(args.clone(), case["use_regex"].as_bool().unwrap(), false);
        let mut filter =
            GenericFilter::new(Namespace::from_name(case["namespace"].as_str().unwrap()).unwrap());
        filter.add_rule(rule.clone());
        let matched = match filter.apply(db, None, false) {
            Ok(mut handles) => {
                handles.sort();
                json!(handles)
            }
            Err(err) => json!({ "error": error_name(&err) }),
        };
        assert_eq!(matched, case["matched"], "{module}.{name} {args:?}");
        assert_eq!(json!(rule.list()), case["list"], "{module}.{name} {args:?}");
    }
    filters::set_custom_filters(None);
}
