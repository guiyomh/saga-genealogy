//! Compares the English date parser and displayer with gramps/gen/datehandler on the cases that `port/tools/oracle/datehandler_fixture.py` recorded from Gramps 6.0.8, for the locales C, en_US, en_GB, sq_AL, ta_IN and ko_KR.
//!
//! Where Gramps lets a Python exception out of `parse`, Saga must report `ParseError::Python` from `set_date`. Where the Gramps displayer fails (`datetime` refusing a year 0 for a weekday name), the case is counted and skipped.

use std::collections::HashMap;
use std::sync::Arc;

use saga_date::date::{Calendar, Date, DateVal, Dmy, Modifier, NewYear, Quality, SetArgs};
use saga_date::datehandler::{dhformat_for, make_displayer};
use saga_date::dateparser::{DateParser, ParseError};
use saga_i18n::English;
use serde_json::{Value, json};

const FIXTURE: &str = include_str!("data/datehandler_oracle.jsonl");

fn int(v: &Value) -> i64 {
    v.as_i64()
        .unwrap_or_else(|| panic!("integer expected, got {v}"))
}

fn half(items: &[Value]) -> Dmy {
    Dmy::new(
        int(&items[0]),
        int(&items[1]),
        int(&items[2]),
        items[3].as_bool().expect("slash"),
    )
}

fn newyear_json(n: NewYear) -> Value {
    match n {
        NewYear::Jan1 => json!(0),
        NewYear::Mar1 => json!(1),
        NewYear::Mar25 => json!(2),
        NewYear::Sep1 => json!(3),
        NewYear::Code(c) => json!(c),
        NewYear::MonthDay(m, d) => json!([m, d]),
    }
}

fn fields(date: &Date) -> Value {
    let v = date.dateval;
    let mut dateval = vec![
        json!(v.start.day),
        json!(v.start.month),
        json!(v.start.year),
        json!(v.start.slash),
    ];
    if let Some(s) = v.stop {
        dateval.extend([json!(s.day), json!(s.month), json!(s.year), json!(s.slash)]);
    }
    json!({
        "calendar": date.calendar.code(),
        "modifier": date.modifier.code(),
        "quality": date.quality.code(),
        "dateval": dateval,
        "text": date.text,
        "sortval": date.sortval,
        "newyear": newyear_json(date.newyear),
    })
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

#[test]
fn datehandler_matches_gramps() {
    let mut parsers: HashMap<String, DateParser> = HashMap::new();
    let mut mismatches = Vec::new();
    let (mut parsed, mut shown, mut skipped) = (0, 0, 0);
    for (n, line) in FIXTURE.lines().enumerate() {
        let record: Value = serde_json::from_str(line).expect("JSON line");
        let locale = record["locale"].as_str().expect("locale").to_owned();
        let parser = parsers
            .entry(locale.clone())
            .or_insert_with(|| DateParser::new(dhformat_for(&locale), Arc::new(English)));
        match record["kind"].as_str() {
            Some("parse") => {
                parsed += 1;
                let text = record["text"].as_str().expect("text");
                let expected = &record["result"];
                if expected.get("exception").is_some() {
                    let mut date = Date::new();
                    let name = expected["exception"].as_str().expect("exception name");
                    match parser.set_date(&mut date, text) {
                        // Saga's message starts with the Python exception name.
                        Err(ParseError::Python(message)) if message.starts_with(name) => {}
                        other => mismatches.push(format!(
                            "line {}: {locale} {text:?}: Gramps raises {}, Saga gives {other:?}",
                            n + 1,
                            expected["exception"]
                        )),
                    }
                } else {
                    let ours = fields(&parser.parse(text));
                    if &ours != expected {
                        mismatches.push(format!("line {}: {locale} parse {text:?}:\n  Gramps {expected}\n  Saga   {ours}", n + 1));
                    }
                }
            }
            Some("display") => {
                let date = make(&record["spec"]);
                for (format, expected) in record["shown"]
                    .as_array()
                    .expect("shown")
                    .iter()
                    .enumerate()
                {
                    shown += 1;
                    if expected.get("exception").is_some() {
                        skipped += 1;
                        continue;
                    }
                    let ours = make_displayer(&locale, format, Arc::new(English)).display(&date);
                    if json!(ours) != *expected {
                        mismatches.push(format!(
                            "line {}: {locale} format {format} of {date}: Gramps {expected}, Saga {ours:?}",
                            n + 1
                        ));
                    }
                }
            }
            other => panic!("unknown record kind {other:?}"),
        }
    }
    assert!(
        parsed > 5000 && shown > 5000,
        "{parsed} parses, {shown} displays"
    );
    assert!(
        mismatches.is_empty(),
        "{} mismatches ({skipped} Gramps display exceptions skipped), first:\n{}",
        mismatches.len(),
        mismatches
            .iter()
            .take(20)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}
