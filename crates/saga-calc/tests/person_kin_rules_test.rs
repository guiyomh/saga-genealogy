//! Part of the port of gramps/gen/filters/rules/test/person_rules_test.py: the kinship rules on the example database.
//!
//! Gramps' `filter_with_rule` puts the base filter of the rules that match a filter in the custom filters as `Base`; here [`with_base`] does, and the tests that set the custom filters of the process run one at a time. The tests keep their Gramps names.

#![allow(non_snake_case)]

mod common;

use std::collections::{BTreeSet, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use common::{args, set, shared_example_db};
use saga_calc::ReadDb;
use saga_calc::filters::genericfilter::Obj;
use saga_calc::filters::rules::{Rule, RuleBase, person};
use saga_calc::filters::{self, Error, FilterList, GenericFilter, Namespace};
use saga_model::baseobj::Handle;

/// The tests that set the custom filters of the process run one at a time.
static LOCK: Mutex<()> = Mutex::new(());

fn lock() -> MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// The base filter `Base` of `filter_with_rule`, in the custom filters of the process while the guard is held.
fn with_base(rules: Vec<Arc<dyn Rule>>, op: &str) -> MutexGuard<'static, ()> {
    let guard = lock();
    let mut filter = GenericFilter::new(Namespace::Person);
    filter.set_rules(rules);
    filter.set_logical_op(op).expect("a logical operator");
    filter.set_name("Base");
    let filter_list = Arc::new(FilterList::new(""));
    filter_list
        .get_filters_dict("Person")
        .lock()
        .unwrap()
        .insert("Base", Arc::new(filter));
    filters::set_custom_filters(Some(filter_list));
    guard
}

/// `filter_with_rule` with a list of rules and an operator.
fn filter_with_rules(rules: Vec<Arc<dyn Rule>>, op: &str) -> BTreeSet<String> {
    let mut filter = GenericFilter::new(Namespace::Person);
    filter.set_rules(rules);
    filter.set_logical_op(op).expect("a logical operator");
    filter
        .apply(shared_example_db(), None, false)
        .expect("apply the filter")
        .into_iter()
        .collect()
}

/// A rule that counts the calls of its `apply_to_one`, as `count_method_calls` does.
#[derive(Debug)]
struct Counting {
    inner: Arc<dyn Rule>,
    calls: AtomicUsize,
}

impl Rule for Counting {
    fn base(&self) -> &RuleBase {
        self.inner.base()
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.inner.apply_to_one(db, obj)
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        self.inner.prepare(db)
    }

    fn reset(&self) {
        self.inner.reset();
    }

    fn selected_handles(&self) -> Option<HashSet<Handle>> {
        self.inner.selected_handles()
    }
}

/// `test_Complex_1`: Test with two ancestor trees in base filter, and a complex 'or' of a descendent tree, sibling of,
#[test]
fn test_Complex_1() {
    let _guard = with_base(
        vec![
            person::islessthannthgenerationancestorof::CLASS.new_rule(
                args(&["I0005", "10"]),
                false,
                false,
            ),
            person::islessthannthgenerationancestorof::CLASS.new_rule(
                args(&["I0006", "10"]),
                false,
                false,
            ),
        ],
        "or",
    );
    let res = filter_with_rules(
        vec![
            person::isdescendantoffiltermatch::CLASS.new_rule(args(&["Base"]), false, false),
            person::issiblingoffiltermatch::CLASS.new_rule(args(&["Base"]), false, false),
            person::isspouseoffiltermatch::CLASS.new_rule(args(&["Base"]), false, false),
        ],
        "or",
    );
    assert_eq!(res.len(), 1277);
}

/// `test_IsDescendantOfFilterMatch`: Test the rule with two persons in base filter
#[test]
fn test_IsDescendantOfFilterMatch() {
    let _guard = with_base(
        vec![
            person::HAS_ID_OF.new_rule(args(&["I0610"]), false, false),
            person::HAS_ID_OF.new_rule(args(&["I1804"]), false, false),
        ],
        "or",
    );
    let res = filter_with_rules(
        vec![person::isdescendantoffiltermatch::CLASS.new_rule(args(&["Base"]), false, false)],
        "and",
    );
    assert_eq!(res.len(), 120);
}

