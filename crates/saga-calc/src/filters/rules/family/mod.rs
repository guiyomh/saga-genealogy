//! Port of gramps/gen/filters/rules/family/: the rules of the family filters.
//!
//! The rules that are a base rule of gramps/gen/filters/rules/ under another name and description, and `HasIdOf`, are here; each rule with code of its own is in its module; the rules built on the name rules of people (`ChildHasNameOf`, `RegExpFatherName`, `SearchMotherName` and the others) share `membername.rs`.

pub mod childhasidof;
pub mod fatherhasidof;
pub mod hasevent;
pub mod hasreltype;
pub mod hastwins;
pub mod isancestorof;
pub mod isbookmarked;
pub mod isdescendantof;
pub mod motherhasidof;

use crate::filters::rules::{Msg, RuleClass};

// The rules on the names of the father, the mother and the children.
pub mod childhasnameof;
pub mod fatherhasnameof;
pub mod membername;
pub mod motherhasnameof;
pub mod regexpchildname;
pub mod regexpfathername;
pub mod regexpmothername;
pub mod searchchildname;
pub mod searchfathername;
pub mod searchmothername;

/// `rules.family.AllFamilies`.
pub static ALL_FAMILIES: RuleClass = RuleClass {
    module: "family",
    class_name: "AllFamilies",
    labels: &[],
    name: Msg::tr("Every family"),
    description: Msg::tr("Matches every family in the database"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::everything::make,
};
/// `rules.family.ChangedSince`.
pub static CHANGED_SINCE: RuleClass = RuleClass {
    module: "family",
    class_name: "ChangedSince",
    labels: &[Msg::tr("Changed after:"), Msg::tr("but before:")],
    name: Msg::tr("Families changed after <date time>"),
    description: Msg::tr(
        "Matches family records changed after a specified date-time (yyyy-mm-dd hh:mm:ss) or in the range, if a second date-time is given.",
    ),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::changedsincebase::make,
};
/// `rules.family.FamilyPrivate`.
pub static FAMILY_PRIVATE: RuleClass = RuleClass {
    module: "family",
    class_name: "FamilyPrivate",
    labels: &[],
    name: Msg::tr("Families marked private"),
    description: Msg::tr("Matches families that are indicated as private"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::isprivate::make,
};
/// `rules.family.HasAttribute`.
pub static HAS_ATTRIBUTE: RuleClass = RuleClass {
    module: "family",
    class_name: "HasAttribute",
    labels: &[Msg::tr("Family attribute:"), Msg::tr("Value:")],
    name: Msg::tr("Families with the family <attribute>"),
    description: Msg::tr("Matches families with the family attribute of a particular value"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::hasattributebase::make,
};
/// `rules.family.HasCitation`.
pub static HAS_CITATION: RuleClass = RuleClass {
    module: "family",
    class_name: "HasCitation",
    labels: &[
        Msg::tr("Volume/Page:"),
        Msg::tr("Date:"),
        Msg::tr("Confidence level:"),
    ],
    name: Msg::tr("Families with the <citation>"),
    description: Msg::tr("Matches families with a citation of a particular value"),
    category: Msg::tr("Citation/source filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::hascitationbase::make,
};
/// `rules.family.HasGallery`.
pub static HAS_GALLERY: RuleClass = RuleClass {
    module: "family",
    class_name: "HasGallery",
    labels: &[Msg::tr("Number of instances:"), Msg::tr("Number must be:")],
    name: Msg::tr("Families with <count> media"),
    description: Msg::tr("Matches families with a certain number of items in the gallery"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasgallerybase::make,
};
/// `rules.family.HasIdOf`.
pub static HAS_ID_OF: RuleClass = RuleClass {
    module: "family",
    class_name: "HasIdOf",
    labels: &[Msg::tr("ID:")],
    name: Msg::tr("Family with <Id>"),
    description: Msg::tr("Matches a family with a specified Gramps ID"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasgrampsid::make,
};
/// `rules.family.HasLDS`.
pub static HAS_LDS: RuleClass = RuleClass {
    module: "family",
    class_name: "HasLDS",
    labels: &[Msg::tr("Number of instances:"), Msg::tr("Number must be:")],
    name: Msg::tr("Families with <count> LDS events"),
    description: Msg::tr("Matches families with a certain number of LDS events"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasldsbase::make,
};
/// `rules.family.HasNote`.
pub static HAS_NOTE: RuleClass = RuleClass {
    module: "family",
    class_name: "HasNote",
    labels: &[Msg::tr("Number of instances:"), Msg::tr("Number must be:")],
    name: Msg::tr("Families having <count> notes"),
    description: Msg::tr("Matches families having a certain number notes"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasnotebase::make,
};
/// `rules.family.HasNoteMatchingSubstringOf`.
pub static HAS_NOTE_MATCHING_SUBSTRING_OF: RuleClass = RuleClass {
    module: "family",
    class_name: "HasNoteMatchingSubstringOf",
    labels: &[Msg::tr("Substring:")],
    name: Msg::tr("Families having notes containing <substring>"),
    description: Msg::tr("Matches families whose notes contain text matching a substring"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasnotesubstrbase::make,
};
/// `rules.family.HasNoteRegexp`.
pub static HAS_NOTE_REGEXP: RuleClass = RuleClass {
    module: "family",
    class_name: "HasNoteRegexp",
    labels: &[Msg::tr("Text:")],
    name: Msg::tr("Families having notes containing <text>"),
    description: Msg::tr("Matches families whose notes contain text matching a regular expression"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::hasnoteregexbase::make,
};
/// `rules.family.HasNoteType`.
pub static HAS_NOTE_TYPE: RuleClass = RuleClass {
    module: "family",
    class_name: "HasNoteType",
    labels: &[Msg::tr("Note type:")],
    name: Msg::tr("Families with a note of type <type>"),
    description: Msg::tr("Matches families with a note of the specified type"),
    category: Msg::tr("Note filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasnotetypebase::make,
};
/// `rules.family.HasReferenceCountOf`.
pub static HAS_REFERENCE_COUNT_OF: RuleClass = RuleClass {
    module: "family",
    class_name: "HasReferenceCountOf",
    labels: &[
        Msg::tr("Reference count must be:"),
        Msg::tr("Reference count:"),
    ],
    name: Msg::tr("Families with a reference count of <count>"),
    description: Msg::tr("Matches family objects with a certain reference count"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasreferencecountbase::make,
};
/// `rules.family.HasSourceCount`.
pub static HAS_SOURCE_COUNT: RuleClass = RuleClass {
    module: "family",
    class_name: "HasSourceCount",
    labels: &[Msg::tr("Number of instances:"), Msg::tr("Number must be:")],
    name: Msg::tr("Families with <count> sources"),
    description: Msg::tr("Matches families with a certain number of sources connected to it"),
    category: Msg::tr("Citation/source filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hassourcecountbase::make,
};
/// `rules.family.HasSourceOf`.
pub static HAS_SOURCE_OF: RuleClass = RuleClass {
    module: "family",
    class_name: "HasSourceOf",
    labels: &[Msg::tr("Source ID:")],
    name: Msg::tr("Families with the <source>"),
    description: Msg::tr("Matches families who have a particular source"),
    category: Msg::tr("Citation/source filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hassourceofbase::make,
};
/// `rules.family.HasTag`.
pub static HAS_TAG: RuleClass = RuleClass {
    module: "family",
    class_name: "HasTag",
    labels: &[Msg::tr("Tag:")],
    name: Msg::tr("Families with the <tag>"),
    description: Msg::tr("Matches families with the particular tag"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hastagbase::make,
};
/// `rules.family.MatchesFilter`.
pub static MATCHES_FILTER: RuleClass = RuleClass {
    module: "family",
    class_name: "MatchesFilter",
    labels: &[Msg::tr("Filter name:")],
    name: Msg::tr("Families matching the <filter>"),
    description: Msg::tr("Matches families matched by the specified filter name"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: Some("Family"),
    make: crate::filters::rules::matchesfilterbase::make,
};
/// `rules.family.MatchesSourceConfidence`.
pub static MATCHES_SOURCE_CONFIDENCE: RuleClass = RuleClass {
    module: "family",
    class_name: "MatchesSourceConfidence",
    labels: &[Msg::tr("Confidence level:")],
    name: Msg::tr("Families with at least one direct source >= <confidence level>"),
    description: Msg::tr(
        "Matches families with at least one direct source with confidence level(s)",
    ),
    category: Msg::tr("Citation/source filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::matchessourceconfidencebase::make,
};
/// `rules.family.RegExpIdOf`.
pub static REG_EXP_ID_OF: RuleClass = RuleClass {
    module: "family",
    class_name: "RegExpIdOf",
    labels: &[Msg::tr("Text:")],
    name: Msg::tr("Families with Id containing <text>"),
    description: Msg::tr("Matches families whose Gramps ID matches the regular expression"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::regexpidbase::make,
};

/// The classes above, by name.
pub(super) static THIN: &[&RuleClass] = &[
    &ALL_FAMILIES,
    &CHANGED_SINCE,
    &FAMILY_PRIVATE,
    &HAS_ATTRIBUTE,
    &HAS_CITATION,
    &HAS_GALLERY,
    &HAS_ID_OF,
    &HAS_LDS,
    &HAS_NOTE,
    &HAS_NOTE_MATCHING_SUBSTRING_OF,
    &HAS_NOTE_REGEXP,
    &HAS_NOTE_TYPE,
    &HAS_REFERENCE_COUNT_OF,
    &HAS_SOURCE_COUNT,
    &HAS_SOURCE_OF,
    &HAS_TAG,
    &MATCHES_FILTER,
    &MATCHES_SOURCE_CONFIDENCE,
    &REG_EXP_ID_OF,
];

/// The classes with code of their own, in their modules.
static OWN: &[&RuleClass] = &[
    &childhasidof::CLASS,
    &fatherhasidof::CLASS,
    &hasevent::CLASS,
    &hasreltype::CLASS,
    &hastwins::CLASS,
    &isancestorof::CLASS,
    &isbookmarked::CLASS,
    &isdescendantof::CLASS,
    &motherhasidof::CLASS,
];

/// The rule class of this module with that name.
pub fn lookup(name: &str) -> Option<&'static RuleClass> {
    THIN.iter()
        .chain(OWN)
        .chain(BY_NAME)
        .copied()
        .find(|class| class.class_name == name)
}

/// The rules on the names of the father, the mother and the children, by name.
static BY_NAME: &[&RuleClass] = &[
    &childhasnameof::CLASS,
    &fatherhasnameof::CLASS,
    &motherhasnameof::CLASS,
    &regexpchildname::CLASS,
    &regexpfathername::CLASS,
    &regexpmothername::CLASS,
    &searchchildname::CLASS,
    &searchfathername::CLASS,
    &searchmothername::CLASS,
];
