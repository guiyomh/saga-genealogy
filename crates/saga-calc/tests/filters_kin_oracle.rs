//! The kinship rules of people against Gramps: `port/tools/oracle/filters_kin_fixture.py` applies each case, a rule of gramps/gen/filters/rules/person/ with its arguments, with Gramps 6.0.8 to the example database, the custom filters of the fixture in place, and records the matches or the exception.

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
fn kinship_rules_match_gramps() {
    let expected = fixture("filters_kin_oracle.json");
    let filter_list = Arc::new(FilterList::new(""));
    filter_list
        .load_string(expected["filters"].as_str().unwrap())
        .unwrap();
    filters::set_custom_filters(Some(filter_list));
    let db = shared_example_db();
    for case in expected["cases"].as_array().unwrap() {
        let class_name = case["class"].as_str().unwrap();
        let args: Vec<String> = serde_json::from_value(case["args"].clone()).unwrap();
        let class = rules::lookup("person", class_name).unwrap();
        let mut filter = GenericFilter::new(Namespace::Person);
        filter.add_rule(class.new_rule(args.clone(), false, false));
        let result = match filter.apply(db, None, false) {
            Ok(mut handles) => {
                handles.sort();
                json!(handles)
            }
            Err(err) => json!({ "error": error_name(&err) }),
        };
        assert_eq!(result, case["result"], "{class_name} {args:?}");
    }
    filters::set_custom_filters(None);
}