/// `test_IsDescendantFamilyOfFilterMatch`: Test the rule with two persons in base filter
#[test]
fn test_IsDescendantFamilyOfFilterMatch() {
    let _guard = with_base(
        vec![
            person::HAS_ID_OF.new_rule(args(&["I0610"]), false, false),
            person::HAS_ID_OF.new_rule(args(&["I1804"]), false, false),
        ],
        "or",
    );
    let res = filter_with_rules(
        vec![person::isdescendantfamilyoffiltermatch::CLASS.new_rule(
            args(&["Base"]),
            false,
            false,
        )],
        "and",
    );
    assert_eq!(res.len(), 171);
}

/// `test_IsDescendantFamilyOf`: Test the rule
#[test]
fn test_IsDescendantFamilyOf() {
    let _guard = lock();
    let res = filter_with_rules(
        vec![person::isdescendantfamilyof::CLASS.new_rule(args(&["I0610", "1"]), false, false)],
        "and",
    );
    assert_eq!(res.len(), 118);
}

/// `test_IsDescendantOf`: Test the rule
#[test]
fn test_IsDescendantOf() {
    let _guard = lock();
    let res = filter_with_rules(
        vec![person::isdescendantof::CLASS.new_rule(args(&["I0610", "0"]), false, false)],
        "and",
    );
    assert_eq!(res.len(), 85);
}

/// `test_IsMoreThanNthGenerationDescendantOf`: Test the rule
#[test]
fn test_IsMoreThanNthGenerationDescendantOf() {
    let _guard = lock();
    let res = filter_with_rules(
        vec![person::ismorethannthgenerationdescendantof::CLASS.new_rule(
            args(&["I0610", "3"]),
            false,
            false,
        )],
        "and",
    );
    assert_eq!(res.len(), 83);
}

/// `test_IsLessThanNthGenerationAncestorOfDefaultPerson`: Test the rule
#[test]
fn test_IsLessThanNthGenerationAncestorOfDefaultPerson() {
    let _guard = lock();
    let res = filter_with_rules(
        vec![
            person::islessthannthgenerationancestorofdefaultperson::CLASS.new_rule(
                args(&["5"]),
                false,
                false,
            ),
        ],
        "and",
    );
    assert_eq!(res.len(), 7);
}

/// `test_IsLessThanNthGenerationAncestorOfBookmarked`: Test the rule
#[test]
fn test_IsLessThanNthGenerationAncestorOfBookmarked() {
    let _guard = lock();
    let res = filter_with_rules(
        vec![
            person::islessthannthgenerationancestorofbookmarked::CLASS.new_rule(
                args(&["5"]),
                false,
                false,
            ),
        ],
        "and",
    );
    assert_eq!(res.len(), 8);
}

/// `test_IsParentOfFilterMatch`: Test the rule with two persons in base filter
#[test]
fn test_IsParentOfFilterMatch() {
    let _guard = with_base(
        vec![
            person::HAS_ID_OF.new_rule(args(&["I0006"]), false, false),
            person::HAS_ID_OF.new_rule(args(&["I0010"]), false, false),
        ],
        "or",
    );
    let res = filter_with_rules(
        vec![person::isparentoffiltermatch::CLASS.new_rule(args(&["Base"]), false, false)],
        "and",
    );
    assert_eq!(res.len(), 4);
}

/// `test_IsSiblingOfFilterMatch`: Test the rule with two persons in base filter
#[test]
fn test_IsSiblingOfFilterMatch() {
    let _guard = with_base(
        vec![
            person::HAS_ID_OF.new_rule(args(&["I0006"]), false, false),
            person::HAS_ID_OF.new_rule(args(&["I0010"]), false, false),
        ],
        "or",
    );
    let res = filter_with_rules(
        vec![person::issiblingoffiltermatch::CLASS.new_rule(args(&["Base"]), false, false)],
        "and",
    );
    assert_eq!(res.len(), 7);
}

/// `test_IsSpouseOfFilterMatch`: Test the rule with two persons in base filter
#[test]
fn test_IsSpouseOfFilterMatch() {
    let _guard = with_base(
        vec![
            person::HAS_ID_OF.new_rule(args(&["I0006"]), false, false),
            person::HAS_ID_OF.new_rule(args(&["I0010"]), false, false),
        ],
        "or",
    );
    let res = filter_with_rules(
        vec![person::isspouseoffiltermatch::CLASS.new_rule(args(&["Base"]), false, false)],
        "and",
    );
    assert_eq!(res.len(), 2);
}

