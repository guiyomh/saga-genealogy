//! The person rules, and the family rules on the names of the members, against Gramps: `port/tools/oracle/filters_person_fixture.py` applies the rules and the arguments that Gramps' tests do not cover to the example database with Gramps 6.0.8.

mod common;

use common::{fixture, shared_example_db};
use saga_calc::filters::rules;
use saga_calc::filters::{Error, GenericFilter, Namespace};
use saga_db::DbError;
use serde_json::json;

/// `gramps_cli.FIXED_TIME`: 2026-04-09, Gramps' `Today()` in the oracle.
const FIXED_TIME: f64 = 1775692800.0;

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
fn person_rules_match_gramps() {
    saga_db::clock::set_fixed(Some(FIXED_TIME));
    let db = shared_example_db();
    for case in fixture("filters_person_oracle.json").as_array().unwrap() {
        let module = case["module"].as_str().unwrap();
        let name = case["class"].as_str().unwrap();
        let class = rules::lookup(module, name).unwrap_or_else(|| panic!("{module}.{name}"));
        let args: Vec<String> = serde_json::from_value(case["args"].clone()).unwrap();
        let rule = class.new_rule(
            args.clone(),
            case["use_regex"].as_bool().unwrap(),
            case["use_case"].as_bool().unwrap(),
        );
        let namespace = Namespace::from_name(case["namespace"].as_str().unwrap()).unwrap();
        let mut filter = GenericFilter::new(namespace);
        filter.add_rule(rule);
        let result = match filter.apply(db, None, false) {
            Ok(mut handles) => {
                handles.sort();
                json!(handles)
            }
            Err(err) => json!({ "error": error_name(&err) }),
        };
        assert_eq!(result, case["result"], "{module}.{name} {args:?}");
    }
    saga_db::clock::set_fixed(None);
}
