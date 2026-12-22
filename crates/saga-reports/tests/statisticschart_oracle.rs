//! The statistics charts (gramps/plugins/drawreport/statisticschart.py) against Gramps, on what `port/tools/oracle/statisticschart_fixture.py` recorded: the menu and what its handlers change, and for each option set the drawing calls of `write_report` without their coordinates (the page starts, the titles and their marks, each wedge, box and text with its style).

mod common;

use std::rc::Rc;

use common::{example_db, fixture, menu_json, option_json, report};
use saga_calc::pyvalue::PyValue;
use saga_reports::drawreport::statisticschart::{
    self, ChartKind, Statistics, StatisticsChartOptions,
};
use saga_reports::menu::Menu;
use saga_reports::report::options::ReportOptions;
use saga_reports::report::reportbase::tree_name_formats;
use saga_reports::report::utils::pt2cm;
use serde_json::{Value, json};

/// The usable height of A4 portrait with Gramps' default margins of 2.54 cm, as the fixture's document.
const USABLE_HEIGHT: f64 = 29.7 - 2.0 * 2.54;

fn options() -> ReportOptions {
    let db = example_db();
    let class = StatisticsChartOptions::new(Rc::new(move |gid: &str| {
        db.get_person_from_gramps_id(gid).ok().flatten()
    }));
    ReportOptions::menu_report("statistics_chart", "Example", &class)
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

fn mark(m: &saga_reports::docgen::textdoc::IndexMark) -> Value {
    json!([m.key, m.r#type, m.level])
}

/// The calls `write_report` makes for these charts: the model replayed into Gramps' drawing, with the page breaks `output_barchart` makes on A4.
fn replay(stats: &Statistics) -> Vec<Value> {
    let mut calls = Vec::new();
    let title_size = pt2cm(14.0);
    let row_h = pt2cm(10.0);
    let max_y = USABLE_HEIGHT - row_h;
    let pad = row_h * 0.5;
    for (i, chart) in stats.charts.iter().enumerate() {
        calls.push(json!(["start_page"]));
        if i == 0 {
            calls.push(json!(["draw_text", "SC-title", "", mark(&stats.toc_mark)]));
        }
        calls.push(json!([
            "center_text",
            "SC-title",
            chart.heading,
            mark(&chart.mark)
        ]));
        calls.push(json!(["center_text", "SC-title", chart.filter_name, null]));
        calls.push(json!(["center_text", "SC-title", chart.living_desc, null]));
        match chart.kind {
            ChartKind::Pie => {
                for index in 0..chart.items.len() {
                    calls.push(json!(["draw_path", chart.item_style(index)]));
                }
                calls.push(json!(["draw_text", "SC-legend", chart.legend_title, null]));
                for (index, item) in chart.items.iter().enumerate() {
                    calls.push(json!(["draw_box", chart.item_style(index), ""]));
                    calls.push(json!(["draw_text", "SC-legend", item.label, null]));
                }
            }
            ChartKind::Bar => {
                let mut yoffset = 3.0 * title_size + row_h + pad;
                calls.push(json!(["draw_text", "SC-text", chart.legend_title, null]));
                for (index, item) in chart.items.iter().enumerate() {
                    yoffset += row_h + pad;
                    if yoffset > max_y {
                        calls.push(json!(["end_page"]));
                        calls.push(json!(["start_page"]));
                        yoffset = 0.0;
                    }
                    calls.push(json!(["draw_box", chart.item_style(index), ""]));
                    calls.push(json!(["draw_text", "SC-text", item.label, null]));
                }
            }
        }
        calls.push(json!(["end_page"]));
    }
    calls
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

#[test]
fn statisticschart_menu_matches_gramps() {
    let record = fixture("statisticschart.json");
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
    report("statistics chart menu", &failures);
}

#[test]
fn statisticschart_drawing_matches_gramps() {
    let record = fixture("statisticschart.json");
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
        let stats = match statisticschart::run(db, &opts.menu, &name_formats) {
            Ok(stats) => stats,
            Err(err) => {
                failures.push(format!("{name}: {err}"));
                continue;
            }
        };
        let calls = replay(&stats);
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
    report("statistics chart drawing", &failures);
}