/// `test_isancestoroffiltermatch`: Test the rule with two persons in base filter
#[test]
fn test_isancestoroffiltermatch() {
    let _guard = with_base(
        vec![
            person::HAS_ID_OF.new_rule(args(&["I0006"]), false, false),
            person::HAS_ID_OF.new_rule(args(&["I0005"]), false, false),
        ],
        "or",
    );
    let res = filter_with_rules(
        vec![person::isancestoroffiltermatch::CLASS.new_rule(args(&["Base"]), false, false)],
        "and",
    );
    assert_eq!(res.len(), 431);
}

/// `test_HasCommonAncestorWithFilterMatch`: Test the rule with two persons in base filter
#[test]
fn test_HasCommonAncestorWithFilterMatch() {
    let _guard = with_base(
        vec![
            person::HAS_ID_OF.new_rule(args(&["I0006"]), false, false),
            person::HAS_ID_OF.new_rule(args(&["I0005"]), false, false),
        ],
        "or",
    );
    let res = filter_with_rules(
        vec![person::hascommonancestorwithfiltermatch::CLASS.new_rule(
            args(&["Base"]),
            false,
            false,
        )],
        "and",
    );
    assert_eq!(res.len(), 1415);
}

/// `test_IsChildOfFilterMatch`: Test the rule with two persons in base filter
#[test]
fn test_IsChildOfFilterMatch() {
    let _guard = with_base(
        vec![
            person::HAS_ID_OF.new_rule(args(&["I0006"]), false, false),
            person::HAS_ID_OF.new_rule(args(&["I0010"]), false, false),
        ],
        "or",
    );
    let res = filter_with_rules(
        vec![person::ischildoffiltermatch::CLASS.new_rule(args(&["Base"]), false, false)],
        "and",
    );
    assert_eq!(res.len(), 11);
}

/// `test_IsMoreThanNthGenerationAncestorOf`: Test rule.
#[test]
fn test_IsMoreThanNthGenerationAncestorOf() {
    let _guard = lock();
    let res = filter_with_rules(
        vec![person::ismorethannthgenerationancestorof::CLASS.new_rule(
            args(&["I0005", "3"]),
            false,
            false,
        )],
        "and",
    );
    assert_eq!(res.len(), 322);
}

