//! Port of gramps/gen/filters/rules/test/person_rules_test.py: the person rules on the example database.
//!
//! The tests of the kinship rules are in `person_kin_rules_test.rs`. The tests keep their Gramps names.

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

/// `test_HasAddress`: Test HasAddress rule.
#[test]
fn test_HasAddress() {
    let db = shared_example_db();
    let rule = person::hasaddress::CLASS.new_rule(args(&["0", "greater than"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false).len(),
        1
    );
}

/// `test_HasAssociation`: Test rule.
#[test]
fn test_HasAssociation() {
    let db = shared_example_db();
    let rule = person::hasassociation::CLASS.new_rule(args(&["0", "greater than"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false).len(),
        2
    );
}

/// `test_HasBirth`: Test rule.
#[test]
fn test_HasBirth() {
    let db = shared_example_db();
    let rule = person::hasbirth::CLASS.new_rule(
        args(&["between 1600 and 1700", "akron", ""]),
        false,
        false,
    );
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false).len(),
        2
    );
}

/// `test_HasDeath`: Test HasDeath rule.
#[test]
fn test_HasDeath() {
    let db = shared_example_db();
    let rule = person::hasdeath::CLASS.new_rule(
        args(&["between 1600 and 1700", "ashtabula", ""]),
        false,
        false,
    );
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false).len(),
        2
    );
}

/// `test_HasEvent`: Test rule.
#[test]
fn test_HasEvent() {
    let db = shared_example_db();
    let rule = person::hasevent::CLASS.new_rule(
        args(&["Birth", "between 1600 and 1700", "akron", "", "", "1"]),
        false,
        false,
    );
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false).len(),
        2
    );
}

/// `test_HasFamilyAttribute`: Test rule.
///
/// Gramps passes the attribute type as the integer `5`, which `==` compares to the code; a rule argument read from `custom_filters.xml` is a string, compared to the translated name, so the test gives the name of code 5.
#[test]
fn test_HasFamilyAttribute() {
    let db = shared_example_db();
    let rule = person::hasfamilyattribute::CLASS.new_rule(
        args(&["Number of Children", "8"]),
        false,
        false,
    );
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false).len(),
        2
    );
}

/// `test_HasFamilyEvent`: Test rule.
#[test]
fn test_HasFamilyEvent() {
    let db = shared_example_db();
    let rule = person::hasfamilyevent::CLASS.new_rule(
        args(&["Marriage", "after 1900", "craw", ""]),
        false,
        false,
    );
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false).len(),
        4
    );
}

