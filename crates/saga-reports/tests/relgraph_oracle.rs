//! The relationship graph (gramps/plugins/graph/gvrelgraph.py) against Gramps, on what `port/tools/oracle/relgraph_fixture.py` recorded: the report's menu with the Graphviz options and what its handlers change, and for each option set the calls Gramps makes on its `GVDoc`.

mod common;

use std::rc::Rc;

use common::{example_db, fixture, menu_json, option_json, report, without_signs};
use saga_calc::pyvalue::PyValue;
use saga_model::mediaref::Rect;
use saga_reports::docgen::graphdoc::{GVOptions, RecordingGvDoc};
use saga_reports::graph::relgraph::{self, RelGraphOptions};
use saga_reports::menu::Menu;
use saga_reports::report::options::ReportOptions;
use saga_reports::report::reportbase::tree_name_formats;
use serde_json::{Value, json};

/// The report's options on example.gramps, with the Graphviz options the command line adds (`CommandLineReport.__init__`).
fn options() -> ReportOptions {
    let db = example_db();
    let class = RelGraphOptions::new(Rc::new(move |gid: &str| {
        db.get_person_from_saga_id(gid).ok().flatten()
    }));
    let mut options = ReportOptions::menu_report("rel_graph", "Example", &class);
    GVOptions.add_menu_options(&mut options.menu);
    options
}

/// The oracle's stand-in for the thumbnails: the media file relative to the repository, then `?` and Python's `str` of the region.
fn thumbnail(path: &str, rect: Option<Rect>) -> String {
    let extra = rect
        .map(|[a, b, c, d]| format!("?({a}, {b}, {c}, {d})"))
        .unwrap_or_default();
    format!("thumb:upstream/example/gramps/{path}{extra}")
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
    menu.set_value("increlname", PyValue::Bool(true));
    after.insert(
        "advrelinfo_available_relships".into(),
        avail(menu, "advrelinfo"),
    );
    after.insert("pid_available_relships_filter_0".into(), avail(menu, "pid"));
    menu.set_value("filter", PyValue::Int(4));
    menu.set_value("increlname", PyValue::Bool(false));
    after.insert(
        "advrelinfo_available_no_relships".into(),
        avail(menu, "advrelinfo"),
    );
    after.insert(
        "pid_available_no_relships_filter_4".into(),
        avail(menu, "pid"),
    );
    menu.set_value("includeImages", PyValue::Bool(true));
    after.insert(
        "imageOnTheSide_available_images".into(),
        avail(menu, "imageOnTheSide"),
    );
    menu.set_value("includeImages", PyValue::Bool(false));
    after.insert(
        "imageOnTheSide_available_no_images".into(),
        avail(menu, "imageOnTheSide"),
    );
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
fn relgraph_menu_matches_gramps() {
    let record = fixture("relgraph.json");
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
    report("relgraph menu", &failures);
}

#[test]
fn relgraph_calls_match_gramps() {
    let record = fixture("relgraph.json");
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
        if let Err(err) = relgraph::run(db, &opts.menu, &name_formats, &thumbnail, &mut doc) {
            failures.push(format!("{name}: {err}"));
            continue;
        }
        let gramps = run["calls"].as_array().unwrap();
        let mut shown = 0;
        for (i, (g, s)) in gramps.iter().zip(&doc.calls).enumerate() {
            if *g != without_signs(s) {
                shown += 1;
                if shown <= 20 {
                    failures.push(format!("{name}: call {i}\n  gramps: {g}\n  saga:   {s}"));
                }
            }
        }
        if shown > 20 {
            failures.push(format!("{name}: {} more different calls", shown - 20));
        }
        if gramps.len() != doc.calls.len() {
            failures.push(format!(
                "{name}: {} calls in Gramps, {} in Saga",
                gramps.len(),
                doc.calls.len()
            ));
        }
    }
    report("relgraph calls", &failures);
}
