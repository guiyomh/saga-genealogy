//! The descendant trees (gramps/plugins/drawreport/descendtree.py) against Gramps, on what `port/tools/oracle/descendtree_fixture.py` recorded: the menus of both reports, and for each option set the canvas Gramps builds before drawing (boxes, levels, text, marks, lines, title, note).

mod common;

use common::{example_db, fixture, menu_json, option_json, report};
use saga_calc::pyvalue::PyValue;
use saga_reports::drawreport::chartstyle;
use saga_reports::drawreport::descendtree::{self, DescendTreeOptions};
use saga_reports::menu::Menu;
use saga_reports::report::options::ReportOptions;
use saga_reports::report::reportbase::tree_name_formats;
use serde_json::{Value, json};

fn options(report: &str) -> ReportOptions {
    let class = DescendTreeOptions {
        name: report.to_owned(),
    };
    let mut options = ReportOptions::menu_report(report, "Example", &class);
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
fn descendtree_menu_matches_gramps() {
    let record = fixture("descendtree.json");
    saga_db::clock::set_fixed(Some(1_775_692_800.0));
    let formats = tree_name_formats(&example_db().name_formats);
    saga_calc::display_name::displayer().set_name_format(&formats);
    let mut failures = Vec::new();
    for report_name in ["descend_chart", "family_descend_chart"] {
        let gramps = &record["options"][report_name];
        let mut opts = options(report_name);
        let saga = gramps_menu(&opts.menu);
        if gramps["initial"] != saga {
            failures.push(format!(
                "{report_name} initial\n  gramps: {}\n  saga:   {saga}",
                gramps["initial"]
            ));
        }
        let menu = &mut opts.menu;
        let avail =
            |menu: &Menu, name: &str| json!(menu.get_option_by_name(name).unwrap().get_available());
        let mut after = serde_json::Map::new();
        menu.set_value("show_parents", PyValue::Bool(true));
        after.insert(
            "title_items_parents".into(),
            option_json(
                "report_title",
                menu.get_option_by_name("report_title").unwrap(),
            )["items"]
                .clone(),
        );
        menu.set_value("inc_marr", PyValue::Bool(false));
        after.insert("marr_disp_available".into(), avail(menu, "marr_disp"));
        menu.set_value("inc_note", PyValue::Bool(true));
        after.insert("note_place_available".into(), avail(menu, "note_place"));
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
                    "{report_name} {key}\n  gramps: {}\n  saga:   {saga}",
                    gramps["after"][&key]
                ));
            }
        }
    }
    report("descendant tree menu", &failures);
}

#[test]
fn descendtree_canvas_matches_gramps() {
    let record = fixture("descendtree.json");
    let db = example_db();
    let name_formats = tree_name_formats(&db.name_formats);
    saga_calc::display_name::displayer().set_name_format(&name_formats);
    saga_db::clock::set_fixed(Some(1_775_692_800.0));
    let mut failures = Vec::new();
    for run in record["runs"].as_array().unwrap() {
        let name = run["name"].as_str().unwrap();
        let report_name = run["report"].as_str().unwrap();
        let mut opts = options(report_name);
        for (key, value) in run["changes"].as_object().unwrap() {
            opts.menu.set_value(key, py_value(value));
        }
        let (canvas, chart) =
            match descendtree::run(report_name, db, &opts.menu, &name_formats, &|_| None) {
                Ok(result) => result,
                Err(err) => {
                    failures.push(format!("{name}: {err}"));
                    continue;
                }
            };
        // Saga's drawing: no two boxes overlap.
        let theme = saga_chart::style::Theme::classique_saga();
        let rects =
            saga_chart::tree::layout(&chart, &theme, saga_chart::tree::Spacing::of(&theme, 1.0));
        for (i, a) in rects.iter().enumerate() {
            if let Some(j) = rects[i + 1..].iter().position(|b| a.overlaps(b)) {
                failures.push(format!("{name}: box {i} overlaps box {}", i + 1 + j));
                break;
            }
        }
        let boxes: Vec<Value> = canvas
            .boxes
            .iter()
            .map(|b| {
                json!({
                    "boxstr": b.boxstr,
                    "level": b.level,
                    "text": b.text,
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
    report("descendant tree canvas", &failures);
}
