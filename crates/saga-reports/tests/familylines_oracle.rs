//! The family lines graph (gramps/plugins/graph/gvfamilylines.py) against Gramps, on what `port/tools/oracle/familylines_fixture.py` recorded: the report's menu with the Graphviz options, the availability its handlers set, and for each option set the calls Gramps makes on its `GVDoc`.

mod common;

use std::collections::BTreeMap;
use std::path::Path;

use common::{example_db, fixture, menu_json, report, without_signs};
use saga_calc::pyvalue::PyValue;
use saga_db::file::{FileEnv, media_path_full};
use saga_model::mediaref::Rect;
use saga_reports::docgen::graphdoc::{GVOptions, RecordingGvDoc};
use saga_reports::graph::familylines::{self, FamilyLinesOptions};
use saga_reports::menu::Menu;
use saga_reports::report::options::ReportOptions;
use saga_reports::report::reportbase::tree_name_formats;
use serde_json::{Value, json};

/// The report's options, with the Graphviz options the command line adds (`CommandLineReport.__init__`).
fn options() -> ReportOptions {
    let mut options =
        ReportOptions::menu_report("familylines_graph", "Example", &FamilyLinesOptions);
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

/// The oracle's stand-in of `get_thumbnail_path`: its arguments, the media file relative to upstream/, as `media_path_full` gives it with `SAGA_RESOURCES` at upstream/.
fn thumbnail(path: &str, rectangle: Option<Rect>, size: i64) -> String {
    let upstream = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../upstream");
    let upstream = std::fs::canonicalize(upstream).unwrap();
    let upstream = saga_model::path::text(&upstream);
    let vars = BTreeMap::from([
        ("SAGA_RESOURCES".to_owned(), upstream.clone()),
        ("HOME".to_owned(), "/nonexistent".to_owned()),
    ]);
    let full = media_path_full(example_db(), path, None, &FileEnv::from_vars(vars)).unwrap();
    let relative = full
        .strip_prefix(&format!("{upstream}/"))
        .unwrap_or(&full)
        .to_owned();
    let rect = rectangle
        .map(|r| {
            r.iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(",")
        })
        .unwrap_or_default();
    format!("thumb:{relative}|{rect}|{size}")
}

#[test]
fn familylines_menu_matches_gramps() {
    let record = fixture("familylines.json");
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
    menu.set_value("limitparents", PyValue::Bool(true));
    after.insert(
        "maxparents_available_limit_on".into(),
        avail(menu, "maxparents"),
    );
    after.insert(
        "maxchildren_available_limit_parents_on".into(),
        avail(menu, "maxchildren"),
    );
    menu.set_value("limitchildren", PyValue::Bool(true));
    after.insert(
        "maxchildren_available_limit_on".into(),
        avail(menu, "maxchildren"),
    );
    menu.set_value("limitparents", PyValue::Bool(false));
    after.insert(
        "maxparents_available_limit_off".into(),
        avail(menu, "maxparents"),
    );
    menu.set_value("incimages", PyValue::Bool(false));
    after.insert(
        "imageonside_available_images_off".into(),
        avail(menu, "imageonside"),
    );
    after.insert(
        "imagesize_available_images_off".into(),
        avail(menu, "imagesize"),
    );
    menu.set_value("incimages", PyValue::Bool(true));
    after.insert(
        "imageonside_available_images_on".into(),
        avail(menu, "imageonside"),
    );
    menu.set_value("incdates", PyValue::Bool(false));
    after.insert(
        "justyears_available_dates_off".into(),
        avail(menu, "justyears"),
    );
    menu.set_value("incdates", PyValue::Bool(true));
    after.insert(
        "justyears_available_dates_on".into(),
        avail(menu, "justyears"),
    );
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
    report("familylines menu", &failures);
}

#[test]
fn familylines_calls_match_gramps() {
    let record = fixture("familylines.json");
    let db = example_db();
    let name_formats = tree_name_formats(&db.name_formats);
    setup();
    let mut failures = Vec::new();

    // Without people of interest, the report stops with an error.
    let opts = options();
    let mut doc = RecordingGvDoc::new();
    match familylines::run(db, &opts.menu, &name_formats, &thumbnail, &mut doc) {
        Err(err) => {
            let saga = json!(err.messages());
            if saga != record["empty_error"] {
                failures.push(format!(
                    "empty report\n  gramps: {}\n  saga:   {saga}",
                    record["empty_error"]
                ));
            }
        }
        Ok(()) => failures.push("empty report: no error".to_owned()),
    }

    for run in record["runs"].as_array().unwrap() {
        let name = run["name"].as_str().unwrap();
        let mut opts = options();
        for (key, value) in run["changes"].as_object().unwrap() {
            opts.menu.set_value(key, py_value(value));
        }
        let mut doc = RecordingGvDoc::new();
        if let Err(err) = familylines::run(db, &opts.menu, &name_formats, &thumbnail, &mut doc) {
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
    report("familylines calls", &failures);
}
