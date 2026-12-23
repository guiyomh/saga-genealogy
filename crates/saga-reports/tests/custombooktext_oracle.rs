//! The Custom Text (gramps/plugins/textreport/custombooktext.py) against Gramps, on what `port/tools/oracle/custombooktext_fixture.py` recorded: the menu, the default styles, and for each option set the calls the report makes and its plain text.

mod common;

use common::{compare_text_runs, fixture, menu_json, numbers, report, styles_json};
use saga_reports::docgen::StyleSheet;
use saga_reports::report::options::{OptionsClass, ReportOptions};
use saga_reports::textreport::custombooktext::{CustomTextOptions, write_report};

#[test]
fn custombooktext_writes_what_gramps_writes() {
    let failures = compare_text_runs(
        "custombooktext.json",
        &CustomTextOptions,
        "custom_text",
        &write_report,
    );
    report("custombooktext", &failures);
}

#[test]
fn custombooktext_menu_is_gramps_menu() {
    let record = fixture("custombooktext.json");
    let options = ReportOptions::menu_report("custom_text", "Example", &CustomTextOptions);
    let saga = menu_json(&options.menu);
    let mut failures = Vec::new();
    if record["menu"] != saga {
        failures.push(format!(
            "menu\n  gramps: {}\n  saga:   {saga}",
            record["menu"]
        ));
    }
    report("custombooktext menu", &failures);
}

#[test]
fn custombooktext_styles_are_gramps_styles() {
    let record = fixture("custombooktext.json");
    let mut sheet = StyleSheet::new();
    CustomTextOptions.make_default_style(&mut sheet);
    let saga = styles_json(&sheet);
    let gramps = numbers(&record["styles"]);
    let mut failures = Vec::new();
    if gramps != saga {
        failures.push(format!("styles\n  gramps: {gramps}\n  saga:   {saga}"));
    }
    report("custombooktext styles", &failures);
}
