//! Compares `saga_date::date` with gramps/gen/lib/date.py on the random cases that `port/tools/oracle/date_fixture.py` recorded from Gramps 6.0.8: `Date.set` and its errors, fields, string, start and stop range, conversions, offsets, every `match` comparison and `Span`.
//!
//! Preferences keep their Gramps defaults in this test process.

use saga_date::date::{
    Calendar, Comparison, Date, DateVal, Dmy, Modifier, NewYear, Quality, SetArgs, Span,
};
use saga_i18n::English;
use serde_json::{Value, json};

const FIXTURE: &str = include_str!("data/date_oracle.jsonl");

const COMPARISONS: [Comparison; 8] = [
    Comparison::Overlaps,
    Comparison::Same,
    Comparison::Lt,
    Comparison::Le,
    Comparison::StrictlyLt,
    Comparison::Gt,
    Comparison::Ge,
    Comparison::StrictlyGt,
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

fn newyear_from(v: &Value) -> NewYear {
    match v {
        Value::Array(md) => NewYear::MonthDay(int(&md[0]), int(&md[1])),
        code => NewYear::from_code(int(code)),
    }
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

fn dateval_json(v: &DateVal) -> Value {
    let mut items = vec![
        json!(v.start.day),
        json!(v.start.month),
        json!(v.start.year),
        json!(v.start.slash),
    ];
    if let Some(s) = v.stop {
        items.extend([json!(s.day), json!(s.month), json!(s.year), json!(s.slash)]);
    }
    Value::Array(items)
}

fn fields(date: &Date) -> Value {
    json!({
        "calendar": date.calendar.code(),
        "modifier": date.modifier.code(),
        "quality": date.quality.code(),
        "dateval": dateval_json(&date.dateval),
        "text": date.text,
        "sortval": date.sortval,
        "newyear": newyear_json(date.newyear),
    })
}

fn make(spec: &Value) -> Result<Date, saga_date::DateError> {
    let items = spec["value"].as_array().expect("value");
    let value = DateVal {
        start: half(&items[..4]),
        stop: (items.len() == 8).then(|| half(&items[4..])),
    };
    let text = spec["text"].as_str().expect("text");
    let mut date = Date::new();
    date.set(SetArgs {
        quality: Some(Quality::from_code(int(&spec["quality"]))?),
        modifier: Some(Modifier::from_code(int(&spec["modifier"]))?),
        calendar: Some(Calendar::from_code(int(&spec["calendar"]))?),
        value: Some(value),
        text: (!text.is_empty()).then(|| text.to_owned()),
        newyear: newyear_from(&spec["newyear"]),
    })?;
    Ok(date)
}

fn ymd(t: (i64, i64, i64)) -> Value {
    json!([t.0, t.1, t.2])
}

fn describe(date: &Date) -> Value {
    let (start, stop) = date.get_start_stop_range();
    let mut vague = date.clone();
    vague.make_vague();
    let anniversary = date.anniversary(1910);
    let convert: Vec<Value> = Calendar::ALL
        .iter()
        .map(|c| fields(&date.to_calendar(c.name()).expect("known")))
        .collect();
    let offsets: Vec<Value> = [(1, 0, 0), (0, -13, 0), (0, 2, 40), (-3, 5, -61)]
        .iter()
        .map(|o: &(i64, i64, i64)| fields(&date.copy_offset_ymd(o.0, o.1, o.2)))
        .collect();
    let flags = [
        date.is_empty(),
        date.is_regular(),
        date.is_valid(),
        date.get_valid(),
        date.is_full(),
        date.get_slash(),
    ];
    json!({
        "fields": fields(date),
        "str": date.to_string(),
        "range": [ymd(start), ymd(stop)],
        "dow": date.get_dow(),
        "high_year": date.get_high_year(),
        "flags": flags,
        "ymd": [ymd(date.get_ymd()), ymd(date.get_stop_ymd())],
        "convert": convert,
        "offsets": offsets,
        "anniversary": [anniversary.0, anniversary.1],
        "vague": fields(&vague),
        "serialize": date.serialize(false),
        "serialize_no_text": date.serialize(true),
        "state": date.get_object_state(),
    })
}

fn span_record(d1: &Date, d2: &Date) -> Value {
    let span = Span::new(d1, d2);
    let formatted: Vec<String> = [1, 3]
        .iter()
        .map(|p| Span::new(d1, d2).format(*p, true, &English))
        .collect();
    json!({
        "span": {
            "valid": span.valid,
            "negative": span.negative,
            "sort": [span.sort.0, span.sort.1],
            "minmax": [span.minmax.0, span.minmax.1],
            "int": span.as_int(),
            "tuple": ymd(span.tuple()),
            "age": span.as_age(),
            "time": span.as_time(),
        },
        "format": formatted,
    })
}

/// A range or a span that is estimated, which Gramps widens by 50 years on each side when it counts an age; Saga keeps its two ends.
fn is_widened(date: &Date) -> bool {
    date.is_compound() && date.quality == Quality::Estimated
}

/// The same date, sure when Gramps would widen it.
fn sure(date: &Date) -> Date {
    let mut date = date.clone();
    if is_widened(&date) {
        date.quality = Quality::None;
    }
    date
}

/// Compare `ours` with what Gramps recorded, key by key; a Gramps exception is reported apart.
fn compare(
    path: &str,
    gramps: &Value,
    ours: &Value,
    mismatches: &mut Vec<String>,
    exceptions: &mut usize,
) {
    if gramps.get("exception").is_some() {
        *exceptions += 1;
        return;
    }
    match (gramps, ours) {
        (Value::Object(g), Value::Object(o)) => {
            for (key, gv) in g {
                match o.get(key) {
                    Some(ov) => compare(&format!("{path}.{key}"), gv, ov, mismatches, exceptions),
                    None => mismatches.push(format!("{path}.{key}: missing in Saga")),
                }
            }
            for key in o.keys().filter(|k| !g.contains_key(*k)) {
                mismatches.push(format!("{path}.{key}: not in Gramps"));
            }
        }
        (Value::Array(g), Value::Array(o)) if g.len() == o.len() => {
            for (i, (gv, ov)) in g.iter().zip(o).enumerate() {
                compare(&format!("{path}[{i}]"), gv, ov, mismatches, exceptions);
            }
        }
        _ if gramps != ours => mismatches.push(format!("{path}: Gramps {gramps}, Saga {ours}")),
        _ => {}
    }
}

#[test]
fn date_matches_gramps() {
    let mut mismatches = Vec::new();
    let mut exceptions = 0;
    let mut records = 0;
    for (n, line) in FIXTURE.lines().enumerate() {
        let record: Value = serde_json::from_str(line).expect("JSON line");
        let path = format!("line {}", n + 1);
        records += 1;
        match record["kind"].as_str() {
            Some("schema") => compare(
                &path,
                &record["schema"],
                &Date::get_schema(),
                &mut mismatches,
                &mut exceptions,
            ),
            Some("set") => match (make(&record["spec"]), record.get("error")) {
                (Err(err), Some(expected)) => compare(
                    &format!("{path}.error"),
                    expected,
                    &json!(err.value),
                    &mut mismatches,
                    &mut exceptions,
                ),
                (Err(err), None) => {
                    mismatches.push(format!("{path}: Saga fails with {err}, Gramps does not"))
                }
                (Ok(_), Some(expected)) => mismatches.push(format!(
                    "{path}: Gramps fails with {expected}, Saga does not"
                )),
                (Ok(date), None) => {
                    let mut gramps = record.clone();
                    if let Value::Object(map) = &mut gramps {
                        map.remove("kind");
                        map.remove("spec");
                    }
                    compare(
                        &path,
                        &gramps,
                        &describe(&date),
                        &mut mismatches,
                        &mut exceptions,
                    );
                }
            },
            Some("pair") => {
                let d1 = make(&record["spec1"]).expect("valid in Gramps");
                let d2 = make(&record["spec2"]).expect("valid in Gramps");
                let matches: Vec<bool> =
                    COMPARISONS.iter().map(|c| d1.match_date(&d2, *c)).collect();
                compare(
                    &format!("{path}.match"),
                    &record["match"],
                    &json!(matches),
                    &mut mismatches,
                    &mut exceptions,
                );
                compare(
                    &format!("{path}.match_exact"),
                    &record["match_exact"],
                    &json!(d1.match_exact(&d2)),
                    &mut mismatches,
                    &mut exceptions,
                );
                let ours = span_record(&d1, &d2);
                let gramps = if is_widened(&d1) || is_widened(&d2) {
                    span_record(&sure(&d1), &sure(&d2))
                } else {
                    json!({ "span": record["span"], "format": record["format"] })
                };
                compare(
                    &format!("{path}.span"),
                    &gramps["span"],
                    &ours["span"],
                    &mut mismatches,
                    &mut exceptions,
                );
                compare(
                    &format!("{path}.format"),
                    &gramps["format"],
                    &ours["format"],
                    &mut mismatches,
                    &mut exceptions,
                );
            }
            other => panic!("{path}: unknown record kind {other:?}"),
        }
    }
    assert!(records > 1500, "fixture has {records} records");
    assert!(
        mismatches.is_empty(),
        "{} mismatches ({exceptions} Gramps exceptions skipped), first:\n{}",
        mismatches.len(),
        mismatches
            .iter()
            .take(25)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}