/// `test_HavePhotos`: Test rule.
#[test]
fn test_HavePhotos() {
    let db = shared_example_db();
    let rule = person::hasgallery::CLASS.new_rule(args(&["0", "greater than"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false).len(),
        5
    );
}

/// `test_HasNameOriginType`: Test rule.
#[test]
fn test_HasNameOriginType() {
    let db = shared_example_db();
    let rule = person::hasnameorigintype::CLASS.new_rule(args(&["Patrilineal"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false).len(),
        9
    );
}

/// `test_HasNameType`: Test rule.
#[test]
fn test_HasNameType() {
    let db = shared_example_db();
    let rule = person::hasnametype::CLASS.new_rule(args(&["Married Name"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false).len(),
        1
    );
}

/// `test_HasRelationship`: Test rule.
///
/// Gramps passes the counts as the integer `0`, which is false and so no condition; as strings, no condition is the empty string.
#[test]
fn test_HasRelationship() {
    let db = shared_example_db();
    let rule = person::hasrelationship::CLASS.new_rule(args(&["", "Married", ""]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false).len(),
        1377
    );
}

/// `test_HasTextMatchingRegexpOf`: Test rule.
///
/// Gramps passes `False` as the second argument; a string argument is `0`.
#[test]
fn test_HasTextMatchingRegexpOf() {
    let db = shared_example_db();
    let rule = person::hastextmatchingregexpof::CLASS.new_rule(
        args(&[".*(Dahl|Akron|Smith|Attic|of Lessard).*", "0"]),
        true,
        false,
    );
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false).len(),
        28
    );
}

/// `test_IsWitness`: Test rule.
#[test]
fn test_IsWitness() {
    let db = shared_example_db();
    let rule = person::iswitness::CLASS.new_rule(args(&["Marriage"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false).len(),
        1
    );
}

/// `test_ProbablyAlive`: Test rule.
#[test]
fn test_ProbablyAlive() {
    let db = shared_example_db();
    let rule = person::probablyalive::CLASS.new_rule(args(&["1900"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false).len(),
        897
    );
}

/// `test_RegExpName`: Test rule.
#[test]
fn test_RegExpName() {
    let db = shared_example_db();
    let rule = person::regexpname::CLASS.new_rule(args(&[".*(Garc|Amy).*"]), true, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false).len(),
        3
    );
}

/// `test_familywithincompleteevent`: Test FamilyWithIncompleteEvent rule.
#[test]
fn test_familywithincompleteevent() {
    let db = shared_example_db();
    let rule = person::familywithincompleteevent::CLASS.new_rule(args(&[]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false).len(),
        775
    );
}

/// `test_hasalternatename`: Test HasAlternateName rule.
#[test]
fn test_hasalternatename() {
    let db = shared_example_db();
    let rule = person::hasalternatename::CLASS.new_rule(args(&[]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false),
        set(&["46WJQCIOLQ0KOX2XCC", "GNUJQCL9MD64AM56OH",])
    );
}

/// `test_hasnickname`: Test HasNickname rule.
#[test]
fn test_hasnickname() {
    let db = shared_example_db();
    let rule = person::hasnickname::CLASS.new_rule(args(&[]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false),
        set(&[
            "cc8205d883763f02abd",
            "GNUJQCL9MD64AM56OH",
            "Q8HKQC3VMRM1M6M7ES",
        ])
    );
}

/// `test_hasunknowngender`: Test HasUnknownGender rule.
#[test]
fn test_hasunknowngender() {
    let db = shared_example_db();
    let rule = person::hasunknowngender::CLASS.new_rule(args(&[]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false),
        set(&[
            "OJOKQC83Y1EDBIMLJ6",
            "8BHKQCFK9UZFRJYC2Y",
            "PGFKQC1TUQMXFAMLMB",
            "IHOKQCECRZYQDKW6KF",
            "8HKKQCTEJAOBVH410L",
            "AGFKQCO358R18LNJYV",
            "1ENKQCBPFZTAQJSP4O",
            "NUWKQCO7TVAOH0CHLV",
            "P5IKQC88STY3FNTFZ3",
            "7GXKQCMVFU8WR1LKZL",
            "LGXKQCJ5OP6MKF9QLN",
            "XNFKQC6DN59LACS9IU",
            "7IOKQC1NVGUI1E55CQ",
            "57PKQCFAWY7AM3JS4M",
            "BNXKQCEBXC1RCOGJNF",
            "TFFKQC1RMG8RRADKDH",
            "FHKKQC963NGSY18ZDZ",
            "WMXKQCDUJ4JKQQYCR7",
            "PBHKQCHOAGTECRKT9L",
            "OFXKQC8W0N3N6JP6YQ",
        ])
    );
}

/// `test_incompletenames`: Test IncompleteNames rule.
#[test]
fn test_incompletenames() {
    let db = shared_example_db();
    let rule = person::incompletenames::CLASS.new_rule(args(&[]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false),
        set(&[
            "IHOKQCECRZYQDKW6KF",
            "cc82060504445ab6deb",
            "LCXKQCQZH5EH56NTCD",
            "cc8205d87831c772e87",
            "3RFKQCNKMX9HVLNSLW",
            "cc8205d87fd529000ff",
            "B1UKQCBR49WB3134PN",
            "0TTKQCXXY59OCDPLV3",
            "F3UKQC7ZV3EYVWTZ8O",
            "1MXKQCJ2BR43910ZYX",
            "cc8206050e541f79f92",
            "FHKKQC963NGSY18ZDZ",
            "R5HKQCIEPOY1DMQOWX",
            "ZHMKQC50PFVAPI8PZ6",
            "T4UKQCYGECXGVNBWMY",
            "cc82060516c6c141500",
            "UPWKQCYVFH7RZOSZ29",
            "2AMKQCE67YOH3TBVYI",
            "2CUKQCFDVN3EZE2E4C",
            "7IOKQC1NVGUI1E55CQ",
            "KSTKQC018GNA7HDCAS",
            "WIVKQC4Q4FCQJT5M63",
            "A4YKQCRYSI5FT5T38",
            "BUNKQCO4HZHZP70F3K",
            "YRTKQCNDP343OD5OQJ",
            "7VEKQCV05EDK0625KI",
            "cc8205d872f532ab14e",
            "TPXKQCEGL04KHGMO2X",
            "L9LKQCQ8KJRKHM4D2E",
            "8QXKQCHJ2EUC7OV8EQ",
            "W0XKQCKSFWWJWQ2OSN",
            "I6QKQCFRDTV2LDC8M2",
            "XTUKQC7WCIVA5F0NC4",
            "F4UKQCPK572VWU2YZQ",
            "JKDKQCF4ND92A088J2",
            "COFKQCUXC2H4G3QBYT",
            "BNXKQCEBXC1RCOGJNF",
            "Q42KQCKJZGS4IZWHF5",
            "P5IKQC88STY3FNTFZ3",
            "7CXKQC59NSZFXIG1UE",
            "cc8205d87c20350420b",
            "FQUKQCWEHOAWUP4QWS",
            "3YTKQCK2W63W0MQBJE",
            "8HKKQCTEJAOBVH410L",
            "HLQKQC0BJIZL0V4EK4",
            "B0UKQC9A54F1GUB7NR",
            "EPXKQCQRZP2PNPN7BE",
            "cc82060512042f67e2c",
            "XZLKQCRQA9EHPBNZPT",
            "OQXKQC2Y5FVH9PK0JL",
            "AXLKQC0YTFAWQ234YD",
            "OFXKQC8W0N3N6JP6YQ",
            "MWUKQCD2ZSCECQOCLG",
            "1ENKQCBPFZTAQJSP4O",
            "N7XKQCYD3VSCSZREGJ",
            "2LQKQC62GJUQCJIOK8",
            "QXXKQC9PT5FWNT140K",
            "VAXKQC19HIFPX61J28",
            "0PXKQCJ9S1M3NNASET",
            "K8XKQCDSVLSK422A3K",
            "52UKQCFYXMFTKIGNBS",
            "7GXKQCMVFU8WR1LKZL",
            "4UMKQCF07KL2K92CI5",
            "LGXKQCJ5OP6MKF9QLN",
            "FZTKQCSTPIQ3C9JC46",
            "WMXKQCDUJ4JKQQYCR7",
            "R6UKQC939L9FV62UGE",
            "OIUKQCBHUWDGL7DNTI",
            "FRTKQC3G6JBJAR2ZPX",
            "PIEKQCKUL6OAMS8Q9R",
            "cc8205d887376aacba2",
            "LGMKQCQP5M5L18FVTN",
            "8HUKQCRV8B3J2LLQ3B",
            "LOUKQC45HUN532HOOM",
            "cc8205d883763f02abd",
            "TBXKQC7OHIN28PVCS3",
        ])
    );
}

/// `test_isfemale_not_optimized`: Test IsFemale rule. Same as below, but tests optimizer.
///
/// Gramps counts the calls of `apply_to_one`, which the optimizer does not reduce for this rule: every person is tested. Saga checks the optimizer has no handles to offer instead.
#[test]
fn test_isfemale_not_optimized() {
    let db = shared_example_db();
    let rule = person::isfemale::CLASS.new_rule(args(&[]), false, false);
    assert!(rule.selected_handles().is_none());
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false).len(),
        940
    );
}

