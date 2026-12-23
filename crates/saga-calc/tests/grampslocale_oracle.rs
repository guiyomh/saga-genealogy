//! `GrampsLocale` (gramps/gen/utils/grampslocale.py) against Gramps, on what `port/tools/oracle/grampslocale_fixture.py` recorded: the locale of a set of environments, and the numbers `format_string` writes and `float` reads.

mod common;

use std::collections::BTreeMap;

use saga_calc::grampslocale::{GrampsLocale, get_available_translations};
use saga_calc::numeric::localeconv;
use serde_json::{Value, json};

fn record() -> Value {
    common::fixture("grampslocale.json")
}

fn describe(loc: &GrampsLocale) -> Value {
    json!({
        "lang": loc.lang,
        "language": loc.language,
        "collation": loc.collation,
        "calendar": loc.calendar,
        "rtl": loc.rtl_locale,
        "word": loc.translation.gettext("the person", ""),
        "number": loc.format_string("%.1f", 1234.5, true).unwrap(),
    })
}

fn report(failures: &[String]) {
    assert!(
        failures.is_empty(),
        "{} differ:\n{}",
        failures.len(),
        failures[..failures.len().min(20)].join("\n")
    );
}

fn of_numeric(name: &str) -> GrampsLocale {
    GrampsLocale::from_vars(&BTreeMap::from([(
        "LC_NUMERIC".to_owned(),
        name.to_owned(),
    )]))
}

#[test]
fn environments_match_gramps() {
    let record = record();
    assert_eq!(json!(get_available_translations()), record["languages"]);
    let mut failures = Vec::new();
    for env in record["environments"].as_array().unwrap() {
        let vars: BTreeMap<String, String> = env["vars"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
            .collect();
        let first = GrampsLocale::from_vars(&vars);
        let mut check = |what: String, got: Value, want: &Value| {
            if got != *want {
                failures.push(format!("{what}\n  gramps: {want}\n  saga:   {got}"));
            }
        };
        check(format!("{vars:?}"), describe(&first), &env["first"]);
        for second in env["secondary"].as_array().unwrap() {
            let args = &second["args"];
            let got = GrampsLocale::new(args["lang"].as_str(), args["languages"].as_str(), &first);
            check(
                format!("{vars:?} then {args}"),
                describe(&got),
                &second["locale"],
            );
        }
    }
    report(&failures);
}

#[test]
fn numeric_conventions_match_the_c_library() {
    for (name, want) in record()["localeconv"].as_object().unwrap() {
        let conv = localeconv(name);
        // The C library ends the group sizes with 0: repeat the last one.
        let mut grouping = conv.grouping.to_vec();
        if !grouping.is_empty() {
            grouping.push(0);
        }
        let got = json!([conv.decimal_point, conv.thousands_sep, grouping]);
        assert_eq!(got, *want, "{name}");
    }
}

#[test]
fn format_string_matches_gramps() {
    let mut failures = Vec::new();
    for (name, rows) in record()["format_string"].as_object().unwrap() {
        let loc = of_numeric(name);
        for row in rows.as_array().unwrap() {
            let (fmt, val) = (row[0].as_str().unwrap(), row[1].as_f64().unwrap());
            let got = loc
                .format_string(fmt, val, row[2].as_bool().unwrap())
                .unwrap();
            if got != row[3].as_str().unwrap() {
                failures.push(format!("{name} {row}: {got:?}"));
            }
        }
    }
    report(&failures);
}

#[test]
fn float_matches_gramps() {
    let mut failures = Vec::new();
    for (name, rows) in record()["float"].as_object().unwrap() {
        let loc = of_numeric(name);
        for row in rows.as_array().unwrap() {
            let got = loc.float(row[0].as_str().unwrap());
            let want = row[1].as_str().map(|w| w.parse::<f64>().unwrap());
            let same = match (got, want) {
                (Some(g), Some(w)) => g == w || (g.is_nan() && w.is_nan()),
                (g, w) => g.is_none() && w.is_none(),
            };
            if !same {
                failures.push(format!("{name} {row}: {got:?}"));
            }
        }
    }
    report(&failures);
}
