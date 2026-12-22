//! The Number of Ancestors report (gramps/plugins/textreport/numberofancestorsreport.py) against Gramps, on what `port/tools/oracle/numberofancestors_fixture.py` recorded: for each option set, the calls the report makes and its plain text.

mod common;

use common::{compare_text_runs, report};
use saga_reports::textreport::numberofancestorsreport::{NumberOfAncestorsOptions, write_report};

#[test]
fn numberofancestors_writes_what_gramps_writes() {
    let failures = compare_text_runs(
        "numberofancestors.json",
        &NumberOfAncestorsOptions,
        "number_of_ancestors",
        &write_report,
    );
    report("numberofancestors", &failures);
}
