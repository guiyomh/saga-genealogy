//! The Alphabetical Index (gramps/plugins/textreport/alphabeticalindex.py) against Gramps, on what `port/tools/oracle/alphabeticalindex_fixture.py` recorded: the menu, the default styles (the `IDX-*` styles the document writes the index with), and for each translation the calls the report makes and its plain text.

mod common;

use common::{compare_text_runs, fixture, menu_json, numbers, report, styles_json};
use saga_reports::docgen::StyleSheet;
use saga_reports::report::options::{OptionsClass, ReportOptions};
use saga_reports::textreport::alphabeticalindex::{AlphabeticalIndexOptions, write_report};

#[test]
fn alphabeticalindex_writes_what_gramps_writes() {
    let failures = compare_text_runs(
        "alphabeticalindex.json",
        &AlphabeticalIndexOptions,
        "alphabetical_index",
        &write_report,
    );
    report("alphabeticalindex", &failures);
}

#[test]
fn alphabeticalindex_menu_is_gramps_menu() {
    let record = fixture("alphabeticalindex.json");
    let options =
        ReportOptions::menu_report("alphabetical_index", "Example", &AlphabeticalIndexOptions);
    let saga = menu_json(&options.menu);
    let mut failures = Vec::new();
    if record["menu"] != saga {
        failures.push(format!(
            "menu\n  gramps: {}\n  saga:   {saga}",
            record["menu"]
        ));
    }
    report("alphabeticalindex menu", &failures);
}

#[test]
fn alphabeticalindex_styles_are_gramps_styles() {
    let record = fixture("alphabeticalindex.json");
    let mut sheet = StyleSheet::new();
    AlphabeticalIndexOptions.make_default_style(&mut sheet);
    let saga = styles_json(&sheet);
    let gramps = numbers(&record["styles"]);
    let mut failures = Vec::new();
    if gramps != saga {
        failures.push(format!("styles\n  gramps: {gramps}\n  saga:   {saga}"));
    }
    report("alphabeticalindex styles", &failures);
}
