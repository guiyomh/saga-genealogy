//! The Place report (gramps/plugins/textreport/placereport.py) against Gramps, on what `port/tools/oracle/placereport_fixture.py` recorded: the menu, the default styles, and for each option set the calls the report makes and its plain text.

mod common;

use std::sync::Arc;

use common::{compare_text_runs, example_db, fixture, menu_json, numbers, report};
use saga_calc::filters::{self, FilterList};
use saga_reports::docgen::StyleSheet;
use saga_reports::report::options::{OptionsClass, ReportOptions};
use saga_reports::textreport::placereport::{PlaceOptions, write_report};
use serde_json::{Value, json};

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
fn placereport_writes_what_gramps_writes() {
    let record = fixture("placereport.json");
    setup(&record);
    let failures = compare_text_runs(
        "placereport.json",
        &PlaceOptions,
        "place_report",
        &write_report,
    );
    report("placereport", &failures);
}

#[test]
fn placereport_menu_is_gramps_menu() {
    let record = fixture("placereport.json");
    setup(&record);
    let options = ReportOptions::menu_report("place_report", "Example", &PlaceOptions);
    let saga = menu_json(&options.menu);
    let gramps = &record["menu"];
    let mut failures = Vec::new();
    if *gramps != saga {
        failures.push(format!("menu\n  gramps: {gramps}\n  saga:   {saga}"));
    }
    report("placereport menu", &failures);
}

#[test]
fn placereport_styles_are_gramps_styles() {
    let record = fixture("placereport.json");
    let mut sheet = StyleSheet::new();
    PlaceOptions.make_default_style(&mut sheet);
    let mut tables = serde_json::Map::new();
    for name in sheet.get_table_style_names() {
        let t = sheet.get_table_style(&name).unwrap();
        let widths: Vec<i64> = (0..t.get_columns())
            .map(|i| t.get_column_width(i))
            .collect();
        tables.insert(name, json!([t.get_width(), t.get_columns(), widths]));
    }
    let mut cells = serde_json::Map::new();
    for name in sheet.get_cell_style_names() {
        let c = sheet.get_cell_style(&name).unwrap();
        cells.insert(
            name,
            json!([
                c.get_padding(),
                [
                    c.get_top_border(),
                    c.get_left_border(),
                    c.get_bottom_border(),
                    c.get_right_border()
                ],
                c.get_longlist()
            ]),
        );
    }
    let saga = json!({
        "paragraphs": common::paragraph_styles_json(&sheet),
        "tables": tables,
        "cells": cells,
    });
    let gramps = numbers(&record["styles"]);
    let mut failures = Vec::new();
    if gramps != numbers(&saga) {
        failures.push(format!("styles\n  gramps: {gramps}\n  saga:   {saga}"));
    }
    report("placereport styles", &failures);
}
