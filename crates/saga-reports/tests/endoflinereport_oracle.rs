//! The End of Line report (gramps/plugins/textreport/endoflinereport.py) against Gramps, on what `port/tools/oracle/endoflinereport_fixture.py` recorded: for each option set, the calls the report makes and its plain text.

mod common;

use common::{compare_text_runs, report};
use saga_reports::textreport::endoflinereport::{EndOfLineOptions, write_report};

#[test]
fn endoflinereport_writes_what_gramps_writes() {
    let failures = compare_text_runs(
        "endoflinereport.json",
        &EndOfLineOptions,
        "endofline_report",
        &write_report,
    );
    report("endoflinereport", &failures);
}
