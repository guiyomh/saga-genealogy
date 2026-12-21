//! Port of gramps/gen/filters/rules/test/person_rules_test.py: the person rules on the example database.
//!
//! The tests of the rules that only rename a base rule; the tests of the other rules come with them: `test_Complex_1`, `test_IsDescendantOfFilterMatch`, `test_IsDescendantFamilyOfFilterMatch`, `test_IsDescendantFamilyOf`, `test_IsDescendantOf`, `test_IsMoreThanNthGenerationDescendantOf`, `test_IsLessThanNthGenerationAncestorOfDefaultPerson`, `test_IsLessThanNthGenerationAncestorOfBookmarked`, `test_IsParentOfFilterMatch`, `test_IsSiblingOfFilterMatch`, `test_IsSpouseOfFilterMatch`, `test_isancestoroffiltermatch`, `test_HasCommonAncestorWithFilterMatch`, `test_IsChildOfFilterMatch`, `test_HasAddress`, `test_HasAssociation`, `test_HasBirth`, `test_HasDeath`, `test_HasEvent`, `test_HasFamilyAttribute`, `test_HasFamilyEvent`, `test_HavePhotos`, `test_HasNameOriginType`, `test_HasNameType`, `test_HasRelationship`, `test_HasTextMatchingRegexpOf`, `test_IsMoreThanNthGenerationAncestorOf`, `test_IsWitness`, `test_ProbablyAlive`, `test_RegExpName`, `test_disconnected`, `test_familywithincompleteevent`, `test_hasalternatename`, `test_commonancestor_empty`, `test_commonancestor_nonmatching`, `test_commonancestor_irregular`, `test_commonancestor_matching`, `test_hasnickname`, `test_hasunknowngender`, `test_havealtfamilies`, `test_havechildren`, `test_incompletenames`, `test_isbookmarked`, `test_dupancestor_empty`, `test_dupancestor_nonmatching`, `test_dupancestor_irregular`, `test_dupancestor_matching`, `test_isrelatedwith_empty`, `test_isrelatedwith_nonmatching`, `test_isrelatedwith_irregular`, `test_isrelatedwith_matching`, `test_isdefaultperson`, `test_isdefaultperson_optimized`, `test_isfemale_not_optimized`, `test_isfemale`, `test_ismale`, `test_missingparent`, `test_multiplemarriages`, `test_nevermarried`, `test_nobirthdate`, `test_nodeathdate`, `test_personwithincompleteevent`, `test_relationshipbookmarks`, `test_hassoundexname`, `test_hasnameof`. The tests keep their Gramps names.

#![allow(non_snake_case)]

mod common;

use common::{args, filter_with_rule, set, shared_example_db};
use saga_calc::filters::Namespace;
use saga_calc::filters::rules::person;

/// `test_HasLDS`: Test rule.
#[test]
fn test_HasLDS() {
    let db = shared_example_db();
    let rule = person::HAS_LDS.new_rule(args(&["0", "greater than"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false).len(),
        1
    );
}

/// `test_everyone`: Test Everyone rule.
#[test]
fn test_everyone() {
    let db = shared_example_db();
    let rule = person::EVERYONE.new_rule(args(&[]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false).len(),
        db.get_number_of_people()
    );
}

/// `test_hassourceof_empty`: Test empty HasSourceOf rule.
#[test]
fn test_hassourceof_empty() {
    let db = shared_example_db();
    let rule = person::HAS_SOURCE_OF.new_rule(args(&[""]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false),
        set(&[
            "cc82060512042f67e2c",
            "cc8205d87831c772e87",
            "cc82060516c6c141500",
            "cc8205d87fd529000ff",
            "cc82060504445ab6deb",
            "cc8205d887376aacba2",
            "cccbffffd3e69819cd8",
            "cc8205d87c20350420b",
            "cc8206050e541f79f92",
            "cc8205d883763f02abd",
            "cc8206050980ea622d0",
            "cc8205d872f532ab14e",
            "d5839c132b11d9e3632",
            "d583a5ba0d50afbbaaf",
            "d5839c1352c64b924d9",
            "d583a5b9fc864e3bf4e",
            "d583a5ba1bd083ce4c2",
            "d583a5b9df71bceb48c",
            "d583a5b9ced473a7e6a",
            "d583a5ba2bc7b9d1388",
            "d5839c12fec09785f6a",
            "d5839c1237765987724",
            "d5839c137b3640ad776",
            "d5839c126d11a754f46",
            "d5839c12d3b4d5e619b",
            "d5839c13380462b246f",
            "d5839c12e9e08301ce2",
            "d5839c1366b21411fb4",
            "d5839c13a282b51dd0d",
            "d5839c12ac91650a72b",
            "d583a5b9edf6cb5d8d5",
            "d583a5ba4be3acdd312",
            "d5839c131d560e06bac",
            "d5839c13b0541b7b8e6",
            "d5839c1388e3ab6c87c",
            "d583a5ba5ca6b698463",
            "d583a5ba3bc48c2002c",
            "d583a5b90777391ea9a"
        ])
    );
}

/// `test_hassourceof_nonmatching`: Test non-matching HasSourceOf rule.
#[test]
fn test_hassourceof_nonmatching() {
    let db = shared_example_db();
    let rule = person::HAS_SOURCE_OF.new_rule(args(&["S0004"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false),
        set(&[])
    );
}

/// `test_hassourceof_irregular`: Test irregular HasSourceOf rule.
#[test]
fn test_hassourceof_irregular() {
    let db = shared_example_db();
    let rule = person::HAS_SOURCE_OF.new_rule(args(&["ABCDEFG"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false),
        set(&[])
    );
}

/// `test_hassourceof_matching`: Test matching HasSourceOf rule.
#[test]
fn test_hassourceof_matching() {
    let db = shared_example_db();
    let rule = person::HAS_SOURCE_OF.new_rule(args(&["S0000"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false),
        set(&["GNUJQCL9MD64AM56OH"])
    );
}

/// `test_hasidof_empty`: Test empty HasIdOf rule.
#[test]
fn test_hasidof_empty() {
    let db = shared_example_db();
    let rule = person::HAS_ID_OF.new_rule(args(&[""]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false),
        set(&[])
    );
}

/// `test_hasidof_nonmatching`: Test non-matching HasIdOf rule.
#[test]
fn test_hasidof_nonmatching() {
    let db = shared_example_db();
    let rule = person::HAS_ID_OF.new_rule(args(&["I0000"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false),
        set(&["d5839c1237765987724"])
    );
}

/// `test_hasidof_irregular`: Test irregular HasIdOf rule.
#[test]
fn test_hasidof_irregular() {
    let db = shared_example_db();
    let rule = person::HAS_ID_OF.new_rule(args(&["ABCDEFG"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false),
        set(&[])
    );
}

/// `test_hasidof_matching`: Test matching HasIdOf rule.
#[test]
fn test_hasidof_matching() {
    let db = shared_example_db();
    let rule = person::HAS_ID_OF.new_rule(args(&["I0044"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false),
        set(&["GNUJQCL9MD64AM56OH"])
    );
}

/// `test_peopleprivate`: Test PeoplePrivate rule.
#[test]
fn test_peopleprivate() {
    let db = shared_example_db();
    let rule = person::PEOPLE_PRIVATE.new_rule(args(&[]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false),
        set(&["0GDKQC54XKSWZKEBWW"])
    );
}

/// `test_peoplepublic`: Test PeoplePublic rule.
#[test]
fn test_peoplepublic() {
    let db = shared_example_db();
    let rule = person::PEOPLE_PUBLIC.new_rule(args(&[]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false).len(),
        2127
    );
}
