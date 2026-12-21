//! Port of gramps/gen/filters/rules/media/: the rules of the media filters.
//!
//! The rules that are a base rule of gramps/gen/filters/rules/ under another name and description, and `HasIdOf`, are here; each rule with code of its own is in its module.

pub mod hasmedia;

use crate::filters::rules::{Msg, RuleClass};

/// `rules.media.AllMedia`.
pub static ALL_MEDIA: RuleClass = RuleClass {
    module: "media",
    class_name: "AllMedia",
    labels: &[],
    name: Msg::tr("Every media object"),
    description: Msg::tr("Matches every media object in the database"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::everything::make,
};
/// `rules.media.ChangedSince`.
pub static CHANGED_SINCE: RuleClass = RuleClass {
    module: "media",
    class_name: "ChangedSince",
    labels: &[Msg::tr("Changed after:"), Msg::tr("but before:")],
    name: Msg::tr("Media objects changed after <date time>"),
    description: Msg::tr(
        "Matches media objects changed after a specified date:time (yyyy-mm-dd hh:mm:ss) or in the range, if a second date:time is given.",
    ),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::changedsincebase::make,
};
/// `rules.media.HasAttribute`.
pub static HAS_ATTRIBUTE: RuleClass = RuleClass {
    module: "media",
    class_name: "HasAttribute",
    labels: &[Msg::tr("Media attribute:"), Msg::tr("Value:")],
    name: Msg::tr("Media objects with the attribute <attribute>"),
    description: Msg::tr("Matches media objects with the attribute of a particular value"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::hasattributebase::make,
};
/// `rules.media.HasCitation`.
pub static HAS_CITATION: RuleClass = RuleClass {
    module: "media",
    class_name: "HasCitation",
    labels: &[
        Msg::tr("Volume/Page:"),
        Msg::tr("Date:"),
        Msg::tr("Confidence level:"),
    ],
    name: Msg::tr("Media with the <citation>"),
    description: Msg::tr("Matches media with a citation of a particular value"),
    category: Msg::tr("Citation/source filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::hascitationbase::make,
};
/// `rules.media.HasIdOf`.
pub static HAS_ID_OF: RuleClass = RuleClass {
    module: "media",
    class_name: "HasIdOf",
    labels: &[Msg::tr("ID:")],
    name: Msg::tr("Media object with <Id>"),
    description: Msg::tr("Matches a media object with a specified Gramps ID"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasgrampsid::make,
};
/// `rules.media.HasNoteMatchingSubstringOf`.
pub static HAS_NOTE_MATCHING_SUBSTRING_OF: RuleClass = RuleClass {
    module: "media",
    class_name: "HasNoteMatchingSubstringOf",
    labels: &[Msg::tr("Substring:")],
    name: Msg::tr("Media objects having notes containing <substring>"),
    description: Msg::tr("Matches media objects whose notes contain text matching a substring"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasnotesubstrbase::make,
};
/// `rules.media.HasNoteRegexp`.
pub static HAS_NOTE_REGEXP: RuleClass = RuleClass {
    module: "media",
    class_name: "HasNoteRegexp",
    labels: &[Msg::tr("Text:")],
    name: Msg::tr("Media objects having notes containing <text>"),
    description: Msg::tr(
        "Matches media objects whose notes contain text matching a regular expression",
    ),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::hasnoteregexbase::make,
};
/// `rules.media.HasReferenceCountOf`.
pub static HAS_REFERENCE_COUNT_OF: RuleClass = RuleClass {
    module: "media",
    class_name: "HasReferenceCountOf",
    labels: &[
        Msg::tr("Reference count must be:"),
        Msg::tr("Reference count:"),
    ],
    name: Msg::tr("Media objects with a reference count of <count>"),
    description: Msg::tr("Matches media objects with a certain reference count"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasreferencecountbase::make,
};
/// `rules.media.HasSourceCount`.
pub static HAS_SOURCE_COUNT: RuleClass = RuleClass {
    module: "media",
    class_name: "HasSourceCount",
    labels: &[Msg::tr("Number of instances:"), Msg::tr("Number must be:")],
    name: Msg::tr("Media with <count> sources"),
    description: Msg::tr("Matches media with a certain number of sources connected to it"),
    category: Msg::tr("Citation/source filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hassourcecountbase::make,
};
/// `rules.media.HasSourceOf`.
pub static HAS_SOURCE_OF: RuleClass = RuleClass {
    module: "media",
    class_name: "HasSourceOf",
    labels: &[Msg::tr("Source ID:")],
    name: Msg::tr("Media with the <source>"),
    description: Msg::tr("Matches media who have a particular source"),
    category: Msg::tr("Citation/source filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hassourceofbase::make,
};
/// `rules.media.HasTag`.
pub static HAS_TAG: RuleClass = RuleClass {
    module: "media",
    class_name: "HasTag",
    labels: &[Msg::tr("Tag:")],
    name: Msg::tr("Media objects with the <tag>"),
    description: Msg::tr("Matches media objects with the particular tag"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hastagbase::make,
};
/// `rules.media.MatchesFilter`.
pub static MATCHES_FILTER: RuleClass = RuleClass {
    module: "media",
    class_name: "MatchesFilter",
    labels: &[Msg::tr("Filter name:")],
    name: Msg::tr("Media objects matching the <filter>"),
    description: Msg::tr("Matches media objects matched by the specified filter name"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: Some("Media"),
    make: crate::filters::rules::matchesfilterbase::make,
};
/// `rules.media.MatchesSourceConfidence`.
pub static MATCHES_SOURCE_CONFIDENCE: RuleClass = RuleClass {
    module: "media",
    class_name: "MatchesSourceConfidence",
    labels: &[Msg::tr("Confidence level:")],
    name: Msg::tr("Media with a direct source >= <confidence level>"),
    description: Msg::tr("Matches media with at least one direct source with confidence level(s)"),
    category: Msg::tr("Citation/source filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::matchessourceconfidencebase::make,
};
/// `rules.media.MediaPrivate`.
pub static MEDIA_PRIVATE: RuleClass = RuleClass {
    module: "media",
    class_name: "MediaPrivate",
    labels: &[],
    name: Msg::tr("Media objects marked private"),
    description: Msg::tr("Matches Media objects that are indicated as private"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::isprivate::make,
};
/// `rules.media.RegExpIdOf`.
pub static REG_EXP_ID_OF: RuleClass = RuleClass {
    module: "media",
    class_name: "RegExpIdOf",
    labels: &[Msg::tr("Text:")],
    name: Msg::tr("Media objects with Id containing <text>"),
    description: Msg::tr("Matches media objects whose Gramps ID matches the regular expression"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::regexpidbase::make,
};

/// The classes above, by name.
pub(super) static THIN: &[&RuleClass] = &[
    &ALL_MEDIA,
    &CHANGED_SINCE,
    &HAS_ATTRIBUTE,
    &HAS_CITATION,
    &HAS_ID_OF,
    &HAS_NOTE_MATCHING_SUBSTRING_OF,
    &HAS_NOTE_REGEXP,
    &HAS_REFERENCE_COUNT_OF,
    &HAS_SOURCE_COUNT,
    &HAS_SOURCE_OF,
    &HAS_TAG,
    &MATCHES_FILTER,
    &MATCHES_SOURCE_CONFIDENCE,
    &MEDIA_PRIVATE,
    &REG_EXP_ID_OF,
];

/// The classes with code of their own, in their modules.
static OWN: &[&RuleClass] = &[&hasmedia::CLASS];

/// The rule class of this module with that name.
pub fn lookup(name: &str) -> Option<&'static RuleClass> {
    THIN.iter()
        .chain(OWN)
        .copied()
        .find(|class| class.class_name == name)
}
