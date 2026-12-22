//! The Descendant report (gramps/plugins/textreport/descendreport.py) against Gramps, on what `port/tools/oracle/descendreport_fixture.py` recorded: for each option set, the calls the report makes and its plain text.

mod common;

use common::{compare_text_runs, report};
use saga_reports::textreport::descendreport::{DescendantOptions, write_report};

#[test]
fn descendreport_writes_what_gramps_writes() {
    let failures = compare_text_runs(
        "descendreport.json",
        &DescendantOptions,
        "descend_report",
        &write_report,
    );
    report("descendreport", &failures);
}
