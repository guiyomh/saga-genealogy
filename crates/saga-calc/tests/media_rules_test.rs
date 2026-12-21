//! Port of gramps/gen/filters/rules/test/media_rules_test.py: the media rules on the example database.
//!
//! The tests keep their Gramps names.

#![allow(non_snake_case)]

mod common;

use common::{args, filter_with_rule, set, shared_example_db};
use saga_calc::filters::Namespace;
use saga_calc::filters::rules::media;

/// `test_allmedia`: Test AllMedia rule.
#[test]
fn test_allmedia() {
    let db = shared_example_db();
    let rule = media::ALL_MEDIA.new_rule(args(&[]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Media, rule, false).len(),
        db.get_number_of_media()
    );
}

/// `test_hasidof`: Test HasIdOf rule.
#[test]
fn test_hasidof() {
    let db = shared_example_db();
    let rule = media::HAS_ID_OF.new_rule(args(&["O0000"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Media, rule, false),
        set(&["b39fe1cfc1305ac4a21"])
    );
}

/// `test_regexpidof`: Test RegExpIdOf rule.
#[test]
fn test_regexpidof() {
    let db = shared_example_db();
    let rule = media::REG_EXP_ID_OF.new_rule(args(&["O000."]), true, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Media, rule, false),
        set(&[
            "F0QIGQFT275JFJ75E8",
            "78V2GQX2FKNSYQ3OHE",
            "b39fe1cfc1305ac4a21",
            "F8JYGQFL2PKLSYH79X",
            "B1AUFQV7H8R9NR4SZM"
        ])
    );
}

/// `test_hascitation`: Test HasCitation rule.
#[test]
fn test_hascitation() {
    let db = shared_example_db();
    let rule = media::HAS_CITATION.new_rule(args(&["page 21", "", ""]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Media, rule, false),
        set(&["B1AUFQV7H8R9NR4SZM"])
    );
}

/// `test_hasnoteregexp`: Test HasNoteRegexp rule.
#[test]
fn test_hasnoteregexp() {
    let db = shared_example_db();
    let rule = media::HAS_NOTE_REGEXP.new_rule(args(&["."]), true, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Media, rule, false),
        set(&[])
    );
}

/// `test_hasnotematchingsubstringof`: Test HasNoteMatchingSubstringOf rule.
#[test]
fn test_hasnotematchingsubstringof() {
    let db = shared_example_db();
    let rule = media::HAS_NOTE_MATCHING_SUBSTRING_OF.new_rule(args(&["some text"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Media, rule, false),
        set(&[])
    );
}

/// `test_hasreferencecountof`: Test HasReferenceCountOf rule.
#[test]
fn test_hasreferencecountof() {
    let db = shared_example_db();
    let rule = media::HAS_REFERENCE_COUNT_OF.new_rule(args(&["greater than", "1"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Media, rule, false),
        set(&[
            "238CGQ939HG18SS5MG",
            "b39fe1cfc1305ac4a21",
            "Y3ARGQWE088EQRTTDH"
        ])
    );
}

/// `test_hassourcecount`: Test HasSourceCount rule.
#[test]
fn test_hassourcecount() {
    let db = shared_example_db();
    let rule = media::HAS_SOURCE_COUNT.new_rule(args(&["1", "equal to"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Media, rule, false),
        set(&["B1AUFQV7H8R9NR4SZM"])
    );
}

/// `test_hassourceof`: Test HasSourceOf rule.
#[test]
fn test_hassourceof() {
    let db = shared_example_db();
    let rule = media::HAS_SOURCE_OF.new_rule(args(&["S0001"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Media, rule, false),
        set(&["B1AUFQV7H8R9NR4SZM"])
    );
}

/// `test_mediaprivate`: Test MediaPrivate rule.
#[test]
fn test_mediaprivate() {
    let db = shared_example_db();
    let rule = media::MEDIA_PRIVATE.new_rule(args(&[]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Media, rule, false),
        set(&[])
    );
}

/// `test_matchessourceconfidence`: Test MatchesSourceConfidence rule.
#[test]
fn test_matchessourceconfidence() {
    let db = shared_example_db();
    let rule = media::MATCHES_SOURCE_CONFIDENCE.new_rule(args(&["2"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Media, rule, false),
        set(&["B1AUFQV7H8R9NR4SZM"])
    );
}

/// `test_hasattribute`: Test HasAttribute rule.
#[test]
fn test_hasattribute() {
    let db = shared_example_db();
    let rule = media::HAS_ATTRIBUTE.new_rule(args(&["Description", ""]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Media, rule, false),
        set(&["B1AUFQV7H8R9NR4SZM"])
    );
}

/// `test_changedsince`: Test ChangedSince rule.
#[test]
fn test_changedsince() {
    let db = shared_example_db();
    let rule = media::CHANGED_SINCE.new_rule(args(&["2010-01-01", "2016-01-01"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Media, rule, false),
        set(&[
            "b39fe1cfc1305ac4a21",
            "B1AUFQV7H8R9NR4SZM",
            "238CGQ939HG18SS5MG",
            "F0QIGQFT275JFJ75E8"
        ])
    );
}

/// `test_hastag`: Test HasTag rule.
#[test]
fn test_hastag() {
    let db = shared_example_db();
    let rule = media::HAS_TAG.new_rule(args(&["ToDo"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Media, rule, false),
        set(&["238CGQ939HG18SS5MG"])
    );
}

/// `test_hasmedia`: Test HasMedia rule.
#[test]
fn test_hasmedia() {
    let db = shared_example_db();
    let rule = media::hasmedia::CLASS.new_rule(
        args(&["mannschaft", "image/jpeg", ".jpg", "1897"]),
        false,
        false,
    );
    assert_eq!(
        filter_with_rule(db, Namespace::Media, rule, false),
        set(&["238CGQ939HG18SS5MG"])
    );
}
