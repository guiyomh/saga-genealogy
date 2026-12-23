//! The Note Link Check report (gramps/plugins/textreport/notelinkreport.py) against Gramps, on what `port/tools/oracle/notelinkreport_fixture.py` recorded: the calls the report makes and its plain text, and what `SimpleAccess.get_link` and `describe` give for links of every kind.

mod common;

use common::{compare_text_runs, example_db, fixture, report};
use saga_reports::textreport::notelinkreport::{NoteLinkOptions, describe, get_link, write_report};
use serde_json::{Value, json};

#[test]
fn notelinkreport_writes_what_gramps_writes() {
    let failures = compare_text_runs(
        "notelinkreport.json",
        &NoteLinkOptions,
        "notelinkreport",
        &write_report,
    );
    report("notelinkreport", &failures);
}

#[test]
fn simpleaccess_get_link_and_describe_match_gramps() {
    let db = example_db();
    let record = fixture("notelinkreport.json");
    let mut failures = Vec::new();
    for case in record["describe"].as_array().expect("describe") {
        let link: Vec<&str> = case["link"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        let saga = match get_link(db, link[0], link[1], link[2]) {
            Err(_) => json!({"error": "HandleError"}),
            Ok(None) => Value::Null,
            Ok(Some(obj)) => json!(describe(db, &obj).expect("describe")),
        };
        if saga != case["result"] {
            failures.push(format!("{link:?}: saga {saga}, gramps {}", case["result"]));
        }
    }
    report("describe", &failures);
}
