//! Port of gramps/gen/filters/rules/test/family_rules_test.py, part: the family rules on the names of the father, the mother and the children, on the example database.
//!
//! The other tests of the Gramps file are in `family_rules_test.rs`. The tests keep their Gramps names.

mod common;

use common::{args, filter_with_rule, set, shared_example_db};
use saga_calc::filters::Namespace;
use saga_calc::filters::rules::family;

/// `test_fatherhasnameof`: Test FatherHasNameOf rule.
#[test]
fn test_fatherhasnameof() {
    let db = shared_example_db();
    let rule = family::fatherhasnameof::CLASS.new_rule(
        args(&["", "", "Dr.", "", "", "", "", "", "", "", ""]),
        false,
        false,
    );
    assert_eq!(
        filter_with_rule(db, Namespace::Family, rule, false),
        set(&["9OUJQCBOHW9UEK9CNV"])
    );
}

/// `test_motherhasnameof`: Test MotherHasNameOf rule.
#[test]
fn test_motherhasnameof() {
    let db = shared_example_db();
    let rule = family::motherhasnameof::CLASS.new_rule(
        args(&["", "Alvarado", "", "", "", "", "", "", "", "", ""]),
        false,
        false,
    );
    assert_eq!(
        filter_with_rule(db, Namespace::Family, rule, false),
        set(&[
            "EM3KQC48HFLA02TF8D",
            "K9NKQCBG105ECXZ48D",
            "2QMKQC5YWNAWZMG6VO",
            "6JUJQCCAXGENRX990K",
        ])
    );
}

/// `test_childhasnameof`: Test ChildHasNameOf rule.
#[test]
fn test_childhasnameof() {
    let db = shared_example_db();
    let rule = family::childhasnameof::CLASS.new_rule(
        args(&["Eugene", "", "", "", "", "", "", "", "", "", ""]),
        false,
        false,
    );
    assert_eq!(
        filter_with_rule(db, Namespace::Family, rule, false),
        set(&[
            "D1YJQCGLEIBPPLNL4B",
            "5GTJQCXVYVAIQTBVKA",
            "I42KQCM3S926FMJ91O",
            "7CTJQCFJVBQSY076A6",
            "9OUJQCBOHW9UEK9CNV",
            "9IXJQCX18AHUFPQHEZ",
            "9NWJQCJGLXUR3AQSFJ",
        ])
    );
}
