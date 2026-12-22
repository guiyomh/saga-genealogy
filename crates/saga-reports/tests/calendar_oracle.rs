//! The calendar (gramps/plugins/drawreport/calendarreport.py) against Gramps, on what `port/tools/oracle/calendar_fixture.py` recorded: the menu and what its handlers change, the default styles, and for each option set the drawing calls of `write_report` without their coordinates (the title box and its mark, the month's title, the weekday names, each day's number and each line of its items with their style, mark and day, and the three bottom lines).

mod common;

use std::rc::Rc;

use common::{example_db, fixture, menu_json, option_json, report};
use saga_calc::pyvalue::PyValue;
use saga_reports::docgen::StyleSheet;
use saga_reports::docgen::textdoc::IndexMark;
use saga_reports::drawreport::calendarreport::{self, Calendar, CalendarOptions};
use saga_reports::report::options::{OptionsClass, ReportOptions};
use saga_reports::report::reportbase::tree_name_formats;
use serde_json::{Value, json};

fn class() -> CalendarOptions {
    let db = example_db();
    CalendarOptions::new(Rc::new(move |gid: &str| {
        db.get_person_from_gramps_id(gid).ok().flatten()
    }))
}

fn options() -> ReportOptions {
    ReportOptions::menu_report("calendar", "Example", &class())
}

fn py_value(value: &Value) -> PyValue {
    match value {
        Value::Bool(b) => PyValue::Bool(*b),
        Value::Number(n) if n.is_i64() => PyValue::Int(n.as_i64().unwrap()),
        Value::Number(n) => PyValue::Float(n.as_f64().unwrap()),
        Value::String(s) => PyValue::Str(s.clone()),
        _ => PyValue::None,
    }
}

fn setup() {
    // As the oracle: the clock fixed, and the tree's name formats given to the name displayer, as Gramps' XML import does.
    saga_db::clock::set_fixed(Some(1_775_692_800.0));
    let formats = tree_name_formats(&example_db().name_formats);
    saga_calc::display_name::displayer().set_name_format(&formats);
}

