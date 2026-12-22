//! The Ahnentafel report (gramps/plugins/textreport/ancestorreport.py) against Gramps, on what `port/tools/oracle/ancestorreport_fixture.py` recorded: for each option set, the calls the report makes and its plain text.

mod common;

use common::{compare_text_runs, report};
use saga_reports::textreport::ancestorreport::{AncestorOptions, write_report};

#[test]
fn ancestorreport_writes_what_gramps_writes() {
    let failures = compare_text_runs(
        "ancestorreport.json",
        &AncestorOptions,
        "ancestor_report",
        &write_report,
    );
    report("ancestorreport", &failures);
}
