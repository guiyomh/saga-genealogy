//! The Table Of Contents (gramps/plugins/textreport/tableofcontents.py) against Gramps, on what `port/tools/oracle/tableofcontents_fixture.py` recorded: the menu, the default styles (the `TOC-*` styles the document writes the table with), and for each translation the calls the report makes and its plain text.

mod common;

use common::{compare_text_runs, fixture, menu_json, numbers, report, styles_json};
use saga_reports::docgen::StyleSheet;
use saga_reports::report::options::{OptionsClass, ReportOptions};
use saga_reports::textreport::tableofcontents::{TableOfContentsOptions, write_report};

#[test]
fn tableofcontents_writes_what_gramps_writes() {
    let failures = compare_text_runs(
        "tableofcontents.json",
        &TableOfContentsOptions,
        "table_of_contents",
        &write_report,
    );
    report("tableofcontents", &failures);
}

#[test]
fn tableofcontents_menu_is_gramps_menu() {
    let record = fixture("tableofcontents.json");
    let options =
        ReportOptions::menu_report("table_of_contents", "Example", &TableOfContentsOptions);
    let saga = menu_json(&options.menu);
    let mut failures = Vec::new();
    if record["menu"] != saga {
        failures.push(format!(
            "menu\n  gramps: {}\n  saga:   {saga}",
            record["menu"]
        ));
    }
    report("tableofcontents menu", &failures);
}

#[test]
fn tableofcontents_styles_are_gramps_styles() {
    let record = fixture("tableofcontents.json");
    let mut sheet = StyleSheet::new();
    TableOfContentsOptions.make_default_style(&mut sheet);
    let saga = styles_json(&sheet);
    let gramps = numbers(&record["styles"]);
    let mut failures = Vec::new();
    if gramps != saga {
        failures.push(format!("styles\n  gramps: {gramps}\n  saga:   {saga}"));
    }
    report("tableofcontents styles", &failures);
}
