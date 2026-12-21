//! Port of gramps/gen/filters/rules/test/repository_rules_test.py: the repository rules on the example database.
//!
//! The tests keep their Gramps names.

#![allow(non_snake_case)]

mod common;

use common::{args, filter_with_rule, set, shared_example_db};
use saga_calc::filters::Namespace;
use saga_calc::filters::rules::repository;

/// `test_allrepos`: Test AllRepos rule.
#[test]
fn test_allrepos() {
    let db = shared_example_db();
    let rule = repository::ALL_REPOS.new_rule(args(&[]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Repository, rule, false).len(),
        db.get_number_of_repositories()
    );
}

/// `test_hasidof`: Test HasIdOf rule.
#[test]
fn test_hasidof() {
    let db = shared_example_db();
    let rule = repository::HAS_ID_OF.new_rule(args(&["R0000"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Repository, rule, false),
        set(&["b39fe38593f3f8c4f12"])
    );
}

/// `test_regexpidof`: Test RegExpIdOf rule.
#[test]
fn test_regexpidof() {
    let db = shared_example_db();
    let rule = repository::REG_EXP_ID_OF.new_rule(args(&["R000."]), true, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Repository, rule, false),
        set(&[
            "a701ead12841521cd4d",
            "a701e99f93e5434f6f3",
            "b39fe38593f3f8c4f12"
        ])
    );
}

/// `test_hasnoteregexp`: Test HasNoteRegexp rule.
#[test]
fn test_hasnoteregexp() {
    let db = shared_example_db();
    let rule = repository::HAS_NOTE_REGEXP.new_rule(args(&["."]), true, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Repository, rule, false),
        set(&["a701ead12841521cd4d", "b39fe38593f3f8c4f12"])
    );
}

/// `test_hasreferencecountof`: Test HasReferenceCountOf rule.
#[test]
fn test_hasreferencecountof() {
    let db = shared_example_db();
    let rule =
        repository::HAS_REFERENCE_COUNT_OF.new_rule(args(&["greater than", "1"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Repository, rule, false),
        set(&["a701e99f93e5434f6f3"])
    );
}

/// `test_repoprivate`: Test RepoPrivate rule.
#[test]
fn test_repoprivate() {
    let db = shared_example_db();
    let rule = repository::REPO_PRIVATE.new_rule(args(&[]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Repository, rule, false),
        set(&[])
    );
}

/// `test_changedsince`: Test ChangedSince rule.
#[test]
fn test_changedsince() {
    let db = shared_example_db();
    let rule =
        repository::CHANGED_SINCE.new_rule(args(&["2010-01-01", "2016-01-01"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Repository, rule, false),
        set(&["a701e99f93e5434f6f3"])
    );
}

/// `test_hastag`: Test HasTag rule.
#[test]
fn test_hastag() {
    let db = shared_example_db();
    let rule = repository::HAS_TAG.new_rule(args(&["ToDo"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Repository, rule, false),
        set(&[])
    );
}

/// `test_matchesnamesubstringof`: Test MatchesNameSubstringOf rule.
#[test]
fn test_matchesnamesubstringof() {
    let db = shared_example_db();
    let rule = repository::matchesnamesubstringof::CLASS.new_rule(args(&["Martha"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Repository, rule, false),
        set(&["a701ead12841521cd4d"])
    );
}
