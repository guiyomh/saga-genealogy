//! Port of gramps/gen/filters/rules/test/note_rules_test.py: the note rules on the example database.
//!
//! The tests keep their Gramps names.

#![allow(non_snake_case)]

mod common;

use common::{args, filter_with_rule, set, shared_example_db};
use saga_calc::filters::Namespace;
use saga_calc::filters::rules::note;

/// `test_allnotes`: Test AllNotes rule.
#[test]
fn test_allnotes() {
    let db = shared_example_db();
    let rule = note::ALL_NOTES.new_rule(args(&[]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Note, rule, false).len(),
        db.get_number_of_notes()
    );
}

/// `test_hasidof`: Test HasIdOf rule.
#[test]
fn test_hasidof() {
    let db = shared_example_db();
    let rule = note::HAS_ID_OF.new_rule(args(&["N0001"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Note, rule, false),
        set(&["ac380498bac48eedee8"])
    );
}

/// `test_regexpidof`: Test RegExpIdOf rule.
#[test]
fn test_regexpidof() {
    let db = shared_example_db();
    let rule = note::REG_EXP_ID_OF.new_rule(args(&["N000."]), true, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Note, rule, false),
        set(&[
            "ac380498c020c7bcdc7",
            "ac3804a842b21358c97",
            "ae13613d581506d040892f88a21",
            "ac3804a8405171ef666",
            "ac3804a1d747a39822c",
            "ac3804aac6b762b75a5",
            "ac380498bac48eedee8",
            "ac3804a1d66258b8e13",
            "ac380498bc46102e1e8",
            "b39fe2e143d1e599450"
        ])
    );
}

/// `test_hasreferencecountof`: Test HasReferenceCountOf rule.
#[test]
fn test_hasreferencecountof() {
    let db = shared_example_db();
    let rule = note::HAS_REFERENCE_COUNT_OF.new_rule(args(&["greater than", "1"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Note, rule, false),
        set(&["c140d4c29520c92055c"])
    );
}

/// `test_noteprivate`: Test NotePrivate rule.
#[test]
fn test_noteprivate() {
    let db = shared_example_db();
    let rule = note::NOTE_PRIVATE.new_rule(args(&[]), false, false);
    assert_eq!(filter_with_rule(db, Namespace::Note, rule, false), set(&[]));
}

/// `test_changedsince`: Test ChangedSince rule.
#[test]
fn test_changedsince() {
    let db = shared_example_db();
    let rule = note::CHANGED_SINCE.new_rule(args(&["2010-01-01", "2016-01-01"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Note, rule, false),
        set(&[
            "c140d4c29520c92055c",
            "d0436bcc69d6bba278bff5bc7db",
            "b39fe2e143d1e599450",
            "d0436bba4ec328d3b631259a4ee",
            "d0436be64ac277b615b79b34e72"
        ])
    );
}

/// `test_hastag`: Test HasTag rule.
#[test]
fn test_hastag() {
    let db = shared_example_db();
    let rule = note::HAS_TAG.new_rule(args(&["ToDo"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Note, rule, false),
        set(&["b39ff01f75c1f76859a", "b39fe2e143d1e599450"])
    );
}

/// `test_hasnote`: Test HasNote rule.
#[test]
fn test_hasnote() {
    let db = shared_example_db();
    let rule = note::hasnote::CLASS.new_rule(args(&["note", "Person Note"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Note, rule, false),
        set(&["b39ff11d8912173cded", "b39ff01f75c1f76859a"])
    );
}

/// `test_matchesregexpof`: Test MatchesRegexpOf rule.
#[test]
fn test_matchesregexpof() {
    let db = shared_example_db();
    let rule = note::matchesregexpof::CLASS.new_rule(args(&["^This"]), true, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Note, rule, false),
        set(&[
            "b39ff11d8912173cded",
            "c140d4c29520c92055c",
            "b39ff01f75c1f76859a"
        ])
    );
}

/// `test_hastype`: Test HasType rule.
#[test]
fn test_hastype() {
    let db = shared_example_db();
    let rule = note::hastype::CLASS.new_rule(args(&["Person Note"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Note, rule, false),
        set(&[
            "ac380498c020c7bcdc7",
            "b39ff11d8912173cded",
            "b39ff01f75c1f76859a"
        ])
    );
}
