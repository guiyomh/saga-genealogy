//! The timeline chart (gramps/plugins/drawreport/timeline.py) against Gramps, on what `port/tools/oracle/timeline_fixture.py` recorded: the menu and what its handlers change, and for each option set the drawing calls of `write_report` without their coordinates (the titles, the grid's columns and year labels, each name with its mark, and the years of each marker and life line), page by page.

mod common;

use std::rc::Rc;

use common::{example_db, fixture, menu_json, option_json, report};
use saga_calc::pyvalue::PyValue;
use saga_reports::docgen::textdoc::IndexMark;
use saga_reports::drawreport::timeline::{self, TimeLine, TimeLineOptions};
use saga_reports::menu::Menu;
use saga_reports::report::options::ReportOptions;
use saga_reports::report::reportbase::tree_name_formats;
use serde_json::{Value, json};

fn options() -> ReportOptions {
    let db = example_db();
    let class = TimeLineOptions::new(Rc::new(move |gid: &str| {
        db.get_person_from_gramps_id(gid).ok().flatten()
    }));
    ReportOptions::menu_report("timeline", "Example", &class)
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

fn mark(m: Option<&IndexMark>) -> Value {
    m.map_or(Value::Null, |m| json!([m.key, m.r#type, m.level]))
}

/// The menu's states after its handlers fire, as the oracle records them.
fn menu_after(menu: &mut Menu) -> serde_json::Map<String, Value> {
    let avail =
        |menu: &Menu, name: &str| json!(menu.get_option_by_name(name).unwrap().get_available());
    let filter = |menu: &Menu| option_json("filter", menu.get_option_by_name("filter").unwrap());
    let mut after = serde_json::Map::new();
    menu.set_value("filter", PyValue::Int(1));
    after.insert("pid_available_filter_1".into(), avail(menu, "pid"));
    menu.set_value("filter", PyValue::Int(0));
    after.insert("pid_available_filter_0".into(), avail(menu, "pid"));
    menu.set_value("filter", PyValue::Int(4));
    after.insert("pid_available_filter_4".into(), avail(menu, "pid"));
    menu.set_value("pid", PyValue::Str("I0044".into()));
    after.insert("filter_pid_I0044".into(), filter(menu));
    menu.set_value("name_format", PyValue::Int(2));
    after.insert("filter_name_format_2".into(), filter(menu));
    menu.set_value("pid", PyValue::Str("I9999".into()));
    after.insert("filter_pid_unknown".into(), filter(menu));
    menu.set_value("living_people", PyValue::Int(0));
    after.insert(
        "years_past_death_available_living_0".into(),
        avail(menu, "years_past_death"),
    );
    after
}

/// The calls Gramps makes for the model, `rows_per_page` people to a page (Gramps' layout, taken from the fixture): on each page the titles, the grid and the year labels (or the heading without dates), then for each person the name, the birth marker, the death marker and the life line.
fn replay(tl: &TimeLine, rows_per_page: Option<usize>) -> Vec<Value> {
    let mut calls = Vec::new();
    let grid = |calls: &mut Vec<Value>, toc: bool| {
        calls.push(json!([
            "center_text",
            "TLG-title",
            tl.title,
            mark(toc.then_some(&tl.mark))
        ]));
        calls.push(json!(["center_text", "TLG-title", tl.filter_name, null]));
        calls.push(json!(["center_text", "TLG-title", tl.living_desc, null]));
        for column in 0..6 {
            calls.push(json!(["draw_line", "TLG-grid", column]));
        }
        for column in &tl.columns {
            calls.push(json!([
                "center_text",
                "TLG-label",
                column.label,
                null,
                column.year
            ]));
        }
        if let Some(heading) = &tl.no_date_heading {
            calls.push(json!(["center_text", "TLG-label", heading, null]));
        }
    };
    calls.push(json!(["start_page"]));
    grid(&mut calls, true);
    let per_page = rows_per_page.unwrap_or(usize::MAX);
    for (i, row) in tl.rows.iter().enumerate() {
        calls.push(json!([
            "draw_text",
            "TLG-text",
            row.name,
            mark(row.mark.as_ref())
        ]));
        if let Some(birth) = row.birth {
            calls.push(json!(["draw_path", "TLG-line", birth]));
        }
        if let Some(death) = row.death {
            calls.push(json!(["draw_path", "TLG-solid", death]));
        }
        if let (Some(birth), Some(death)) = (row.birth, row.death) {
            assert!(row.life_line());
            calls.push(json!(["draw_line", "open", birth, death]));
        }
        if (i + 1) % per_page == 0 && i + 1 != tl.rows.len() {
            calls.push(json!(["end_page"]));
            calls.push(json!(["start_page"]));
            grid(&mut calls, false);
        }
    }
    calls.push(json!(["end_page"]));
    calls
}

#[test]
fn timeline_menu_matches_gramps() {
    let record = fixture("timeline.json");
    let gramps = &record["options"];
    setup();
    let mut failures = Vec::new();
    let mut opts = options();
    let saga = menu_json(&opts.menu);
    let (g_cats, s_cats) = (
        gramps["initial"].as_array().unwrap(),
        saga.as_array().unwrap(),
    );
    if g_cats.len() != s_cats.len() {
        failures.push(format!(
            "{} categories in Gramps, {} in Saga",
            g_cats.len(),
            s_cats.len()
        ));
    }
    for (g, s) in g_cats.iter().zip(s_cats) {
        if g["category"] != s["category"] {
            failures.push(format!("category {} / {}", g["category"], s["category"]));
        }
        let (g_opts, s_opts) = (
            g["options"].as_array().unwrap(),
            s["options"].as_array().unwrap(),
        );
        if g_opts.len() != s_opts.len() {
            failures.push(format!(
                "{}: {} options in Gramps, {} in Saga",
                g["category"],
                g_opts.len(),
                s_opts.len()
            ));
        }
        for (go, so) in g_opts.iter().zip(s_opts) {
            if go != so {
                failures.push(format!("option\n  gramps: {go}\n  saga:   {so}"));
            }
        }
    }
    let after = menu_after(&mut opts.menu);
    if gramps["after"].as_object().unwrap().len() != after.len() {
        failures.push("the states after changes differ in number".to_owned());
    }
    for (key, saga) in after {
        if gramps["after"][&key] != saga {
            failures.push(format!(
                "{key}\n  gramps: {}\n  saga:   {saga}",
                gramps["after"][&key]
            ));
        }
    }
    report("timeline menu", &failures);
}

#[test]
fn timeline_drawing_matches_gramps() {
    let record = fixture("timeline.json");
    let db = example_db();
    let name_formats = tree_name_formats(&db.name_formats);
    setup();
    let mut failures = Vec::new();
    for run in record["runs"].as_array().unwrap() {
        let name = run["name"].as_str().unwrap();
        let mut opts = options();
        for (key, value) in run["changes"].as_object().unwrap() {
            opts.menu.set_value(key, py_value(value));
        }
        let tl = match timeline::run(db, &opts.menu, &name_formats) {
            Ok(tl) => tl,
            Err(err) => {
                failures.push(format!("{name}: {err}"));
                continue;
            }
        };
        if tl.range.is_some() == tl.no_date_heading.is_some()
            || tl.columns.len() != if tl.range.is_some() { 6 } else { 0 }
        {
            failures.push(format!(
                "{name}: range {:?}, columns {:?}",
                tl.range, tl.columns
            ));
        }
        let per_page = run["rows_per_page"].as_u64().map(|n| n as usize);
        let calls = replay(&tl, per_page);
        let gramps = run["calls"].as_array().unwrap();
        let mut shown = 0;
        for (i, (g, s)) in gramps.iter().zip(&calls).enumerate() {
            if g != s {
                shown += 1;
                if shown <= 20 {
                    failures.push(format!("{name}: call {i}\n  gramps: {g}\n  saga:   {s}"));
                }
            }
        }
        if shown > 20 {
            failures.push(format!("{name}: {} more different calls", shown - 20));
        }
        if gramps.len() != calls.len() {
            failures.push(format!(
                "{name}: {} calls in Gramps, {} in Saga",
                gramps.len(),
                calls.len()
            ));
        }
    }
    report("timeline drawing", &failures);
}
