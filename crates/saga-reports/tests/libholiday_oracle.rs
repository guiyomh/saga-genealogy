//! The holidays of gramps/plugins/lib/libholiday.py against Gramps, on what `port/tools/oracle/calendar_fixture.py` recorded in `libholiday.json`: the countries, then for every country and a few years every day that has holidays, with their names in Gramps' order.

mod common;

use common::{fixture, report};
use saga_reports::libs::libholiday::HolidayTable;
use serde_json::{Value, json};

#[test]
fn libholiday_matches_gramps() {
    let record = fixture("libholiday.json");
    let mut table = HolidayTable::new();
    let mut failures = Vec::new();
    let countries = table.get_countries();
    if json!(countries) != record["countries"] {
        failures.push(format!(
            "countries\n  gramps: {}\n  saga:   {}",
            record["countries"],
            json!(countries)
        ));
    }
    for (country, per_year) in record["holidays"].as_object().unwrap() {
        for (year, gramps) in per_year.as_object().unwrap() {
            if let Err(err) = table.load_holidays(year.parse().unwrap(), country) {
                failures.push(format!("{country} {year}: {err}"));
                continue;
            }
            let mut saga = Vec::new();
            for month in 1..=12u32 {
                for day in 1..=31u32 {
                    let names = table.get_holidays(month, day);
                    if !names.is_empty() {
                        saga.push(json!([month, day, names]));
                    }
                }
            }
            let saga = Value::Array(saga);
            if saga != *gramps {
                let g = gramps.as_array().unwrap();
                let s = saga.as_array().unwrap();
                for item in g.iter().filter(|i| !s.contains(i)) {
                    failures.push(format!("{country} {year}: gramps only {item}"));
                }
                for item in s.iter().filter(|i| !g.contains(i)) {
                    failures.push(format!("{country} {year}: saga only {item}"));
                }
                if failures
                    .last()
                    .is_none_or(|f| !f.starts_with(country.as_str()))
                {
                    failures.push(format!("{country} {year}: order differs"));
                }
            }
        }
    }
    report("holidays", &failures);
}
