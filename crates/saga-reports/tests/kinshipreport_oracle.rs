//! The Kinship report (gramps/plugins/textreport/kinshipreport.py) against Gramps, on what `port/tools/oracle/kinshipreport_fixture.py` recorded: for each option set, the calls the report makes and its plain text.

mod common;

use common::{compare_text_runs, report};
use saga_reports::textreport::kinshipreport::{KinshipOptions, write_report};

#[test]
fn kinshipreport_writes_what_gramps_writes() {
    let failures = compare_text_runs(
        "kinshipreport.json",
        &KinshipOptions,
        "kinship_report",
        &write_report,
    );
    report("kinshipreport", &failures);
}
