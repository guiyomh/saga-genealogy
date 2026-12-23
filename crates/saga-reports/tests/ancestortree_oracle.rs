//! The ancestor tree (gramps/plugins/drawreport/ancestortree.py) against Gramps, on what `port/tools/oracle/ancestortree_fixture.py` recorded: the report's menu, and for each option set the canvas Gramps builds before drawing (boxes, levels, text, index numbers, marks, lines, title, note).

mod common;

use common::{example_db, fixture, menu_json, option_json, py_json, report};
use saga_calc::pyvalue::PyValue;
use saga_reports::drawreport::ancestortree::{self, AncestorTreeOptions};
use saga_reports::drawreport::chartstyle;
use saga_reports::menu::Menu;
use saga_reports::report::options::ReportOptions;
use saga_reports::report::reportbase::tree_name_formats;
use serde_json::{Value, json};

fn options() -> ReportOptions {
    let class = AncestorTreeOptions {
        name: "ancestor_chart".to_owned(),
    };
    let mut options = ReportOptions::menu_report("ancestor_chart", "Example", &class);
    common::gramps_letters(&mut options.menu);
    options
}

/// The menu without Saga's chart style options, which Gramps does not have.
fn gramps_menu(menu: &Menu) -> Value {
    let mut value = menu_json(menu);
    value
        .as_array_mut()
        .unwrap()
        .retain(|c| c["category"] != chartstyle::CATEGORY);
    value
}

fn py_value(value: &Value) -> PyValue {
    match value {
        Value::Bool(b) => PyValue::Bool(*b),
        Value::Number(n) if n.is_i64() => PyValue::Int(n.as_i64().unwrap()),
        Value::Number(n) => PyValue::Float(n.as_f64().unwrap()),
        Value::String(s) => PyValue::Str(s.clone()),
        Value::Array(items) => PyValue::List(items.iter().map(py_value).collect()),
        _ => PyValue::None,
    }
}

#[test]
fn ancestortree_menu_matches_gramps() {
    let record = fixture("ancestortree.json");
    let gramps = &record["options"];
    // As the oracle: the clock fixed, and the tree's name formats given to the name displayer, as Gramps' XML import does.
    saga_db::clock::set_fixed(Some(1_775_692_800.0));
    let formats = tree_name_formats(&example_db().name_formats);
    saga_calc::display_name::displayer().set_name_format(&formats);
    let mut failures = Vec::new();
    let mut opts = options();
    let saga = gramps_menu(&opts.menu);
    if gramps["initial"] != saga {
        failures.push(format!(
            "initial\n  gramps: {}\n  saga:   {saga}",
            gramps["initial"]
        ));
    }
    let menu = &mut opts.menu;
    let items = |menu: &Menu, name: &str| {
        let o = option_json(name, menu.get_option_by_name(name).unwrap());
        o["items"].clone()
    };
    let mut after = serde_json::Map::new();
    menu.set_value("maxgen", PyValue::Int(3));
    after.insert("fill_out_items_maxgen_3".into(), items(menu, "fill_out"));
    menu.set_value("fill_out", PyValue::Int(2));
    menu.set_value("maxgen", PyValue::Int(2));
    after.insert(
        "fill_out_after_maxgen_2".into(),
        json!([
            py_json(menu.get_option_by_name("fill_out").unwrap().get_value()),
            items(menu, "fill_out")
        ]),
    );
    let avail =
        |menu: &Menu, name: &str| json!(menu.get_option_by_name(name).unwrap().get_available());
    menu.set_value("inc_marr", PyValue::Bool(true));
    after.insert("marr_disp_available".into(), avail(menu, "marr_disp"));
    menu.set_value("inc_note", PyValue::Bool(true));
    after.insert("note_place_available".into(), avail(menu, "note_place"));
    menu.set_value("show_idx", PyValue::Bool(true));
    after.insert("start_idx_available".into(), avail(menu, "start_idx"));
    menu.set_value("scale_tree", PyValue::Int(2));
    after.insert(
        "inc_blank_available_scale_2".into(),
        avail(menu, "inc_blank"),
    );
    menu.set_value("scale_tree", PyValue::Int(0));
    menu.set_value("resize_page", PyValue::Bool(true));
    after.insert(
        "inc_blank_available_resize".into(),
        avail(menu, "inc_blank"),
    );
    for (key, saga) in after {
        if gramps["after"][&key] != saga {
            failures.push(format!(
                "{key}\n  gramps: {}\n  saga:   {saga}",
                gramps["after"][&key]
            ));
        }
    }
    report("ancestor tree menu", &failures);
}

#[test]
fn ancestortree_canvas_matches_gramps() {
    let record = fixture("ancestortree.json");
    let db = example_db();
    let name_formats = tree_name_formats(&db.name_formats);
    saga_calc::display_name::displayer().set_name_format(&name_formats);
    saga_db::clock::set_fixed(Some(1_775_692_800.0));
    let mut failures = Vec::new();
    for run in record["runs"].as_array().unwrap() {
        let name = run["name"].as_str().unwrap();
        let mut opts = options();
        for (key, value) in run["changes"].as_object().unwrap() {
            opts.menu.set_value(key, py_value(value));
        }
        let (canvas, _chart) = match ancestortree::run(db, &opts.menu, &name_formats, &|_| None) {
            Ok(result) => result,
            Err(err) => {
                failures.push(format!("{name}: {err}"));
                continue;
            }
        };
        let boxes: Vec<Value> = canvas
            .boxes
            .iter()
            .map(|b| {
                json!({
                    "boxstr": b.boxstr,
                    "level": b.level,
                    "text": b.text,
                    "idx": b.idx,
                    "mark": b.mark.as_ref().map(|m| json!([m.key, m.r#type, m.level])),
                    "line_to": b.line_to,
                })
            })
            .collect();
        for (i, (g, s)) in run["boxes"]
            .as_array()
            .unwrap()
            .iter()
            .zip(&boxes)
            .enumerate()
        {
            if g != s {
                failures.push(format!("{name}: box {i}\n  gramps: {g}\n  saga:   {s}"));
            }
        }
        if run["boxes"].as_array().unwrap().len() != boxes.len() {
            failures.push(format!(
                "{name}: {} boxes in Gramps, {} in Saga",
                run["boxes"].as_array().unwrap().len(),
                boxes.len()
            ));
        }
        let lines: Vec<Value> = canvas
            .lines
            .iter()
            .map(|l| json!({"start": l.start, "end": l.end}))
            .collect();
        if run["lines"] != json!(lines) {
            failures.push(format!(
                "{name}: lines\n  gramps: {}\n  saga:   {}",
                run["lines"],
                json!(lines)
            ));
        }
        let title = json!({"class": canvas.title.class, "text": canvas.title.text, "mark_text": canvas.title.mark_text});
        if run["title"] != title {
            failures.push(format!(
                "{name}: title\n  gramps: {}\n  saga:   {title}",
                run["title"]
            ));
        }
        let note = canvas
            .note
            .as_ref()
            .map(|(text, place)| json!({"text": text, "place": place}));
        if run["note"] != json!(note) {
            failures.push(format!(
                "{name}: note\n  gramps: {}\n  saga:   {}",
                run["note"],
                json!(note)
            ));
        }
    }
    report("ancestor tree canvas", &failures);
}