/// `test_disconnected`: Test Disconnected rule.
#[test]
fn test_disconnected() {
    let _guard = lock();
    let res = filter_with_rules(
        vec![person::disconnected::CLASS.new_rule(args(&[]), false, false)],
        "and",
    );
    assert_eq!(
        res,
        set(&[
            "0P3KQCRSIVL1A4VJ19",
            "0PBKQCXHLAEIB46ZIA",
            "1XBKQCX019BKJ0M9IH",
            "1YBKQCWRBNB433NEMH",
            "262KQCH2RQKN0CBRLF",
            "26BKQC0SJIJOH02H2A",
            "28EKQCQGM6NLLWFRG7",
            "2Z0KQCSWKVFG7RPFD8",
            "3N6KQC6BE5EIXTRMDL",
            "423KQCGLT8UISDUM1Q",
            "711KQCDXOQWB3KDWEP",
            "75CKQC4T617U2E5T5Y",
            "78AKQCI05U36T3E82O",
            "7U0KQC6PGZBNQATNOT",
            "7W0KQCYDMD4LTSY5JL",
            "85ZJQCMG38N7Q2WKIK",
            "8HKKQCTEJAOBVH410L",
            "8S0KQCNORIWDL0X8SB",
            "9IFKQC60JTDBV57N6S",
            "A0YJQC3HONEKD1JCPK",
            "AP5KQC0LBXPM727OWB",
            "AREKQC0VPBHNZ5R3IO",
            "AT0KQC4P3MMUCHI3BK",
            "BAXJQCORQA5Q46FCDG",
            "BJKKQCVDA66528PDAU",
            "BY0KQCOZUK47R2JZDE",
            "CM5KQCD57I15GKLAMB",
            "CR0KQCOMV2QPPC90IF",
            "E33KQCRREJALRA715H",
            "EZ0KQCF3LSM9PRSG0K",
            "F7BKQC4NXO9R7XOG2W",
            "FHKKQC963NGSY18ZDZ",
            "FJ9KQCRJ3RGHNBWW4S",
            "GJ7KQC7APJSAMHEK5Q",
            "H1GKQCWOUJHFSHXABA",
            "I9GKQCERACL8UZF2PY",
            "IO6KQC70PMBQUDNB3L",
            "IXXJQCLKOUAJ5RSQY4",
            "J6BKQC1PMNBAYSLM9U",
            "KIKKQCU2CJ543TLM5J",
            "KU0KQCJ0RUTJTIUKSA",
            "KXBKQC52JO3AP4GMLF",
            "KY8KQCMIH2HUUGLA3R",
            "LCTKQCZU3F94CEFSOM",
            "M01KQCF7KUWCDY67JD",
            "MZAKQCKAQLIQYWP5IW",
            "NPBKQCKEF0G7T4H312",
            "NV0KQC7SIEH3SVDPP1",
            "O7EKQCEVZ7FBEWMNWE",
            "OBBKQC8NJM5UYBO849",
            "P5ZJQCMKO7EYV4HFCL",
            "PK6KQCGEL4PTE720BL",
            "PY0KQC77AJ3457A6C2",
            "QEVJQC04YO01UAWJ2N",
            "QS0KQCLMIZFI8ZDLM3",
            "RD7KQCQ24B1N3OEC5X",
            "S2EKQC9F4UR4R71IC3",
            "TQ0KQCZ8LA7X9DIEAN",
            "U4ZJQC5VR0QBIE8DU",
            "UT0KQCMN7PC9XURRXJ",
            "UW0KQCRHBIYMA8LPZD",
            "VC4KQC7L7KKH9RLHXN",
            "VR0KQC7LVANO83AL35",
            "WJYJQCPNJJI5JN07SD",
            "WQDKQCEULSD5G9XNFI",
            "WZ0KQCYVMEJHDR4MV2",
            "XY8KQCULFPN4SR915Q",
            "Y7BKQC9CUXWQLGLPQM",
            "YIKKQCSD2Z85UHJ8LX",
            "Z62KQC706L0B0WTN3Q",
            "ZWGKQCRFZAPC5PYJZ1",
            "cccbffffd3e69819cd8",
            "d5839c13b0541b7b8e6",
        ])
    );
}

/// `test_commonancestor_empty`: Test empty HasCommonAncestorWith rule.
#[test]
fn test_commonancestor_empty() {
    let _guard = lock();
    let res = filter_with_rules(
        vec![person::hascommonancestorwith::CLASS.new_rule(args(&[""]), false, false)],
        "and",
    );
    assert_eq!(res, set(&[]));
}

/// `test_commonancestor_nonmatching`: Test non-matching HasCommonAncestorWith rule.
#[test]
fn test_commonancestor_nonmatching() {
    let _guard = lock();
    let res = filter_with_rules(
        vec![person::hascommonancestorwith::CLASS.new_rule(args(&["I0000"]), false, false)],
        "and",
    );
    assert_eq!(res, set(&["d5839c1237765987724",]));
}

/// `test_commonancestor_irregular`: Test irregular HasCommonAncestorWith rule.
#[test]
fn test_commonancestor_irregular() {
    let _guard = lock();
    let res = filter_with_rules(
        vec![person::hascommonancestorwith::CLASS.new_rule(args(&["ABCDEFG"]), false, false)],
        "and",
    );
    assert_eq!(res, set(&[]));
}

