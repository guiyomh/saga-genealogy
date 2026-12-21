//! Compares each ported date language with its Gramps handler (`gramps/gen/datehandler/_date_<code>.py`) and catalogue, on the cases that `port/tools/oracle/date_lang_fixture.py` recorded: parses of the language's own words, displays in each of its formats, and the parse of what is displayed.
//!
//! Where Gramps raises from `parse`, Saga must report `ParseError::Python` with the same exception name. Where the Gramps displayer raises, the case is counted and skipped.

use std::sync::Arc;

use saga_date::date::{Calendar, Date, DateVal, Dmy, Modifier, NewYear, Quality, SetArgs};
use saga_date::datehandler::{make_displayer, make_parser};
use saga_date::dateparser::ParseError;
use saga_i18n::{Catalogue, Translation};
use serde_json::{Value, json};

/// (catalogue code, locale, recorded cases).
const LANGUAGES: &[(&str, &str, &str)] = &[
    ("bg", "bg_BG", include_str!("data/date_bg_oracle.jsonl")),
    ("cs", "cs_CZ", include_str!("data/date_cs_oracle.jsonl")),
    ("fr", "fr_FR", include_str!("data/date_fr_oracle.jsonl")),
    ("hr", "hr_HR", include_str!("data/date_hr_oracle.jsonl")),
    ("pl", "pl_PL", include_str!("data/date_pl_oracle.jsonl")),
    ("ru", "ru_RU", include_str!("data/date_ru_oracle.jsonl")),
    ("sk", "sk_SK", include_str!("data/date_sk_oracle.jsonl")),
    ("sl", "sl_SI", include_str!("data/date_sl_oracle.jsonl")),
    ("sr", "sr_RS", include_str!("data/date_sr_oracle.jsonl")),
    (
        "sr_Latn",
        "sr_Latn",
        include_str!("data/date_sr_Latn_oracle.jsonl"),
    ),
    ("uk", "uk_UA", include_str!("data/date_uk_oracle.jsonl")),
];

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
    let newyear = match date.newyear {
        NewYear::Jan1 => json!(0),
        NewYear::Mar1 => json!(1),
        NewYear::Mar25 => json!(2),
        NewYear::Sep1 => json!(3),
        NewYear::Code(c) => json!(c),
        NewYear::MonthDay(m, d) => json!([m, d]),
    };
    json!({
        "calendar": date.calendar.code(),
        "modifier": date.modifier.code(),
        "quality": date.quality.code(),
        "dateval": dateval,
        "text": date.text,
        "sortval": date.sortval,
        "newyear": newyear,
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
fn date_languages_match_gramps() {
    let mut mismatches = Vec::new();
    for &(code, locale, fixture) in LANGUAGES {
        let t: Arc<dyn Translation> =
            Catalogue::for_language(code).unwrap_or_else(|| panic!("no {code} catalogue"));
        let parser = make_parser(locale, t.clone());
        let (mut parsed, mut skipped) = (0, 0);
        for (n, line) in fixture.lines().enumerate() {
            let record: Value = serde_json::from_str(line).expect("JSON line");
            let at = format!("{code} line {}", n + 1);
            match record["kind"].as_str() {
                Some("formats") => {
                    let ours = make_displayer(locale, 0, t.clone()).formats();
                    if json!(ours) != record["formats"] {
                        mismatches.push(format!(
                            "{at}: formats: Gramps {}, Saga {ours:?}",
                            record["formats"]
                        ));
                    }
                }
                Some("parse") => {
                    parsed += 1;
                    let text = record["text"].as_str().expect("text");
                    let expected = &record["result"];
                    if let Some(name) = expected.get("exception").and_then(Value::as_str) {
                        let mut date = Date::new();
                        match parser.set_date(&mut date, text) {
                            Err(ParseError::Python(message)) if message.starts_with(name) => {}
                            other => mismatches.push(format!(
                                "{at}: {text:?}: Gramps raises {name}, Saga gives {other:?}"
                            )),
                        }
                    } else {
                        let ours = fields(&parser.parse(text));
                        if &ours != expected {
                            mismatches.push(format!(
                                "{at}: parse {text:?}:\n  Gramps {expected}\n  Saga   {ours}"
                            ));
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
                        if expected.get("exception").is_some() {
                            skipped += 1;
                            continue;
                        }
                        let ours = make_displayer(locale, format, t.clone()).display(&date);
                        if json!(ours) != *expected {
                            mismatches.push(format!(
                                "{at}: format {format} of {date}: Gramps {expected}, Saga {ours:?}"
                            ));
                        }
                    }
                }
                other => panic!("{at}: unknown record kind {other:?}"),
            }
        }
        assert!(parsed > 1000, "{code}: {parsed} parses");
        eprintln!("{code}: {parsed} parses, {skipped} Gramps display exceptions skipped");
    }
    assert!(
        mismatches.is_empty(),
        "{} mismatches, first:\n{}",
        mismatches.len(),
        mismatches
            .iter()
            .take(25)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}
