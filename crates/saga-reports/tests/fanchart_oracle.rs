//! The fan chart (gramps/plugins/drawreport/fanchart.py) against Gramps, on what `port/tools/oracle/fanchart_fixture.py` recorded: the menu, and for each option set the drawing calls of `write_report` without their coordinates (the title and its mark, each wedge drawn, each text with its lines, angle and mark).

mod common;

use common::{example_db, fixture, menu_json, report};
use saga_calc::pyvalue::PyValue;
use saga_reports::drawreport::chartstyle;
use saga_reports::drawreport::fanchart::{self, FanChartOptions};
use saga_reports::report::options::ReportOptions;
use saga_reports::report::reportbase::tree_name_formats;
use serde_json::{Value, json};

/// A4 portrait with Gramps' default margins of 2.54 cm, as the fixture's document.
const USABLE: (f64, f64) = (21.0 - 2.0 * 2.54, 29.7 - 2.0 * 2.54);

fn options() -> ReportOptions {
    ReportOptions::menu_report("fan_chart", "Example", &FanChartOptions)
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

fn mark(m: &Option<saga_reports::docgen::textdoc::IndexMark>) -> Value {
    m.as_ref()
        .map_or(Value::Null, |m| json!([m.key, m.r#type, m.level]))
}

/// Gramps' angles, recorded rounded to nine decimals, compared to a millionth of a degree.
fn same(gramps: &Value, saga: &Value) -> bool {
    match (gramps, saga) {
        (Value::Number(g), Value::Number(s)) => {
            (g.as_f64().unwrap() - s.as_f64().unwrap()).abs() < 1e-6
        }
        (Value::Array(g), Value::Array(s)) => {
            g.len() == s.len() && g.iter().zip(s).all(|(g, s)| same(g, s))
        }
        _ => gramps == saga,
    }
}

#[test]
fn fanchart_menu_matches_gramps() {
    let record = fixture("fanchart.json");
    saga_db::clock::set_fixed(Some(1_775_692_800.0));
    let mut saga = menu_json(&options().menu);
    saga.as_array_mut()
        .unwrap()
        .retain(|c| c["category"] != chartstyle::CATEGORY);
    let gramps = &record["options"]["initial"];
    let failures = if *gramps == saga {
        Vec::new()
    } else {
        vec![format!("initial\n  gramps: {gramps}\n  saga:   {saga}")]
    };
    report("fan chart menu", &failures);
}

#[test]
fn fanchart_drawing_matches_gramps() {
    let record = fixture("fanchart.json");
    let db = example_db();
    let name_formats = tree_name_formats(&db.name_formats);
    saga_calc::display_name::displayer().set_name_format(&name_formats);
    saga_db::clock::set_fixed(Some(1_775_692_800.0));
    let theme = saga_chart::style::Theme::eventail();
    let mut failures = Vec::new();
    for run in record["runs"].as_array().unwrap() {
        let name = run["name"].as_str().unwrap();
        let mut opts = options();
        for (key, value) in run["changes"].as_object().unwrap() {
            opts.menu.set_value(key, py_value(value));
        }
        let two_lines = run["title_two_lines"].as_bool().unwrap();
        let fan = match fanchart::run(db, &opts.menu, &name_formats, USABLE, &|_| two_lines) {
            Ok(fan) => fan,
            Err(err) => {
                failures.push(format!("{name}: {err}"));
                continue;
            }
        };
        let mut calls = vec![json!(["start_page"])];
        if let Some((title, m)) = &fan.title {
            calls.push(json!([
                "center_text",
                "FC-Graphic-title",
                title,
                mark(&Some(m.clone()))
            ]));
        }
        for w in &fan.wedges {
            if w.drawn {
                calls.push(json!(["draw_path", w.style]));
            }
            if w.handle.is_some() {
                calls.push(json!([
                    "rotate_text",
                    w.style,
                    w.text,
                    w.text_angle,
                    mark(&w.mark)
                ]));
            }
        }
        calls.push(json!(["end_page"]));
        let gramps = run["calls"].as_array().unwrap();
        for (i, (g, s)) in gramps.iter().zip(&calls).enumerate() {
            if !same(g, s) {
                failures.push(format!("{name}: call {i}\n  gramps: {g}\n  saga:   {s}"));
            }
        }
        if gramps.len() != calls.len() {
            failures.push(format!(
                "{name}: {} calls in Gramps, {} in Saga",
                gramps.len(),
                calls.len()
            ));
        }
        // Saga's drawing: a text for each wedge, at most of the theme's size.
        let chart = fanchart::chart(&fan, &opts.menu, None);
        let sizes: Vec<f32> = saga_chart::fan::text_layouts(&chart, &theme, 20.0)
            .into_iter()
            .map(|(_, size)| size)
            .collect();
        if sizes.len() != chart.wedges.len() || sizes.iter().any(|s| *s > theme.typography.name.1) {
            failures.push(format!("{name}: text sizes {sizes:?}"));
        }
        let scene = saga_chart::fan::render(&chart, &theme, 20.0);
        if scene.width <= 0.0 || scene.height <= 0.0 {
            failures.push(format!("{name}: empty scene"));
        }
    }
    report("fan chart drawing", &failures);
}