/// `test_commonancestor_matching`: Test matching HasCommonAncestorWith rule.
#[test]
fn test_commonancestor_matching() {
    let _guard = lock();
    let res = filter_with_rules(
        vec![person::hascommonancestorwith::CLASS.new_rule(args(&["I0044"]), false, false)],
        "and",
    );
    assert_eq!(
        res,
        set(&[
            "0DXJQC1T8P3CQKZIUO",
            "0FWJQCLYEP736P3YZK",
            "0HEKQCLINMQS4RB7B8",
            "1GWJQCGOOZ8FJW3YK9",
            "1LTJQCYQI1DXBLG6Z",
            "2TEKQCTSCRL4Z2AUHE",
            "35WJQC1B7T7NPV8OLV",
            "3EXJQCVWOSQFGLYB6H",
            "3KEKQC45RL87D4ZG86",
            "3LEKQCRF3FD2E1H73I",
            "3PEKQC8ZDCYTSSIKZ9",
            "3RFKQCNKMX9HVLNSLW",
            "3WEKQCHXRH61E3CIKB",
            "44WJQCLCQIPZUB0UH",
            "46WJQCIOLQ0KOX2XCC",
            "4JEKQC22K5UTH9QHCU",
            "5IEKQCN37EFBK9EBUD",
            "5UEKQC8N8NEPSWU1QQ",
            "626KQC7C08H3UTM38E",
            "66TJQC6CC7ZWL9YZ64",
            "6TFKQCUTO94WB2NHN",
            "7X5KQC9ABK4T6AW7QF",
            "8LFKQCQWXTJQJR4CXV",
            "9BXKQC1PVLPYFMD6IX",
            "9QFKQC54ET79K2SD57",
            "AWFKQCJELLUWDY2PD3",
            "B8TJQC53HJXOGXK8F7",
            "BBTJQCNT6N1H4X6TL4",
            "BFXJQCF1JBOXPRW2OS",
            "BZ5KQCD4KFI3BTIMZU",
            "CDTJQCVTVX7CNMY9YU",
            "CH5KQCIEXSN1J5UEHB",
            "COFKQCUXC2H4G3QBYT",
            "D16KQCIZS56HVPW6DA",
            "D3WJQCCGV58IP8PNHZ",
            "DBXJQCJCEZMO17WZ89",
            "DI5KQC3CLKWQI3I0CC",
            "DMFKQC5MHGYC6503F2",
            "DPUJQCUYKKDPT78JJV",
            "EMEKQC02EOUF8H0SHM",
            "EMTJQCQU6TL4WAVSE4",
            "EPFKQCETTDTEL3PYIR",
            "F06KQCZY1I4H4IFZM",
            "FNEKQCO239QSNK0R78",
            "GNFKQCH8AFJRJO9V4Y",
            "GNUJQCL9MD64AM56OH",
            "GNWJQC9NLVF2MZLHU9",
            "GYFKQCPH8Q0JDN94GR",
            "H1DKQC4YGZ5A61FGS",
            "HCXJQCRKB4K65V1C07",
            "HDWJQCT361VOV2PQLP",
            "HEWJQCWQQ3K4BNRLIO",
            "HKTJQCIJD8RK9RJFO1",
            "IGWJQCSVT8NXTFXOFJ",
            "ISEKQC97YI74A9VKWC",
            "JDXJQCR5L0NTR21SQA",
            "JF5KQC2L6ABI0MVD3E",
            "JJ5KQC83DT7VDMUYRQ",
            "KGXJQCBQ39ON9VB37T",
            "KLTJQC70XVZJSPQ43U",
            "KWEKQCTNIIV9BROFFG",
            "LL5KQCG687Y165GL5P",
            "LV5KQCJCCR0S3DN5WW",
            "LVEKQCP09W7JNFDAFC",
            "LW5KQCXSXRC2XV3T3D",
            "MG5KQC6ZKSVO4A63G2",
            "MKEKQCSBQGAVHAPCQT",
            "MLEKQCH64557K610VR",
            "MPEKQC6TIP3SP1YF7I",
            "MUFKQCMXUJ07MCDUNI",
            "N26KQCF3ASHMZ0HEW6",
            "NK5KQC1MAOU2BP35ZV",
            "OEXJQCQJHF2BLSAAIS",
            "OREKQCF34YE89RL8S6",
            "ORFKQC4KLWEGTGR19L",
            "OX5KQCKE3I94MEPDC",
            "PXFKQCXEHJX3W1Q1IV",
            "Q9TJQCXDL1599L2B2Z",
            "QUEKQCZL61S8BJJ388",
            "RU5KQCQTPC9SJ5Q1JN",
            "S16KQCX8XUO3EEL85N",
            "SMWJQCXQ6I2GEXSPK9",
            "SOFKQCBYAO18OWC0CS",
            "T8TJQCWWI8RY57YNTQ",
            "TDTJQCGYRS2RCCGQN3",
            "UAXJQC6HC354V7Q6JA",
            "UZFKQCIHVT44DC9KGH",
            "VJFKQCFO7WESWPNKHE",
            "VMTJQC49IGKLG2EQ5",
            "W2DKQCV4H3EZUJ35DX",
            "XBXJQCS4QY316ZGHRN",
            "XFKKQCGA4DVECEB48E",
            "XIFKQCLQOY645QTGP7",
            "XNFKQC6DN59LACS9IU",
            "ZDWJQC7TMS2AWAVF2Y",
            "ZFXJQCHAD8SLZZ7KRP",
            "ZNEKQCULV911DIXBK3",
        ])
    );
}

