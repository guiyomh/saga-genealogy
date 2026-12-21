//! Port of gramps/gen/filters/rules/citation/: the rules of the citation filters.
//!
//! Each rule with code of its own is in a module named after its Gramps file; the rules that are a base rule of gramps/gen/filters/rules/ under another name and description, and `HasIdOf`, are defined here.

pub mod hascitation;
pub mod hassource;
pub mod hassourceidof;
pub mod hassourcenoteregexp;
pub mod matchespagesubstringof;
pub mod matchesrepositoryfilter;
pub mod matchessourcefilter;
mod onsource;
pub mod regexpsourceidof;

use crate::filters::rules::{Msg, RuleClass};

/// `rules.citation.AllCitations`.
pub static ALL_CITATIONS: RuleClass = RuleClass {
    module: "citation",
    class_name: "AllCitations",
    labels: &[],
    name: Msg::tr("Every citation"),
    description: Msg::tr("Matches every citation in the database"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::everything::make,
};
/// `rules.citation.ChangedSince`.
pub static CHANGED_SINCE: RuleClass = RuleClass {
    module: "citation",
    class_name: "ChangedSince",
    labels: &[Msg::tr("Changed after:"), Msg::tr("but before:")],
    name: Msg::tr("Citations changed after <date time>"),
    description: Msg::tr(
        "Matches citation records changed after a specified date-time (yyyy-mm-dd hh:mm:ss) or in the range, if a second date-time is given.",
    ),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::changedsincebase::make,
};
/// `rules.citation.CitationPrivate`.
pub static CITATION_PRIVATE: RuleClass = RuleClass {
    module: "citation",
    class_name: "CitationPrivate",
    labels: &[],
    name: Msg::tr("Citations marked private"),
    description: Msg::tr("Matches citations that are indicated as private"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::isprivate::make,
};
/// `rules.citation.HasAttribute`.
pub static HAS_ATTRIBUTE: RuleClass = RuleClass {
    module: "citation",
    class_name: "HasAttribute",
    labels: &[Msg::tr("Citation attribute:"), Msg::tr("Value:")],
    name: Msg::tr("Citations with the attribute <attribute>"),
    description: Msg::tr("Matches citations with the attribute of a particular value"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::hasattributebase::make,
};
/// `rules.citation.HasGallery`.
pub static HAS_GALLERY: RuleClass = RuleClass {
    module: "citation",
    class_name: "HasGallery",
    labels: &[Msg::tr("Number of instances:"), Msg::tr("Number must be:")],
    name: Msg::tr("Citations with <count> media"),
    description: Msg::tr("Matches citations with a certain number of items in the gallery"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasgallerybase::make,
};
/// `rules.citation.HasIdOf`.
pub static HAS_ID_OF: RuleClass = RuleClass {
    module: "citation",
    class_name: "HasIdOf",
    labels: &[Msg::tr("ID:")],
    name: Msg::tr("Citation with <Id>"),
    description: Msg::tr("Matches a citation with a specified Gramps ID"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasgrampsid::make,
};
/// `rules.citation.HasNote`.
pub static HAS_NOTE: RuleClass = RuleClass {
    module: "citation",
    class_name: "HasNote",
    labels: &[Msg::tr("Number of instances:"), Msg::tr("Number must be:")],
    name: Msg::tr("Citations having <count> notes"),
    description: Msg::tr("Matches citations having a certain number of notes"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasnotebase::make,
};
/// `rules.citation.HasNoteMatchingSubstringOf`.
pub static HAS_NOTE_MATCHING_SUBSTRING_OF: RuleClass = RuleClass {
    module: "citation",
    class_name: "HasNoteMatchingSubstringOf",
    labels: &[Msg::tr("Substring:")],
    name: Msg::tr("Citations having notes containing <substring>"),
    description: Msg::tr("Matches citations whose notes contain text matching a substring"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasnotesubstrbase::make,
};
/// `rules.citation.HasNoteRegexp`.
pub static HAS_NOTE_REGEXP: RuleClass = RuleClass {
    module: "citation",
    class_name: "HasNoteRegexp",
    labels: &[Msg::tr("Text:")],
    name: Msg::tr("Citations having notes containing <text>"),
    description: Msg::tr(
        "Matches citations whose notes contain text matching a regular expression",
    ),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::hasnoteregexbase::make,
};
/// `rules.citation.HasNoteType`.
pub static HAS_NOTE_TYPE: RuleClass = RuleClass {
    module: "citation",
    class_name: "HasNoteType",
    labels: &[Msg::tr("Note type:")],
    name: Msg::tr("Citations with a note of type <type>"),
    description: Msg::tr("Matches citations with a note of the specified type"),
    category: Msg::tr("Note filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasnotetypebase::make,
};
/// `rules.citation.HasReferenceCountOf`.
pub static HAS_REFERENCE_COUNT_OF: RuleClass = RuleClass {
    module: "citation",
    class_name: "HasReferenceCountOf",
    labels: &[
        Msg::tr("Reference count must be:"),
        Msg::tr("Reference count:"),
    ],
    name: Msg::tr("Citations with a reference count of <count>"),
    description: Msg::tr("Matches citations with a certain reference count"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasreferencecountbase::make,
};
/// `rules.citation.HasTag`.
pub static HAS_TAG: RuleClass = RuleClass {
    module: "citation",
    class_name: "HasTag",
    labels: &[Msg::tr("Tag:")],
    name: Msg::tr("Citations with the <tag>"),
    description: Msg::tr("Matches citations with the particular tag"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hastagbase::make,
};
/// `rules.citation.MatchesFilter`.
pub static MATCHES_FILTER: RuleClass = RuleClass {
    module: "citation",
    class_name: "MatchesFilter",
    labels: &[Msg::tr("Filter name:")],
    name: Msg::tr("Citations matching the <filter>"),
    description: Msg::tr("Matches citations matched by the specified filter name"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: Some("Citation"),
    make: crate::filters::rules::matchesfilterbase::make,
};
/// `rules.citation.RegExpIdOf`.
pub static REG_EXP_ID_OF: RuleClass = RuleClass {
    module: "citation",
    class_name: "RegExpIdOf",
    labels: &[Msg::tr("Text:")],
    name: Msg::tr("Citations with Id containing <text>"),
    description: Msg::tr("Matches citations whose Gramps ID matches the regular expression"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::regexpidbase::make,
};

/// The classes above, by name.
pub(super) static THIN: &[&RuleClass] = &[
    &ALL_CITATIONS,
    &CHANGED_SINCE,
    &CITATION_PRIVATE,
    &HAS_ATTRIBUTE,
    &HAS_GALLERY,
    &HAS_ID_OF,
    &HAS_NOTE,
    &HAS_NOTE_MATCHING_SUBSTRING_OF,
    &HAS_NOTE_REGEXP,
    &HAS_NOTE_TYPE,
    &HAS_REFERENCE_COUNT_OF,
    &HAS_TAG,
    &MATCHES_FILTER,
    &REG_EXP_ID_OF,
];

/// The classes with code of their own, by name.
static OWN: &[&RuleClass] = &[
    &hascitation::CLASS,
    &hassource::CLASS,
    &hassourceidof::CLASS,
    &hassourcenoteregexp::CLASS,
    &matchespagesubstringof::CLASS,
    &matchesrepositoryfilter::CLASS,
    &matchessourcefilter::CLASS,
    &regexpsourceidof::CLASS,
];

/// The rule class of this module with that name.
pub fn lookup(name: &str) -> Option<&'static RuleClass> {
    THIN.iter()
        .chain(OWN)
        .copied()
        .find(|class| class.class_name == name)
}
