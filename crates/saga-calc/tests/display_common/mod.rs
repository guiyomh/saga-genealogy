//! What the display oracle tests share: names built from the fixture's states, and the comparison of a names section.

#![allow(dead_code)]

use saga_calc::ReadDb;
use saga_calc::display_name::{NameDisplay, NameDisplayError};
use saga_model::name::Name;
use saga_model::nameorigintype::NameOriginType;
use saga_model::sagatype::SagaType;
use saga_model::surname::Surname;
use serde_json::{Value, json};

/// A `Name` from `name_state` of `display_fixture.py`.
pub(crate) fn make_name(state: &Value) -> Name {
    let s = |i: usize| state[i].as_str().unwrap().to_owned();
    let mut name = Name::new();
    name.first_name = s(0);
    name.suffix = s(1);
    name.title = s(2);
    name.call = s(3);
    name.nick = s(4);
    name.famnick = s(5);
    name.group_as = s(6);
    name.sort_as = state[7].as_i64().unwrap();
    name.display_as = state[8].as_i64().unwrap();
    for sur in state[9].as_array().unwrap() {
        let mut surname = Surname::new();
        surname.prefix = sur[0].as_str().unwrap().to_owned();
        surname.surname = sur[1].as_str().unwrap().to_owned();
        surname.connector = sur[2].as_str().unwrap().to_owned();
        surname.primary = sur[3].as_bool().unwrap();
        surname.origintype = NameOriginType::from_value(sur[4].as_i64().unwrap() as i32);
        name.surname_list.push(surname);
    }
    name
}

/// A result as the fixture records it: the text, or `["raise", <exception>]`.
pub(crate) fn outcome(result: Result<String, NameDisplayError>) -> Value {
    match result {
        Ok(text) => json!(text),
        Err(err) => {
            let kind = err
                .value
                .split_once(':')
                .map(|(k, _)| k)
                .filter(|k| ["KeyError", "ValueError", "TypeError", "IndexError"].contains(k))
                .unwrap_or("NameDisplayError");
            json!(["raise", kind])
        }
    }
}

/// `functions_of` of the fixture.
pub(crate) fn functions_of(nd: &NameDisplay, db: &dyn ReadDb, name: &Name) -> Value {
    json!({
        "display_name": outcome(nd.display_name(Some(name))),
        "sorted_name": outcome(nd.sorted_name(name)),
        "raw_display_name": outcome(nd.raw_display_name(name)),
        "raw_sorted_name": outcome(nd.raw_sorted_name(name)),
        "sort_string": nd.sort_string(name),
        "primary_surname": nd.primary_surname(name),
        "grouping_name": nd.name_grouping_name(db, name),
        "grouping_data": nd.name_grouping_data(db, name),
    })
}

/// `names_section` of the fixture, compared entry by entry; the differences found.
pub(crate) fn names_section(
    nd: &NameDisplay,
    db: &dyn ReadDb,
    section: &Value,
    formats: &[String],
) -> Vec<String> {
    let mut failures = Vec::new();
    for entry in section.as_array().unwrap() {
        let name = make_name(&entry["name"]);
        let got = functions_of(nd, db, &name);
        if got != entry["functions"] {
            failures.push(format!(
                "{}\n  gramps: {}\n  saga:   {got}",
                entry["name"], entry["functions"]
            ));
        }
        for (fmt, want) in formats.iter().zip(entry["formats"].as_array().unwrap()) {
            let got = json!([
                outcome(nd.format_str(&name, fmt)),
                outcome(nd.format_str_raw(&name, fmt))
            ]);
            if &got != want {
                failures.push(format!(
                    "{} with {fmt:?}\n  gramps: {want}\n  saga:   {got}",
                    entry["name"]
                ));
            }
        }
    }
    failures
}

/// Fail with the first differences.
pub(crate) fn report(section: &str, failures: &[String]) {
    assert!(
        failures.is_empty(),
        "{section}: {} differ:\n{}",
        failures.len(),
        failures
            .iter()
            .take(15)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}

pub(crate) fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect()
}