/// `test_havealtfamilies`: Test HaveAltFamilies rule.
#[test]
fn test_havealtfamilies() {
    let _guard = lock();
    let res = filter_with_rules(
        vec![person::havealtfamilies::CLASS.new_rule(args(&[]), false, false)],
        "and",
    );
    assert_eq!(res, set(&["CH5KQCIEXSN1J5UEHB", "MG5KQC6ZKSVO4A63G2",]));
}

/// `test_havechildren`: Test HaveChildren rule.
#[test]
fn test_havechildren() {
    let _guard = lock();
    let res = filter_with_rules(
        vec![person::havechildren::CLASS.new_rule(args(&[]), false, false)],
        "and",
    );
    assert_eq!(res.len(), 905);
}

/// `test_isbookmarked`: Test IsBookmarked rule.
#[test]
fn test_isbookmarked() {
    let _guard = lock();
    let res = filter_with_rules(
        vec![person::isbookmarked::CLASS.new_rule(args(&[]), false, false)],
        "and",
    );
    assert_eq!(
        res,
        set(&[
            "35WJQC1B7T7NPV8OLV",
            "AWFKQCJELLUWDY2PD3",
            "Q8HKQC3VMRM1M6M7ES",
        ])
    );
}

/// `test_dupancestor_empty`: Test empty IsDuplicatedAncestorOf rule.
#[test]
fn test_dupancestor_empty() {
    let _guard = lock();
    let res = filter_with_rules(
        vec![person::isduplicatedancestorof::CLASS.new_rule(args(&[""]), false, false)],
        "and",
    );
    assert_eq!(res, set(&[]));
}

/// `test_dupancestor_nonmatching`: Test non-matching IsDuplicatedAncestorOf rule.
#[test]
fn test_dupancestor_nonmatching() {
    let _guard = lock();
    let res = filter_with_rules(
        vec![person::isduplicatedancestorof::CLASS.new_rule(args(&["I0000"]), false, false)],
        "and",
    );
    assert_eq!(res, set(&[]));
}

/// `test_dupancestor_irregular`: Test irregular IsDuplicatedAncestorOf rule.
#[test]
fn test_dupancestor_irregular() {
    let _guard = lock();
    let res = filter_with_rules(
        vec![person::isduplicatedancestorof::CLASS.new_rule(args(&["ABCDEFG"]), false, false)],
        "and",
    );
    assert_eq!(res, set(&[]));
}

/// `test_dupancestor_matching`: Test matching IsDuplicatedAncestorOf rule.
#[test]
fn test_dupancestor_matching() {
    let _guard = lock();
    let res = filter_with_rules(
        vec![person::isduplicatedancestorof::CLASS.new_rule(args(&["I1631"]), false, false)],
        "and",
    );
    assert_eq!(res, set(&["D4VJQC09STQCWD393E", "I3VJQCUY5I6UR92507",]));
}

/// `test_isrelatedwith_empty`: Test empty IsRelatedWith rule.
#[test]
fn test_isrelatedwith_empty() {
    let _guard = lock();
    let res = filter_with_rules(
        vec![person::isrelatedwith::CLASS.new_rule(args(&[""]), false, false)],
        "and",
    );
    assert_eq!(res, set(&[]));
}

/// `test_isrelatedwith_nonmatching`: Test non-matching IsRelatedWith rule.
#[test]
fn test_isrelatedwith_nonmatching() {
    let _guard = lock();
    let res = filter_with_rules(
        vec![person::isrelatedwith::CLASS.new_rule(args(&["I0000"]), false, false)],
        "and",
    );
    assert_eq!(res, set(&["d5839c1237765987724", "d5839c126d11a754f46",]));
}

/// `test_isrelatedwith_irregular`: Test irregular IsRelatedWith rule.
#[test]
fn test_isrelatedwith_irregular() {
    let _guard = lock();
    let res = filter_with_rules(
        vec![person::isrelatedwith::CLASS.new_rule(args(&["ABCDEFG"]), false, false)],
        "and",
    );
    assert_eq!(res, set(&[]));
}

