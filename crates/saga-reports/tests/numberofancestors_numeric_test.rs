//! The Number of Ancestors report where the numbers are French, against what `port/tools/oracle/numberofancestors_fixture.py` recorded (`numeric_fr`). In its own file: the numeric locale is the process'.

mod common;

use std::collections::BTreeMap;

use common::{compare_text_runs_on, example_db, fixture, report};
use saga_calc::grampslocale::{GrampsLocale, set_gramps_locale};
use saga_reports::textreport::numberofancestorsreport::{NumberOfAncestorsOptions, write_report};

/// Gramps writes a comma for each generation and, by plain `%`, a point in the total line; Saga writes a comma in both (a decision of the user, `port/notes.md`, M8).
#[test]
fn every_percentage_takes_the_decimal_mark_of_the_locale() {
    assert!(set_gramps_locale(GrampsLocale::from_vars(&BTreeMap::from(
        [("LC_NUMERIC".to_owned(), "fr_FR.UTF-8".to_owned())]
    ))));
    let mut gramps = fixture("numberofancestors.json")["numeric_fr"].to_string();
    let points: Vec<usize> = gramps
        .match_indices("%)")
        .map(|(i, _)| i - 3)
        .filter(|&i| gramps.as_bytes()[i] == b'.')
        .collect();
    assert!(!points.is_empty(), "Gramps' total lines have a point");
    assert!(gramps.contains("(100,00%)"), "its generations a comma");
    for i in points {
        gramps.replace_range(i..=i, ",");
    }
    let failures = compare_text_runs_on(
        example_db(),
        &serde_json::from_str(&gramps).expect("still JSON"),
        &NumberOfAncestorsOptions,
        "number_of_ancestors",
        &write_report,
    );
    report("numberofancestors, French numbers", &failures);
}
