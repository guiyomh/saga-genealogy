//! Port of gramps/gen/filters/rules/source/: the rules of the source filters.
//!
//! Each rule with code of its own is in a module named after its Gramps file; the rules that are a base rule of gramps/gen/filters/rules/ under another name and description, and `HasIdOf`, are defined here.

pub mod hasrepository;
pub mod hasrepositorycallnumberref;
pub mod matchesrepositoryfilter;
pub mod matchestitlesubstringof;

use crate::filters::rules::{Msg, RuleClass};

/// `rules.source.AllSources`.
pub static ALL_SOURCES: RuleClass = RuleClass {
    module: "source",
    class_name: "AllSources",
    labels: &[],
    name: Msg::tr("Every source"),
    description: Msg::tr("Matches every source in the database"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::everything::make,
};
/// `rules.source.ChangedSince`.
pub static CHANGED_SINCE: RuleClass = RuleClass {
    module: "source",
    class_name: "ChangedSince",
    labels: &[Msg::tr("Changed after:"), Msg::tr("but before:")],
    name: Msg::tr("Sources changed after <date time>"),
    description: Msg::tr(
        "Matches source records changed after a specified date-time (yyyy-mm-dd hh:mm:ss) or in the range, if a second date-time is given.",
    ),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::changedsincebase::make,
};
/// `rules.source.HasAttribute`.
pub static HAS_ATTRIBUTE: RuleClass = RuleClass {
    module: "source",
    class_name: "HasAttribute",
    labels: &[Msg::tr("Source attribute:"), Msg::tr("Value:")],
    name: Msg::tr("Sources with the attribute <attribute>"),
    description: Msg::tr("Matches sources with the attribute of a particular value"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::hasattributebase::make,
};
/// `rules.source.HasGallery`.
pub static HAS_GALLERY: RuleClass = RuleClass {
    module: "source",
    class_name: "HasGallery",
    labels: &[Msg::tr("Number of instances:"), Msg::tr("Number must be:")],
    name: Msg::tr("Sources with <count> media"),
    description: Msg::tr("Matches sources with a certain number of items in the gallery"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasgallerybase::make,
};
/// `rules.source.HasIdOf`.
pub static HAS_ID_OF: RuleClass = RuleClass {
    module: "source",
    class_name: "HasIdOf",
    labels: &[Msg::tr("ID:")],
    name: Msg::tr("Source with <Id>"),
    description: Msg::tr("Matches a source with a specified Gramps ID"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasgrampsid::make,
};
/// `rules.source.HasNote`.
pub static HAS_NOTE: RuleClass = RuleClass {
    module: "source",
    class_name: "HasNote",
    labels: &[Msg::tr("Number of instances:"), Msg::tr("Number must be:")],
    name: Msg::tr("Sources having <count> notes"),
    description: Msg::tr("Matches sources having a certain number of notes"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasnotebase::make,
};
/// `rules.source.HasNoteMatchingSubstringOf`.
pub static HAS_NOTE_MATCHING_SUBSTRING_OF: RuleClass = RuleClass {
    module: "source",
    class_name: "HasNoteMatchingSubstringOf",
    labels: &[Msg::tr("Substring:")],
    name: Msg::tr("Sources having notes containing <substring>"),
    description: Msg::tr("Matches sources whose notes contain text matching a substring"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasnotesubstrbase::make,
};
/// `rules.source.HasNoteRegexp`.
pub static HAS_NOTE_REGEXP: RuleClass = RuleClass {
    module: "source",
    class_name: "HasNoteRegexp",
    labels: &[Msg::tr("Text:")],
    name: Msg::tr("Sources having notes containing <text>"),
    description: Msg::tr("Matches sources whose notes contain text matching a regular expression"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::hasnoteregexbase::make,
};
/// `rules.source.HasNoteType`.
pub static HAS_NOTE_TYPE: RuleClass = RuleClass {
    module: "source",
    class_name: "HasNoteType",
    labels: &[Msg::tr("Note type:")],
    name: Msg::tr("Sources with a note of type <type>"),
    description: Msg::tr("Matches sources with a note of the specified type"),
    category: Msg::tr("Note filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasnotetypebase::make,
};
/// `rules.source.HasReferenceCountOf`.
pub static HAS_REFERENCE_COUNT_OF: RuleClass = RuleClass {
    module: "source",
    class_name: "HasReferenceCountOf",
    labels: &[
        Msg::tr("Reference count must be:"),
        Msg::tr("Reference count:"),
    ],
    name: Msg::tr("Sources with a reference count of <count>"),
    description: Msg::tr("Matches sources with a certain reference count"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasreferencecountbase::make,
};
/// `rules.source.HasSource`.
pub static HAS_SOURCE: RuleClass = RuleClass {
    module: "source",
    class_name: "HasSource",
    labels: &[
        Msg::tr("Title:"),
        Msg::tr("Author:"),
        Msg::tr("Abbreviation:"),
        Msg::tr("Publication:"),
    ],
    name: Msg::tr("Sources matching parameters"),
    description: Msg::tr("Matches sources with particular parameters"),
    category: Msg::tr("Citation/source filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::hassourcebase::make,
};
/// `rules.source.HasTag`.
pub static HAS_TAG: RuleClass = RuleClass {
    module: "source",
    class_name: "HasTag",
    labels: &[Msg::tr("Tag:")],
    name: Msg::tr("Sources with the <tag>"),
    description: Msg::tr("Matches sources with the particular tag"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hastagbase::make,
};
/// `rules.source.MatchesFilter`.
pub static MATCHES_FILTER: RuleClass = RuleClass {
    module: "source",
    class_name: "MatchesFilter",
    labels: &[Msg::tr("Filter name:")],
    name: Msg::tr("Sources matching the <filter>"),
    description: Msg::tr("Matches sources matched by the specified filter name"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: Some("Source"),
    make: crate::filters::rules::matchesfilterbase::make,
};
/// `rules.source.RegExpIdOf`.
pub static REG_EXP_ID_OF: RuleClass = RuleClass {
    module: "source",
    class_name: "RegExpIdOf",
    labels: &[Msg::tr("Text:")],
    name: Msg::tr("Sources with Id containing <text>"),
    description: Msg::tr("Matches sources whose Gramps ID matches the regular expression"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::regexpidbase::make,
};
/// `rules.source.SourcePrivate`.
pub static SOURCE_PRIVATE: RuleClass = RuleClass {
    module: "source",
    class_name: "SourcePrivate",
    labels: &[],
    name: Msg::tr("Sources marked private"),
    description: Msg::tr("Matches sources that are indicated as private"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::isprivate::make,
};

/// The classes above, by name.
pub(super) static THIN: &[&RuleClass] = &[
    &ALL_SOURCES,
    &CHANGED_SINCE,
    &HAS_ATTRIBUTE,
    &HAS_GALLERY,
    &HAS_ID_OF,
    &HAS_NOTE,
    &HAS_NOTE_MATCHING_SUBSTRING_OF,
    &HAS_NOTE_REGEXP,
    &HAS_NOTE_TYPE,
    &HAS_REFERENCE_COUNT_OF,
    &HAS_SOURCE,
    &HAS_TAG,
    &MATCHES_FILTER,
    &REG_EXP_ID_OF,
    &SOURCE_PRIVATE,
];

/// The classes with code of their own, by name.
static OWN: &[&RuleClass] = &[
    &hasrepository::CLASS,
    &hasrepositorycallnumberref::CLASS,
    &matchesrepositoryfilter::CLASS,
    &matchestitlesubstringof::CLASS,
];

/// The rule class of this module with that name.
pub fn lookup(name: &str) -> Option<&'static RuleClass> {
    THIN.iter()
        .chain(OWN)
        .copied()
        .find(|class| class.class_name == name)
}
