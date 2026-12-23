//! The Database Summary report (gramps/plugins/textreport/summary.py) against Gramps, on what `port/tools/oracle/summary_fixture.py` recorded: for each option set, the calls the report makes and its plain text, with the media files found and with none found.

mod common;

use common::{compare_text_runs, report};
use saga_calc::dbread::ReadDb;
use saga_reports::report::ReportError;
use saga_reports::report::utils::MediaFiles;
use saga_reports::textreport::summary::{SummaryOptions, write_report_with_media};

/// The oracle's media files: those of upstream/example/gramps, named from the test's directory.
fn found(_: &dyn ReadDb, path: &str) -> String {
    format!("../../upstream/example/gramps/{path}")
}

/// The media files of a media path that does not exist.
fn missing(_: &dyn ReadDb, path: &str) -> String {
    format!("/nonexistent-saga-media/{path}")
}

fn write_with(
    path_full: &dyn Fn(&dyn ReadDb, &str) -> String,
    db: &dyn ReadDb,
    menu: &saga_reports::menu::Menu,
    formats: &[saga_calc::display_name::NameFormat],
    doc: &mut dyn saga_reports::docgen::TextDoc,
) -> Result<(), ReportError> {
    let media = MediaFiles {
        path_full,
        warn: &|_, _| {},
    };
    write_report_with_media(db, menu, formats, doc, &media)
}

#[test]
fn summary_writes_what_gramps_writes() {
    let failures = compare_text_runs(
        "summary.json",
        &SummaryOptions,
        "summary",
        &|db, menu, formats, doc| write_with(&found, db, menu, formats, doc),
    );
    report("summary", &failures);
}

#[test]
fn summary_lists_the_missing_media_as_gramps_does() {
    let failures = compare_text_runs(
        "summary_missing.json",
        &SummaryOptions,
        "summary",
        &|db, menu, formats, doc| write_with(&missing, db, menu, formats, doc),
    );
    report("summary_missing", &failures);
}
