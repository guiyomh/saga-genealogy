//! The hourglass graph (gramps/plugins/graph/gvhourglass.py) and the graph options (gramps/gen/plug/docgen/graphdoc.py) against Gramps, on what `port/tools/oracle/hourglass_fixture.py` recorded: the report's menu with the Graphviz options, and for each option set the calls Gramps makes on its `GVDoc`.

mod common;

use common::{example_db, fixture, menu_json, report};
use saga_calc::pyvalue::PyValue;
use saga_reports::docgen::graphdoc::{GVOptions, RecordingGvDoc};
use saga_reports::graph::hourglass::{self, HourGlassOptions};
use saga_reports::menu::Menu;
use saga_reports::report::options::ReportOptions;
use saga_reports::report::reportbase::tree_name_formats;
use serde_json::{Value, json};

/// The report's options, with the Graphviz options the command line adds (`CommandLineReport.__init__`).
fn options() -> ReportOptions {
    let mut options = ReportOptions::menu_report("hourglass_graph", "Example", &HourGlassOptions);
    GVOptions.add_menu_options(&mut options.menu);
    options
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

fn setup() {
    // As the oracle: the clock fixed, and the tree's name formats given to the name displayer, as Gramps' XML import does.
    saga_db::clock::set_fixed(Some(1_775_692_800.0));
    let formats = tree_name_formats(&example_db().name_formats);
    saga_calc::display_name::displayer().set_name_format(&formats);
}

#[test]
fn hourglass_menu_matches_gramps() {
    let record = fixture("hourglass.json");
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
    let menu = &mut opts.menu;
    let avail =
        |menu: &Menu, name: &str| json!(menu.get_option_by_name(name).unwrap().get_available());
    let mut after = serde_json::Map::new();
    menu.set_value("h_pages", PyValue::Int(2));
    after.insert("page_dir_available_h_2".into(), avail(menu, "page_dir"));
    menu.set_value("h_pages", PyValue::Int(1));
    after.insert("page_dir_available_h_1".into(), avail(menu, "page_dir"));
    menu.set_value("v_pages", PyValue::Int(3));
    after.insert("page_dir_available_v_3".into(), avail(menu, "page_dir"));
    menu.set_value("living_people", PyValue::Int(0));
    after.insert(
        "years_past_death_available_living_0".into(),
        avail(menu, "years_past_death"),
    );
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
    report("hourglass menu", &failures);
}

/// The calls of Saga that Gramps does not make are the spouses going down, which it leaves out: the node of a parent of a family met, and their link to it. A parent met later as a descendant has the link already.
fn without_spouses(calls: &[Value], gramps: &[Value]) -> Vec<Value> {
    let db = example_db();
    let is_parent = |id: &str, family: &str| {
        let family = db.get_family_from_saga_id(family).unwrap();
        let person = db.get_person_from_saga_id(id).unwrap();
        family.zip(person).is_some_and(|(family, person)| {
            [family.father_handle, family.mother_handle].contains(&person.handle)
        })
    };
    let text = |call: &Value, place: usize| call[place].as_str().unwrap_or_default().to_owned();
    let mut early = Vec::new();
    let mut kept = Vec::new();
    let mut calls = calls.iter().peekable();
    let mut family = String::new();
    for expected in gramps {
        while let Some(call) = calls.peek() {
            if *call == expected {
                kept.push(expected.clone());
                calls.next();
                break;
            }
            if early.contains(&expected) {
                kept.push(expected.clone());
                break;
            }
            let spouse = match call[0].as_str() {
                Some("add_node") => is_parent(&text(call, 1), &family),
                // Once: a link made twice is a mistake.
                Some("add_link") => {
                    is_parent(&text(call, 1), &text(call, 2))
                        && !kept.contains(*call)
                        && !early.contains(call)
                }
                _ => false,
            };
            if !spouse {
                kept.push((*call).clone());
                calls.next();
                break;
            }
            early.extend((call[0] == "add_link").then_some(*call));
            calls.next();
        }
        if expected[0] == "add_link" {
            family = text(expected, 2);
        }
    }
    let left = calls.filter(|call| !early.contains(call));
    kept.extend(left.cloned());
    kept
}

#[test]
fn hourglass_calls_match_gramps() {
    let record = fixture("hourglass.json");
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
        let mut doc = RecordingGvDoc::new();
        if let Err(err) = hourglass::run(db, &opts.menu, &name_formats, &mut doc) {
            failures.push(format!("{name}: {err}"));
            continue;
        }
        let gramps = run["calls"].as_array().unwrap();
        let calls = without_spouses(&doc.calls, gramps);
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
    report("hourglass calls", &failures);
}

/// Saga's drawing of every run: the centre person at the root, the spouses of the descendants beside them, the ancestors on the mirrored side and the descendants on the other, one box per node, and no two boxes overlapping.
#[test]
fn hourglass_chart_has_two_halves() {
    let record = fixture("hourglass.json");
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
        let mut graph = saga_reports::graph::GraphCollector::default();
        hourglass::run(db, &opts.menu, &name_formats, &mut graph).unwrap();
        let chart = hourglass::graph_chart(&graph, db, &opts.menu);
        // A node added twice (a family met again in pedigree collapse) is one box, as in Graphviz. Saga adds the spouses going down, each beside a descendant.
        let calls = run["calls"].as_array().unwrap().iter();
        let nodes: std::collections::HashSet<&str> = calls
            .filter(|c| c[0] == "add_node")
            .map(|c| c[1].as_str().unwrap())
            .collect();
        let boxes = chart.boxes.iter().filter(|one| one.attach.is_none());
        let boxes: Vec<&str> = boxes.map(|one| one.id.as_str()).collect();
        if boxes.len() != nodes.len() || !boxes.iter().all(|id| nodes.contains(id)) {
            failures.push(format!(
                "{name}: {} boxes for {} nodes",
                boxes.len(),
                nodes.len()
            ));
        }
        let centre = run["changes"]["pid"].as_str().unwrap();
        if chart.boxes[0].id != centre || chart.boxes[0].column != 0 || chart.boxes[0].mirrored {
            failures.push(format!("{name}: the centre person is not the root"));
        }
        // The first ancestor family is mirrored, the first descendant family is not.
        for call in run["calls"].as_array().unwrap() {
            if call[0] == "add_link" && call[3] != "invis" {
                let (a, b) = (call[1].as_str().unwrap(), call[2].as_str().unwrap());
                let at = |id: &str| chart.boxes.iter().find(|x| x.id == id).unwrap();
                if b == centre && !at(a).mirrored {
                    failures.push(format!("{name}: the parents' family {a} is not mirrored"));
                }
                if a == centre && at(b).mirrored {
                    failures.push(format!("{name}: the family {b} is mirrored"));
                }
            }
        }
        let theme = saga_chart::style::Theme::classique_saga();
        let rects =
            saga_chart::tree::layout(&chart, &theme, saga_chart::tree::Spacing::of(&theme, 1.0));
        'overlap: for (i, a) in rects.iter().enumerate() {
            for (j, b) in rects.iter().enumerate().skip(i + 1) {
                if a.overlaps(b) {
                    failures.push(format!("{name}: box {i} overlaps box {j}"));
                    break 'overlap;
                }
            }
        }
    }
    report("hourglass chart", &failures);
}