/// `test_isrelatedwith_matching`: Test matching IsRelatedWith rule.
#[test]
fn test_isrelatedwith_matching() {
    let _guard = lock();
    let res = filter_with_rules(
        vec![person::isrelatedwith::CLASS.new_rule(args(&["I1844"]), false, false)],
        "and",
    );
    assert_eq!(
        res,
        set(&[
            "0DTKQC6KBOS69LQJ35",
            "0TTKQCXXY59OCDPLV3",
            "2CUKQCFDVN3EZE2E4C",
            "3NTKQCZKLMIM6HYFE1",
            "3YTKQCK2W63W0MQBJE",
            "52UKQCFYXMFTKIGNBS",
            "5FTKQCKT9SDZ8TB03C",
            "7MTKQC1QNE4H5RF35S",
            "8KTKQC407A8CN5O68H",
            "8QTKQCN8ZKY5OWWJZF",
            "AHTKQCM2YFRW3AGSRL",
            "B0UKQC9A54F1GUB7NR",
            "B1UKQCBR49WB3134PN",
            "BBUKQC5GPRPDJHJAWU",
            "CGTKQC4WO8W3WSQRCX",
            "DOTKQCP1MG3VC8D7V2",
            "EUTKQCFATXRU431YY6",
            "EVTKQCHV2E2PODFD7C",
            "F3UKQC7ZV3EYVWTZ8O",
            "F4UKQCPK572VWU2YZQ",
            "FJTKQCJCMAHJOA9NHI",
            "FRTKQC3G6JBJAR2ZPX",
            "FZTKQCSTPIQ3C9JC46",
            "GETKQCPRC2W5YDUYM6",
            "HAUKQCM3GYGVTREGZS",
            "HITKQCWJSCZX2AN6NP",
            "HWTKQCSM28EI6WFDHP",
            "IXTKQC1BAU1F1WNXKB",
            "J2UKQC897I42M9VHDD",
            "KSTKQC018GNA7HDCAS",
            "LLTKQCX39KCXFSX0U4",
            "MYTKQCVCFOFM32H9GB",
            "NDTKQCN95VFLGJ21L",
            "O1UKQCJD5YHDRW887V",
            "PTTKQCYN0JR3ZZJNWR",
            "R6UKQC939L9FV62UGE",
            "RNTKQCMLGRRKQVKDPR",
            "SFTKQC26EJ2BYQCRIA",
            "T4UKQCYGECXGVNBWMY",
            "TQTKQCO897BNA1H93B",
            "TZTKQCR39A060AQ63C",
            "U0UKQCBZS0R6WW7LBS",
            "U3UKQCO30PWAK6JQBA",
            "UHTKQCORH3NTZ0FYL3",
            "UKTKQCSL3AUJIWTD2A",
            "WAUKQCOQ91QCJZWQ9U",
            "WBTKQCC775IAAGIWZD",
            "WUTKQCVQCUPFFOGUT8",
            "WVTKQCZC91I63LHEE7",
            "X8UKQCIDY21QIQBDVI",
            "X9UKQCFELSDAQ2TDP1",
            "YOTKQCEX2PLG03LZQS",
            "YRTKQCNDP343OD5OQJ",
        ])
    );
}

/// `test_isdefaultperson`: Test IsDefaultPerson rule.
#[test]
fn test_isdefaultperson() {
    let _guard = lock();
    let res = filter_with_rules(
        vec![person::isdefaultperson::CLASS.new_rule(args(&[]), false, false)],
        "and",
    );
    assert_eq!(res, set(&["GNUJQCL9MD64AM56OH",]));
}

/// `test_missingparent`: Test MissingParent rule.
#[test]
fn test_missingparent() {
    let _guard = lock();
    let res = filter_with_rules(
        vec![person::missingparent::CLASS.new_rule(args(&[]), false, false)],
        "and",
    );
    assert_eq!(res.len(), 868);
}

