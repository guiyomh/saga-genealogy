//! The Title Page (gramps/plugins/textreport/simplebooktitle.py) against Gramps, on what `port/tools/oracle/simplebooktitle_fixture.py` recorded: the menu (its footer from the fixed clock and the tree's researcher), the default styles, the calls and plain text of each option set, the calls of an image fitted to the page, and the warning of an image whose file is missing.

mod common;

use std::cell::RefCell;

use common::{
    compare_text_runs, example_db, fixture, menu_json, numbers, report, run_text_report,
    styles_json,
};
use saga_calc::dbread::ReadDb;
use saga_reports::docgen::StyleSheet;
use saga_reports::menu::Menu;
use saga_reports::report::ReportError;
use saga_reports::report::options::{OptionsClass, ReportOptions};
use saga_reports::report::utils::MediaFiles;
use saga_reports::textreport::simplebooktitle::{SimpleBookTitleOptions, write_report_with_media};
use serde_json::{Value, json};

/// The oracle's media files: those of upstream/example/gramps, named from the test's directory as the fixture records them.
fn found(_: &dyn ReadDb, path: &str) -> String {
    format!("../../upstream/example/gramps/{path}")
}

/// The media files under the media path of the missing run, a directory that does not exist.
fn missing(_: &dyn ReadDb, path: &str) -> String {
    format!("/nonexistent-saga-media/{path}")
}

thread_local! {
    /// The warnings of [`write_missing`], each `[title, warning]`.
    static WARNINGS: RefCell<Vec<Value>> = const { RefCell::new(Vec::new()) };
}

fn record_warning(title: &str, warning: &str) {
    WARNINGS.with(|w| w.borrow_mut().push(json!([title, warning])));
}

/// The report with its media files missing, the warnings recorded in [`WARNINGS`].
fn write_missing(
    db: &dyn ReadDb,
    menu: &Menu,
    formats: &[saga_calc::display_name::NameFormat],
    doc: &mut dyn saga_reports::docgen::TextDoc,
) -> Result<(), ReportError> {
    let media = MediaFiles {
        path_full: &missing,
        warn: &record_warning,
    };
    write_report_with_media(db, menu, formats, doc, &media)
}

fn no_warning(title: &str, warning: &str) {
    panic!("unexpected warning: {title}: {warning}");
}

fn write(
    db: &dyn ReadDb,
    menu: &Menu,
    formats: &[saga_calc::display_name::NameFormat],
    doc: &mut dyn saga_reports::docgen::TextDoc,
) -> Result<(), ReportError> {
    let media = MediaFiles {
        path_full: &found,
        warn: &no_warning,
    };
    write_report_with_media(db, menu, formats, doc, &media)
}

fn options() -> SimpleBookTitleOptions {
    SimpleBookTitleOptions::new(example_db())
}

#[test]
fn simplebooktitle_writes_what_gramps_writes() {
    let failures = compare_text_runs(
        "simplebooktitle.json",
        &options(),
        "simple_book_title",
        &write,
    );
    report("simplebooktitle", &failures);
}

#[test]
fn simplebooktitle_fits_the_image_to_the_page_as_gramps_does() {
    let record = fixture("simplebooktitle.json");
    let mut failures = Vec::new();
    for run in record["runs_fit"].as_array().unwrap() {
        let saga = run_text_report(&options(), "simple_book_title", &run["changes"], &write);
        if saga.calls != run["calls"] {
            failures.push(format!(
                "{}\n  gramps: {}\n  saga:   {}",
                run["name"], run["calls"], saga.calls
            ));
        }
    }
    report("simplebooktitle fit", &failures);
}

#[test]
fn simplebooktitle_warns_of_a_missing_image_as_gramps_does() {
    let record = fixture("simplebooktitle.json");
    let mut failures = Vec::new();
    for run in record["runs_missing"].as_array().unwrap() {
        WARNINGS.with(|w| w.borrow_mut().clear());
        let saga = run_text_report(
            &options(),
            "simple_book_title",
            &run["changes"],
            &write_missing,
        );
        if saga.calls != run["calls"] || saga.txt.as_deref() != run["txt"].as_str() {
            failures.push(format!(
                "{}\n  gramps: {}\n  saga:   {}",
                run["name"], run["calls"], saga.calls
            ));
        }
        // The report is written twice, on the recording document and in plain text.
        let saga_warnings = Value::Array(WARNINGS.with(|w| w.borrow().clone()));
        if saga_warnings != run["warnings"] {
            failures.push(format!(
                "{} warnings\n  gramps: {}\n  saga:   {saga_warnings}",
                run["name"], run["warnings"]
            ));
        }
    }
    report("simplebooktitle missing", &failures);
}

#[test]
fn simplebooktitle_menu_is_gramps_menu() {
    // As the oracle: the clock fixed, which gives the footer's year.
    saga_db::clock::set_fixed(Some(1_775_692_800.0));
    let record = fixture("simplebooktitle.json");
    let options = ReportOptions::menu_report("simple_book_title", "Example", &options());
    let saga = menu_json(&options.menu);
    let mut failures = Vec::new();
    if record["menu"] != saga {
        failures.push(format!(
            "menu\n  gramps: {}\n  saga:   {saga}",
            record["menu"]
        ));
    }
    report("simplebooktitle menu", &failures);
}

#[test]
fn simplebooktitle_styles_are_gramps_styles() {
    let record = fixture("simplebooktitle.json");
    let mut sheet = StyleSheet::new();
    SimpleBookTitleOptions::default().make_default_style(&mut sheet);
    let saga = styles_json(&sheet);
    let gramps = numbers(&record["styles"]);
    let mut failures = Vec::new();
    if gramps != saga {
        failures.push(format!("styles\n  gramps: {gramps}\n  saga:   {saga}"));
    }
    report("simplebooktitle styles", &failures);
}

#[test]
fn simplebooktitle_stops_on_an_unknown_image() {
    let changes = json!({"imgid": "O9999", "imgsize": 3});
    let saga = run_text_report(&options(), "simple_book_title", &changes, &write);
    assert_eq!(
        saga.error,
        Some((
            "'NoneType' object has no attribute 'get_path'".to_owned(),
            String::new()
        ))
    );
}
