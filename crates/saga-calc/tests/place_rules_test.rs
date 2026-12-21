//! Port of gramps/gen/filters/rules/test/place_rules_test.py: the place rules on the example database.
//!
//! The tests of the rules that only rename a base rule; the tests of the other rules come with them: `test_hasdata`, `test_hasnolatorlon`, `test_inlatlonneighborhood`, `test_hastitle`, `test_isenclosedby`, `test_withinarea`, `test_isenclosedby_inclusive`. The tests keep their Gramps names.

#![allow(non_snake_case)]

mod common;

use common::{args, filter_with_rule, set, shared_example_db};
use saga_calc::filters::Namespace;
use saga_calc::filters::rules::place;

/// `test_allplaces`: Test AllPlaces rule.
#[test]
fn test_allplaces() {
    let db = shared_example_db();
    let rule = place::ALL_PLACES.new_rule(args(&[]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Place, rule, false).len(),
        db.get_number_of_places()
    );
}

/// `test_hascitation_with_tree`: Test AllPlaces rule.
#[test]
fn test_hascitation_with_tree() {
    let db = shared_example_db();
    let rule = place::HAS_CITATION.new_rule(args(&["page 23", "", ""]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Place, rule, true),
        set(&["YNUJQC8YM5EGRG868J"])
    );
}

/// `test_hascitation`: Test HasCitation rule.
#[test]
fn test_hascitation() {
    let db = shared_example_db();
    let rule = place::HAS_CITATION.new_rule(args(&["page 23", "", ""]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Place, rule, false),
        set(&["YNUJQC8YM5EGRG868J"])
    );
}

/// `test_hasgallery`: Test HasGallery rule.
#[test]
fn test_hasgallery() {
    let db = shared_example_db();
    let rule = place::HAS_GALLERY.new_rule(args(&["0", "greater than"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Place, rule, false),
        set(&["YNUJQC8YM5EGRG868J"])
    );
}

/// `test_hasidof`: Test HasIdOf rule.
#[test]
fn test_hasidof() {
    let db = shared_example_db();
    let rule = place::HAS_ID_OF.new_rule(args(&["P0001"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Place, rule, false),
        set(&["c96587262e91149933fcea5f20a"])
    );
}

/// `test_regexpidof`: Test RegExpIdOf rule.
#[test]
fn test_regexpidof() {
    let db = shared_example_db();
    let rule = place::REG_EXP_ID_OF.new_rule(args(&["P000."]), true, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Place, rule, false),
        set(&[
            "c96587262e91149933fcea5f20a",
            "c96587262ff262aaac31f6db7af",
            "c96587262f24c33ab2420276737",
            "c96587262e566596a225682bf53",
            "c9658726302661576894508202d",
            "c96587262f8329d37b252e1b9e5",
            "c965872630664f33485fc18e75",
            "c96587262fb7dbb954077cb1286",
            "c96587262f4a44183c65ff1e52",
            "c96587262ed43fdb37bf04bdb7f"
        ])
    );
}

/// `test_hasnote`: Test HasNote rule.
#[test]
fn test_hasnote() {
    let db = shared_example_db();
    let rule = place::HAS_NOTE.new_rule(args(&[]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Place, rule, false),
        set(&[])
    );
}

/// `test_hasnoteregexp`: Test HasNoteRegexp rule.
#[test]
fn test_hasnoteregexp() {
    let db = shared_example_db();
    let rule = place::HAS_NOTE_REGEXP.new_rule(args(&["."]), true, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Place, rule, false),
        set(&[])
    );
}

/// `test_hasreferencecountof`: Test HasReferenceCountOf rule.
#[test]
fn test_hasreferencecountof() {
    let db = shared_example_db();
    let rule = place::HAS_REFERENCE_COUNT_OF.new_rule(args(&["greater than", "35"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Place, rule, false),
        set(&[
            "c96587262e566596a225682bf53",
            "MATJQCJYH8ULRIRYTH",
            "5HTJQCSB91P69HY731",
            "4ECKQCWCLO5YIHXEXC",
            "c965872630a68ebd32322c4a30a"
        ])
    );
}

/// `test_hassourcecount`: Test HasSourceCount rule.
#[test]
fn test_hassourcecount() {
    let db = shared_example_db();
    let rule = place::HAS_SOURCE_COUNT.new_rule(args(&["1", "equal to"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Place, rule, false),
        set(&["YNUJQC8YM5EGRG868J"])
    );
}

/// `test_hassourceof`: Test HasSourceOf rule.
#[test]
fn test_hassourceof() {
    let db = shared_example_db();
    let rule = place::HAS_SOURCE_OF.new_rule(args(&["S0001"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Place, rule, false),
        set(&["YNUJQC8YM5EGRG868J"])
    );
}

/// `test_placeprivate`: Test PlacePrivate rule.
#[test]
fn test_placeprivate() {
    let db = shared_example_db();
    let rule = place::PLACE_PRIVATE.new_rule(args(&[]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Place, rule, false),
        set(&[])
    );
}

/// `test_matchessourceconfidence`: Test MatchesSourceConfidence rule.
#[test]
fn test_matchessourceconfidence() {
    let db = shared_example_db();
    let rule = place::MATCHES_SOURCE_CONFIDENCE.new_rule(args(&["2"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Place, rule, false),
        set(&["YNUJQC8YM5EGRG868J"])
    );
}

/// `test_changedsince`: Test ChangedSince rule.
#[test]
fn test_changedsince() {
    let db = shared_example_db();
    let rule = place::CHANGED_SINCE.new_rule(args(&["2013-01-01", "2014-01-01"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Place, rule, false).len(),
        419
    );
}

/// `test_hastag`: Test HasTag rule.
#[test]
fn test_hastag() {
    let db = shared_example_db();
    let rule = place::HAS_TAG.new_rule(args(&["ToDo"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Place, rule, false),
        set(&[])
    );
}
