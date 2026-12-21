//! Port of the gramps/gen/lib/test/date_test.py classes that need the date parser and displayer: `ParserDateTest`, `MatchDateTest`, `DateComparisonTest` and `AgeTest`.
//!
//! Their data (the `date_tests` sets and the `tests` tables) is read from `data/date_test_tables.json`, which `port/tools/oracle/date_test_tables.py` writes after running `date_test.py` itself through the Gramps shim. Gramps runs these classes with the process-wide parser and displayer of the user's locale and an English date handler; each test here builds its own, for en_US and C, instead of changing process-wide state.

use std::sync::{Arc, LazyLock};

use saga_date::config;
use saga_date::date::{
    Calendar, Comparison, Date, DateVal, Dmy, Modifier, NewYear, Quality, SetArgs, Span,
};
use saga_date::datedisplay::FORMATS;
use saga_date::datehandler::{make_displayer, make_parser};
use saga_date::dateparser::DateParser;
use saga_i18n::English;
use serde_json::Value;

static TABLES: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/date_test_tables.json")).expect("tables")
});

const LANGS: [&str; 2] = ["en_US", "C"];

/// `BaseDateTest.setUp`, after taking the span limits as Gramps does at import time.
fn base_date_test() {
    let _ = Span::limits();
    config::update(|c| {
        c.date_before_range = 9999;
        c.date_after_range = 9999;
        c.date_about_range = 10;
    });
}

fn int(v: &Value) -> i64 {
    v.as_i64()
        .unwrap_or_else(|| panic!("integer expected, got {v}"))
}

fn half(items: &[Value]) -> Dmy {
    let slash = items[3].as_bool().unwrap_or_else(|| int(&items[3]) != 0);
    Dmy::new(int(&items[0]), int(&items[1]), int(&items[2]), slash)
}

fn make(spec: &Value) -> Date {
    let items = spec["value"].as_array().expect("value");
    let value = DateVal {
        start: half(&items[..4]),
        stop: (items.len() == 8).then(|| half(&items[4..])),
    };
    let text = spec["text"].as_str().expect("text");
    let newyear = match &spec["newyear"] {
        Value::Array(md) => NewYear::MonthDay(int(&md[0]), int(&md[1])),
        code => NewYear::from_code(int(code)),
    };
    let mut date = Date::new();
    date.set(SetArgs {
        quality: Some(Quality::from_code(int(&spec["quality"])).expect("quality")),
        modifier: Some(Modifier::from_code(int(&spec["modifier"])).expect("modifier")),
        calendar: Some(Calendar::from_code(int(&spec["calendar"])).expect("calendar")),
        value: Some(value),
        text: (!text.is_empty()).then(|| text.to_owned()),
        newyear,
    })
    .expect("valid in Gramps");
    date
}

/// `convert_to_date`: a Date of the table, or the parse of its text.
fn convert_to_date(parser: &DateParser, cell: &Value) -> Date {
    match cell {
        Value::String(text) => parser.parse(text),
        other => make(&other["date"]),
    }
}

fn label(cell: &Value) -> String {
    cell.as_str()
        .map_or_else(|| cell.to_string(), str::to_owned)
}

mod parser_date_test {
    use super::*;

    /// `ParserDateTest.do_case`: every date of the set, shown in every format, parses back to the same date.
    fn do_case(testset: &str) {
        base_date_test();
        let dates: Vec<Date> = TABLES["date_tests"][testset]
            .as_array()
            .expect("set")
            .iter()
            .map(make)
            .collect();
        assert!(!dates.is_empty());
        for lang in LANGS {
            let parser = make_parser(lang, Arc::new(English));
            for index in 0..FORMATS.len() {
                let displayer = make_displayer(lang, index, Arc::new(English));
                for dateval in &dates {
                    let datestr = displayer.display(dateval);
                    let ndate = parser.parse(&datestr);
                    assert!(
                        dateval.is_equal(&ndate),
                        "{lang}: dateval fails is_equal in format {index}:\n   '{dateval}' != '{ndate}'\n   '{datestr}'\n   {dateval:?} != {ndate:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn test_basic() {
        do_case("basic test");
    }

    #[test]
    fn test_partial() {
        do_case("partial date");
    }

    #[test]
    fn test_slash() {
        do_case("slash-dates");
    }

    #[test]
    fn test_bce() {
        do_case("B. C. E.");
    }

    #[test]
    fn test_non_gregorian() {
        do_case("Non-gregorian");
    }
}

mod match_date_test {
    use super::*;

    fn assert_match(parser: &DateParser, d1: &Value, d2: &Value, expected: bool) {
        let date1 = convert_to_date(parser, d1);
        let date2 = convert_to_date(parser, d2);
        let result = date2.match_date(&date1, Comparison::Overlaps);
        assert_eq!(
            result,
            expected,
            "'{}' {} '{}'\n({date1:?} vs {date2:?})",
            label(d1),
            if expected { "did not match" } else { "matched" },
            label(d2)
        );
    }

    #[test]
    fn test_match() {
        base_date_test();
        for lang in LANGS {
            let parser = make_parser(lang, Arc::new(English));
            for case in TABLES["MatchDateTest"].as_array().expect("tests") {
                let case = case.as_array().expect("case");
                let expected1 = case[2].as_bool().expect("expected1");
                let expected2 = case.get(3).and_then(Value::as_bool).unwrap_or(expected1);
                assert_match(&parser, &case[0], &case[1], expected1);
                assert_match(&parser, &case[1], &case[0], expected2);
            }
        }
    }
}

mod date_comparison_test {
    use super::*;

    #[test]
    fn test_comparison() {
        base_date_test();
        for lang in LANGS {
            let parser = make_parser(lang, Arc::new(English));
            for case in TABLES["DateComparisonTest"].as_array().expect("tests") {
                let case = case.as_array().expect("case");
                let (d1, op, d2) = (&case[0], case[1].as_str().expect("op"), &case[2]);
                let expected = case[3].as_bool().expect("expected");
                let date1 = convert_to_date(&parser, d1);
                let date2 = convert_to_date(&parser, d2);
                let result = match op {
                    "=" => date1.match_date(&date2, Comparison::Overlaps),
                    "!=" => !date1.same_sortval(&date2),
                    "==" => date1.same_sortval(&date2),
                    "<" => date1.lt(&date2),
                    "<<" => date1.strictly_lt(&date2),
                    ">" => date1.gt(&date2),
                    ">>" => date1.strictly_gt(&date2),
                    "<=" => date1.le_sortval(&date2),
                    ">=" => date1.ge_sortval(&date2),
                    other => panic!("unknown operator {other}"),
                };
                assert_eq!(
                    result,
                    expected,
                    "{lang}: {} {op} {} should be {expected}",
                    label(d1),
                    label(d2)
                );
            }
        }
    }
}

mod age_test {
    use super::*;

    #[test]
    fn test_age() {
        base_date_test();
        for lang in LANGS {
            let parser = make_parser(lang, Arc::new(English));
            for case in TABLES["AgeTest"].as_array().expect("tests") {
                let case = case.as_array().expect("case");
                let (d1, d2) = (&case[0], &case[1]);
                let exp_age = case[2].as_str().expect("age");
                let span = Span::new(&convert_to_date(&parser, d2), &convert_to_date(&parser, d1));
                let age = span.as_age();
                assert_eq!(
                    age,
                    exp_age,
                    "{lang}: Birth at {}, death at {} gives age {age}. Should be {exp_age}",
                    label(d1),
                    label(d2)
                );
            }
        }
    }
}
