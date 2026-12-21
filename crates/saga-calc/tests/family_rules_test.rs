//! Port of gramps/gen/filters/rules/test/family_rules_test.py: the family rules on the example database.
//!
//! The tests of the rules built on the name rules of people (`test_fatherhasnameof`, `test_motherhasnameof`, `test_childhasnameof`) are in `family_name_rules_test.rs`. The tests keep their Gramps names.

#![allow(non_snake_case)]

mod common;

use common::{args, filter_with_rule, set, shared_example_db};
use saga_calc::filters::Namespace;
use saga_calc::filters::rules::family;

/// `test_allfamilies`: Test AllFamilies rule.
#[test]
fn test_allfamilies() {
    let db = shared_example_db();
    let rule = family::ALL_FAMILIES.new_rule(args(&[]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Family, rule, false).len(),
        db.get_number_of_families()
    );
}

/// `test_hasgallery`: Test HasGallery rule.
#[test]
fn test_hasgallery() {
    let db = shared_example_db();
    let rule = family::HAS_GALLERY.new_rule(args(&["0", "greater than"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Family, rule, false),
        set(&["9OUJQCBOHW9UEK9CNV"])
    );
}

/// `test_hasidof`: Test HasIdOf rule.
#[test]
fn test_hasidof() {
    let db = shared_example_db();
    let rule = family::HAS_ID_OF.new_rule(args(&["F0001"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Family, rule, false),
        set(&["48TJQCGNNIR5SJRCAK"])
    );
}

/// `test_haslds`: Test HasLDS rule.
#[test]
fn test_haslds() {
    let db = shared_example_db();
    let rule = family::HAS_LDS.new_rule(args(&["0", "greater than"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Family, rule, false),
        set(&["9OUJQCBOHW9UEK9CNV"])
    );
}

/// `test_hasnote`: Test HasNote rule.
#[test]
fn test_hasnote() {
    let db = shared_example_db();
    let rule = family::HAS_NOTE.new_rule(args(&[]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Family, rule, false),
        set(&["9OUJQCBOHW9UEK9CNV"])
    );
}

/// `test_regexpidof`: Test RegExpIdOf rule.
#[test]
fn test_regexpidof() {
    let db = shared_example_db();
    let rule = family::REG_EXP_ID_OF.new_rule(args(&["F000."]), true, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Family, rule, false),
        set(&[
            "LOTJQC78O5B4WQGJRP",
            "UPTJQC4VPCABZUDB75",
            "NBTJQCIX49EKOCIHBP",
            "C9UJQCF6ETBTV2MRRV",
            "74UJQCKV8R4NBNHCB",
            "4BTJQCL4CHNA5OUTKF",
            "48TJQCGNNIR5SJRCAK",
            "4YTJQCTEH7PQUU4AD",
            "MTTJQC05LKVFFLN01A",
            "d5839c123c034ef82ab"
        ])
    );
}

/// `test_hasnoteregexp`: Test HasNoteRegexp rule.
#[test]
fn test_hasnoteregexp() {
    let db = shared_example_db();
    let rule = family::HAS_NOTE_REGEXP.new_rule(args(&["."]), true, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Family, rule, false),
        set(&["9OUJQCBOHW9UEK9CNV"])
    );
}

/// `test_hasreferencecountof`: Test HasReferenceCountOf rule.
#[test]
fn test_hasreferencecountof() {
    let db = shared_example_db();
    let rule = family::HAS_REFERENCE_COUNT_OF.new_rule(args(&["greater than", "12"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Family, rule, false),
        set(&[
            "29IKQCMUNFTIBV653N",
            "8OUJQCUVZ0XML7BQLF",
            "UPTJQC4VPCABZUDB75",
            "9NWJQCJGLXUR3AQSFJ",
            "5G2KQCGBTS86UVSRG5",
            "WG2KQCSY9LEFDFQHMN",
            "MTTJQC05LKVFFLN01A",
            "C2VJQC71TNHO7RBBMX",
            "QIDKQCJQ37SIUQ3UFU",
            "DV4KQCX9OBVQ74H77F"
        ])
    );
}

/// `test_hassourcecount`: Test HasSourceCount rule.
#[test]
fn test_hassourcecount() {
    let db = shared_example_db();
    let rule = family::HAS_SOURCE_COUNT.new_rule(args(&["1", "greater than"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Family, rule, false),
        set(&["9OUJQCBOHW9UEK9CNV"])
    );
}

/// `test_hassourceof`: Test HasSourceOf rule.
#[test]
fn test_hassourceof() {
    let db = shared_example_db();
    let rule = family::HAS_SOURCE_OF.new_rule(args(&["S0001"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Family, rule, false),
        set(&["9OUJQCBOHW9UEK9CNV"])
    );
}

/// `test_hascitation`: Test HasCitation rule.
#[test]
fn test_hascitation() {
    let db = shared_example_db();
    let rule = family::HAS_CITATION.new_rule(args(&["page 10", "", "2"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Family, rule, false),
        set(&["9OUJQCBOHW9UEK9CNV"])
    );
}

/// `test_familyprivate`: Test FamilyPrivate rule.
#[test]
fn test_familyprivate() {
    let db = shared_example_db();
    let rule = family::FAMILY_PRIVATE.new_rule(args(&[]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Family, rule, false),
        set(&[])
    );
}

/// `test_hasattribute`: Test HasAttribute rule.
#[test]
fn test_hasattribute() {
    let db = shared_example_db();
    let rule = family::HAS_ATTRIBUTE.new_rule(args(&["Number of Children", ""]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Family, rule, false),
        set(&["9OUJQCBOHW9UEK9CNV"])
    );
}

/// `test_matchessourceconfidence`: Test MatchesSourceConfidence rule.
#[test]
fn test_matchessourceconfidence() {
    let db = shared_example_db();
    let rule = family::MATCHES_SOURCE_CONFIDENCE.new_rule(args(&["0"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Family, rule, false).len(),
        734
    );
}

/// `test_changedsince`: Test ChangedSince rule.
#[test]
fn test_changedsince() {
    let db = shared_example_db();
    let rule = family::CHANGED_SINCE.new_rule(args(&["2008-01-01", "2014-01-01"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Family, rule, false),
        set(&["9OUJQCBOHW9UEK9CNV"])
    );
}

/// `test_hastag`: Test HasTag rule.
#[test]
fn test_hastag() {
    let db = shared_example_db();
    let rule = family::HAS_TAG.new_rule(args(&["ToDo"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Family, rule, false),
        set(&["9OUJQCBOHW9UEK9CNV"])
    );
}

/// `test_hasreltype`: Test HasRelType rule.
#[test]
fn test_hasreltype() {
    let db = shared_example_db();
    let rule = family::hasreltype::CLASS.new_rule(args(&["Married"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Family, rule, false).len(),
        750
    );
}

/// `test_hasevent`: Test HasEvent rule.
#[test]
fn test_hasevent() {
    let db = shared_example_db();
    let rule = family::hasevent::CLASS.new_rule(
        args(&["Marriage", "before 1900", "USA", "", "Garner"]),
        false,
        false,
    );
    assert_eq!(
        filter_with_rule(db, Namespace::Family, rule, false),
        set(&[
            "KSFKQCP4V0YXGM1LR9",
            "8ZFKQC3FRSHACOJBOU",
            "3XFKQCE7QUDJ99AVNV",
            "OVFKQC51DX0OQUV3JB",
            "9OUJQCBOHW9UEK9CNV"
        ])
    );
}

/// `test_isbookmarked`: Test IsBookmarked rule.
#[test]
fn test_isbookmarked() {
    let db = shared_example_db();
    let rule = family::isbookmarked::CLASS.new_rule(args(&[]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Family, rule, false),
        set(&["9OUJQCBOHW9UEK9CNV"])
    );
}

/// `test_fatherhasidof`: Test FatherHasIdOf rule.
#[test]
fn test_fatherhasidof() {
    let db = shared_example_db();
    let rule = family::fatherhasidof::CLASS.new_rule(args(&["I0106"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Family, rule, false),
        set(&["8OUJQCUVZ0XML7BQLF"])
    );
}

/// `test_motherhasidof`: Test MotherHasIdOf rule.
#[test]
fn test_motherhasidof() {
    let db = shared_example_db();
    let rule = family::motherhasidof::CLASS.new_rule(args(&["I0107"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Family, rule, false),
        set(&["8OUJQCUVZ0XML7BQLF"])
    );
}

/// `test_childhasidof`: Test ChildHasIdOf rule.
#[test]
fn test_childhasidof() {
    let db = shared_example_db();
    let rule = family::childhasidof::CLASS.new_rule(args(&["I0001"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Family, rule, false),
        set(&["48TJQCGNNIR5SJRCAK"])
    );
}

/// `test_hastwins`: Test HasTwins rule.
#[test]
fn test_hastwins() {
    let db = shared_example_db();
    let rule = family::hastwins::CLASS.new_rule(args(&[]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Family, rule, false),
        set(&[
            "SD6KQC7LB8MYGA7F5W",
            "8OUJQCUVZ0XML7BQLF",
            "1BVJQCNTFAGS8273LJ",
            "5IUJQCRJY47YQ8PU7N",
            "ZLUJQCPDV93OR8KHB7",
            "4U2KQCBXG2VTPH6U1F"
        ])
    );
}

/// `test_isancestorof`: Test IsAncestorOf rule.
#[test]
fn test_isancestorof() {
    let db = shared_example_db();
    let rule = family::isancestorof::CLASS.new_rule(args(&["F0031", "0"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Family, rule, false),
        set(&[
            "4AXJQC96KTN3WGPTVE",
            "1RUJQCYX9QL1V45YLD",
            "5GTJQCXVYVAIQTBVKA",
            "X3WJQCSF48F6809142",
            "NSVJQC89IHEEBIPDP2",
            "9OUJQCBOHW9UEK9CNV",
            "1RUJQCCL9MVRYLMTBO",
            "RRVJQC5A8DDHQFPRDL",
            "0SUJQCOS78AXGWP8QR",
            "57WJQCTBJKR5QYPS6K",
            "8OUJQCUVZ0XML7BQLF",
            "7PUJQC4PPS4EDIVMYE"
        ])
    );
}

/// `test_isdescendantof`: Test IsDescendantOf rule.
#[test]
fn test_isdescendantof() {
    let db = shared_example_db();
    let rule = family::isdescendantof::CLASS.new_rule(args(&["F0031", "0"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Family, rule, false),
        set(&[
            "SFXJQCLE8PIG7PH38J",
            "UCXJQCC5HS8VXDKWBM",
            "IIEKQCRX89WYBHKB7R",
            "XDXJQCMWU5EIV8XCRF",
            "7BXJQCU22OCA4HN38A",
            "3FXJQCR749H2H7G321",
            "IEXJQCFUN95VENI6BO",
            "4FXJQC7656WDQ3HJGW",
            "FLEKQCRVG3O1UA9YUB",
            "BCXJQC9AQ0DBXCVLEQ",
            "9SEKQCAAWRUCIO7A0M",
            "DDXJQCVT5X72TOXP0C",
            "CGXJQC515QL9RLPQTU",
            "XGXJQCNVZH2PWRMVAH",
            "RBXJQCUYMQR2KRMDFY"
        ])
    );
}
