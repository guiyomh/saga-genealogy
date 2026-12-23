//! The Records report (gramps/plugins/textreport/recordsreport.py) and its records (gramps/plugins/lib/librecords.py) against Gramps, on what `port/tools/oracle/recordsreport_fixture.py` recorded: the menu, the default styles, and for each option set the calls the report makes and its plain text.

mod common;

use std::rc::Rc;
use std::sync::Arc;

use common::{
    compare_text_runs_on, example_db, fixture, menu_json, numbers, report, run_text_report,
};
use saga_calc::filters::{self, FilterList};
use saga_reports::docgen::StyleSheet;
use saga_reports::report::options::{OptionsClass, ReportOptions};
use saga_reports::textreport::recordsreport::{RecordsReportOptions, write_report};
use serde_json::Value;

fn options_class() -> RecordsReportOptions {
    let db = example_db();
    RecordsReportOptions::new(Rc::new(move |gid: &str| {
        db.get_person_from_gramps_id(gid).ok().flatten()
    }))
}

/// As the oracle: the clock fixed, the tree's name formats given to the name displayer, the fixture's custom filters loaded.
fn setup(record: &Value) {
    saga_db::clock::set_fixed(Some(1_775_692_800.0));
    let formats = saga_reports::report::reportbase::tree_name_formats(&example_db().name_formats);
    saga_calc::display_name::displayer().set_name_format(&formats);
    let fl = Arc::new(FilterList::new(""));
    fl.load_string(record["custom_filters"].as_str().unwrap())
        .expect("custom filters");
    filters::set_custom_filters(Some(fl));
}

#[test]
fn recordsreport_writes_what_gramps_writes() {
    let record = fixture("recordsreport.json");
    setup(&record);
    let runs: Vec<_> = record["runs"]
        .as_array()
        .expect("runs")
        .iter()
        .filter(|run| run["name"] != PRIVATE_EXCLUDED)
        .cloned()
        .collect();
    let failures = compare_text_runs_on(
        example_db(),
        &Value::Array(runs),
        &options_class(),
        "records",
        &write_report,
    );
    report("recordsreport", &failures);
}

/// The run Saga answers differently (`port/notes.md`, M9): without private data, Gramps reads a family with its hidden parent and fails; Saga does not see that parent, and writes the report.
const PRIVATE_EXCLUDED: &str = "private_excluded";

#[test]
fn recordsreport_without_private_data_does_not_fail_as_gramps_does() {
    let record = fixture("recordsreport.json");
    setup(&record);
    let run = record["runs"]
        .as_array()
        .expect("runs")
        .iter()
        .find(|run| run["name"] == PRIVATE_EXCLUDED)
        .expect("the run");
    assert_eq!(
        run["error"][0],
        "'NoneType' object has no attribute 'handle'"
    );
    let saga = run_text_report(&options_class(), "records", &run["changes"], &write_report);
    assert_eq!(saga.error, None);
    let text = saga.txt.unwrap();
    assert!(
        text.contains("Couple with most children"),
        "the family records: {text}"
    );
}

#[test]
fn recordsreport_menu_is_gramps_menu() {
    let record = fixture("recordsreport.json");
    setup(&record);
    let options = ReportOptions::menu_report("records", "Example", &options_class());
    let saga = menu_json(&options.menu);
    let gramps = &record["menu"];
    let mut failures = Vec::new();
    if *gramps != saga {
        failures.push(format!("menu\n  gramps: {gramps}\n  saga:   {saga}"));
    }
    report("recordsreport menu", &failures);
}

#[test]
fn recordsreport_styles_are_gramps_styles() {
    let record = fixture("recordsreport.json");
    let mut sheet = StyleSheet::new();
    options_class().make_default_style(&mut sheet);
    let saga = common::paragraph_styles_json(&sheet);
    let mut failures = Vec::new();
    let gramps = numbers(&record["styles"]);
    if gramps != numbers(&saga) {
        failures.push(format!("styles\n  gramps: {gramps}\n  saga:   {saga}"));
    }
    report("recordsreport styles", &failures);
}