/// `test_multiplemarriages`: Test MultipleMarriages rule.
#[test]
fn test_multiplemarriages() {
    let _guard = lock();
    let res = filter_with_rules(
        vec![person::multiplemarriages::CLASS.new_rule(args(&[]), false, false)],
        "and",
    );
    assert_eq!(
        res,
        set(&[
            "0FQKQCOQD0VRVJPTSD",
            "0QLKQCFTQMNVGCV4GM",
            "0XVJQCJUNJY40WDSMA",
            "0YNKQC5U4EQGVNUZD8",
            "117KQCBB32RMTTV4G6",
            "1WUJQCHNH76G6YD3A",
            "242KQCBALBOD8ZK5VI",
            "44WJQCLCQIPZUB0UH",
            "4E4KQC1K4XUEX29IJO",
            "5F4KQCJRU8ZKL6SILT",
            "5FYJQC86G8EZ0L4E4B",
            "6YWJQC86FBVN0J6JS",
            "8G4KQCS6C1AOM6ZGR3",
            "9QUJQCCSWRZNSAPCR",
            "APWKQCI6YXAXBLC33I",
            "B3UJQCZHDXII99AWW4",
            "CAYJQCKOL49OF7XWB3",
            "CIYJQCF3UK12DL0S2Y",
            "D2OKQCGDNPT3BH4WH",
            "DI4KQC3S1AO27VWOLN",
            "DK2KQCJYW14VXUJ85",
            "DN3KQC1URTED410L3R",
            "ENTJQCZXQV1IRKJXUL",
            "FF2KQCRBSPCG1QY97",
            "H3XJQCFJ4FP4U2WGZC",
            "HI0KQCG9TGT5AAIPU",
            "I1EKQCGGDSUD8ILUW4",
            "I6HKQCQF72V2N56JQ5",
            "IH3KQCM1VZPRKLBLK7",
            "KYNKQCVA6FE65ONFIQ",
            "L6EKQCO8QYL2UO2MQO",
            "O5XKQC3V6BPJI13J24",
            "OCYJQCS8YT7JO8KIMO",
            "OEXJQCQJHF2BLSAAIS",
            "QBDKQCH2IU6N8IXMFE",
            "R1VKQCJWNP24VN7BO",
            "RJWJQCN1XKXRN5KMCP",
            "SHAKQCNY5IXO30GUAB",
            "SMWJQCXQ6I2GEXSPK9",
            "SS1KQCWWF9488Q330U",
            "UKYJQC70LIZQ11BP89",
            "X8BKQCSFF4AET5MY23",
            "XSKKQC6GGKLAYANWAF",
            "YRYJQCE3RF4U8A59UB",
            "ZN7KQC3RLB82EXF1QF",
            "ZQGKQCGHS67Q4IMHEG",
            "ZTVJQCTSMI85EGMXFM",
            "ZWNKQC9DAZ3C6UHUAV",
            "cc8205d872f532ab14e",
            "cc82060504445ab6deb",
        ])
    );
}

/// `test_nevermarried`: Test NeverMarried rule.
#[test]
fn test_nevermarried() {
    let _guard = lock();
    let res = filter_with_rules(
        vec![person::nevermarried::CLASS.new_rule(args(&[]), false, false)],
        "and",
    );
    assert_eq!(res.len(), 751);
}

/// `test_relationshipbookmarks`: Test RelationshipPathBetweenBookmarks rule.
#[test]
fn test_relationshipbookmarks() {
    let _guard = lock();
    let res = filter_with_rules(
        vec![person::relationshippathbetweenbookmarks::CLASS.new_rule(args(&[]), false, false)],
        "and",
    );
    assert_eq!(
        res,
        set(&[
            "35WJQC1B7T7NPV8OLV",
            "44WJQCLCQIPZUB0UH",
            "AWFKQCJELLUWDY2PD3",
            "D3WJQCCGV58IP8PNHZ",
            "Q8HKQC3VMRM1M6M7ES",
        ])
    );
}

/// `test_isdefaultperson_optimized`: Test IsDefaultPerson rule.
#[test]
fn test_isdefaultperson_optimized() {
    let _guard = lock();
    let rule = Arc::new(Counting {
        inner: person::isdefaultperson::CLASS.new_rule(args(&[]), false, false),
        calls: AtomicUsize::new(0),
    });
    let res = filter_with_rules(vec![rule.clone()], "and");
    assert_eq!(res, set(&["GNUJQCL9MD64AM56OH"]));
    // This used the optimizer, so it didn't loop through DB
    assert_eq!(rule.calls.load(Ordering::SeqCst), 1);
}