fn mark(m: &Option<IndexMark>) -> Value {
    m.as_ref()
        .map_or(Value::Null, |m| json!([m.key, m.r#type, m.level]))
}

/// The calls Gramps makes for the calendar, in its order.
fn calls(calendar: &Calendar) -> Vec<Value> {
    let mut calls = Vec::new();
    for month in &calendar.months {
        calls.push(json!(["start_page"]));
        let title_mark = if month.month == 1 {
            mark(&Some(calendar.report_mark.clone()))
        } else {
            Value::Null
        };
        calls.push(json!(["draw_box", "CAL-Title", "", title_mark]));
        calls.push(json!([
            "center_text",
            "CAL-Title",
            month.title,
            mark(&Some(month.title_mark.clone()))
        ]));
        for name in &month.weekday_names {
            calls.push(json!(["center_text", "CAL-Daynames", name, null]));
        }
        for day in 1..=month.days_in_month {
            calls.push(json!(["center_text", "CAL-Numbers", day.to_string(), null]));
            for item in month.days.get(&day).into_iter().flatten() {
                for line in item.lines_bottom_up() {
                    calls.push(json!([
                        "draw_text",
                        item.style,
                        line,
                        mark(&item.marks[0]),
                        day
                    ]));
                    if item.marks.len() > 1 {
                        // Index the spouse too.
                        calls.push(json!([
                            "draw_text",
                            item.style,
                            "",
                            mark(&item.marks[1]),
                            day
                        ]));
                    }
                }
            }
        }
        for (style, text) in ["CAL-Text1style", "CAL-Text2style", "CAL-Text3style"]
            .iter()
            .zip(&calendar.footer)
        {
            calls.push(json!(["center_text", style, text, null]));
        }
        calls.push(json!(["end_page"]));
    }
    calls
}

#[test]
fn calendar_menu_matches_gramps() {
    setup();
    let record = fixture("calendar.json");
    let mut failures = Vec::new();
    let mut opts = options();
    let saga = menu_json(&opts.menu);
    let gramps = &record["options"]["initial"];
    if *gramps != saga {
        failures.push(format!("initial\n  gramps: {gramps}\n  saga:   {saga}"));
    }
    let menu = &mut opts.menu;
    let mut after = serde_json::Map::new();
    let avail = |menu: &saga_reports::menu::Menu| {
        json!(menu.get_option_by_name("pid").unwrap().get_available())
    };
    let filter = |menu: &saga_reports::menu::Menu| {
        option_json("filter", menu.get_option_by_name("filter").unwrap())
    };
    menu.set_value("filter", PyValue::Int(1));
    after.insert("pid_available_filter_1".into(), avail(menu));
    menu.set_value("filter", PyValue::Int(0));
    after.insert("pid_available_filter_0".into(), avail(menu));
    menu.set_value("pid", PyValue::Str("I0044".into()));
    after.insert("filter_pid_I0044".into(), filter(menu));
    menu.set_value("name_format", PyValue::Int(2));
    after.insert("filter_name_format_2".into(), filter(menu));
    menu.set_value("pid", PyValue::Str("I9999".into()));
    after.insert("filter_pid_unknown".into(), filter(menu));
    for (key, gramps) in record["options"]["after"].as_object().unwrap() {
        let saga = &after[key];
        if gramps != saga {
            failures.push(format!("{key}\n  gramps: {gramps}\n  saga:   {saga}"));
        }
    }
    report("calendar menu", &failures);
}

#[test]
fn calendar_styles_match_gramps() {
    let record = fixture("calendar.json");
    let mut sheet = StyleSheet::new();
    class().make_default_style(&mut sheet);
    let mut para = serde_json::Map::new();
    for name in sheet.get_paragraph_style_names() {
        let p = sheet.get_paragraph_style(&name).unwrap();
        let f = p.get_font();
        para.insert(
            name,
            json!([
                f.get_type_face(),
                f.get_size(),
                f.get_bold(),
                f.get_italic(),
                p.get_alignment(),
                [
                    p.get_top_border(),
                    p.get_left_border(),
                    p.get_bottom_border(),
                    p.get_right_border()
                ],
                p.get_first_indent(),
                p.get_description()
            ]),
        );
    }
    let mut draw = serde_json::Map::new();
    for name in sheet.get_draw_style_names() {
        let g = sheet.get_draw_style(&name).unwrap();
        let (r, gr, b) = g.get_fill_color();
        draw.insert(
            name,
            json!([
                g.get_paragraph_style(),
                g.get_line_width(),
                [r, gr, b],
                g.get_shadow(),
                g.get_shadow_space()
            ]),
        );
    }
    // Gramps' borders of `CAL-Border` are `True`, and its sizes integers: compared as numbers.
    fn numbers(v: &Value) -> Value {
        match v {
            Value::Bool(b) => json!(i64::from(*b) as f64),
            Value::Number(n) => json!(n.as_f64().unwrap()),
            Value::Array(items) => Value::Array(items.iter().map(numbers).collect()),
            Value::Object(map) => {
                Value::Object(map.iter().map(|(k, v)| (k.clone(), numbers(v))).collect())
            }
            other => other.clone(),
        }
    }
    let mut failures = Vec::new();
    for (key, saga) in [("para", Value::Object(para)), ("draw", Value::Object(draw))] {
        let gramps = numbers(&record["styles"][key]);
        let saga = numbers(&saga);
        if gramps != saga {
            failures.push(format!("{key}\n  gramps: {gramps}\n  saga:   {saga}"));
        }
    }
    report("calendar styles", &failures);
}

#[test]
fn calendar_drawing_matches_gramps() {
    setup();
    let record = fixture("calendar.json");
    let db = example_db();
    let name_formats = tree_name_formats(&db.name_formats);
    let mut failures = Vec::new();
    for run in record["runs"].as_array().unwrap() {
        let name = run["name"].as_str().unwrap();
        let mut opts = options();
        for (key, value) in run["changes"].as_object().unwrap() {
            opts.menu.set_value(key, py_value(value));
        }
        let calendar = match calendarreport::run(db, &opts.menu, &name_formats) {
            Ok(calendar) => calendar,
            Err(err) => {
                failures.push(format!("{name}: {err}"));
                continue;
            }
        };
        let saga = calls(&calendar);
        let gramps = run["calls"].as_array().unwrap();
        let mut shown = 0;
        for (i, (g, s)) in gramps.iter().zip(&saga).enumerate() {
            if g != s && shown < 20 {
                failures.push(format!("{name}: call {i}\n  gramps: {g}\n  saga:   {s}"));
                shown += 1;
            }
        }
        if gramps.len() != saga.len() {
            failures.push(format!(
                "{name}: {} calls in Gramps, {} in Saga",
                gramps.len(),
                saga.len()
            ));
        }
    }
    report("calendar drawing", &failures);
}