/// `test_isfemale`: Test IsFemale rule.
#[test]
fn test_isfemale() {
    let db = shared_example_db();
    let rule = person::isfemale::CLASS.new_rule(args(&[]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false).len(),
        940
    );
}

/// `test_ismale`: Test IsMale rule.
#[test]
fn test_ismale() {
    let db = shared_example_db();
    let rule = person::ismale::CLASS.new_rule(args(&[]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false).len(),
        1168
    );
}

/// `test_nobirthdate`: Test NoBirthdate rule.
#[test]
fn test_nobirthdate() {
    let db = shared_example_db();
    let rule = person::nobirthdate::CLASS.new_rule(args(&[]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false).len(),
        981
    );
}

/// `test_nodeathdate`: Test NoDeathdate rule.
#[test]
fn test_nodeathdate() {
    let db = shared_example_db();
    let rule = person::nodeathdate::CLASS.new_rule(args(&[]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false).len(),
        1603
    );
}

/// `test_personwithincompleteevent`: Test PersonWithIncompleteEvent rule.
#[test]
fn test_personwithincompleteevent() {
    let db = shared_example_db();
    let rule = person::personwithincompleteevent::CLASS.new_rule(args(&[]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false).len(),
        745
    );
}

/// `test_hassoundexname`: Test HasSoundexName rule.
#[test]
fn test_hassoundexname() {
    let db = shared_example_db();
    let rule = person::hassoundexname::CLASS.new_rule(args(&["garner"]), false, false);
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false).len(),
        73
    );
}

/// `test_hasnameof`: Test HasNameOf rule.
#[test]
fn test_hasnameof() {
    let db = shared_example_db();
    let rule = person::hasnameof::CLASS.new_rule(
        args(&[
            "Lewis",
            "Garner",
            "Dr.",
            "Sr",
            "Anderson",
            "Big Louie",
            "von",
            "Zieliński",
            "",
            "",
            "",
        ]),
        false,
        false,
    );
    assert_eq!(
        filter_with_rule(db, Namespace::Person, rule, false),
        set(&["GNUJQCL9MD64AM56OH",])
    );
}
