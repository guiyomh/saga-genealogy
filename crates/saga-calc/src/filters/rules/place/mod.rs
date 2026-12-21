//! Port of gramps/gen/filters/rules/place/: the rules of the place filters.
//!
//! Each rule with code of its own is in a module named after its Gramps file; the rules that are a base rule of gramps/gen/filters/rules/ under another name and description, and `HasIdOf`, are defined here.

pub mod hasdata;
pub mod hasnolatorlon;
pub mod hasplace;
pub mod hastitle;
pub mod inlatlonneighborhood;
pub mod isenclosedby;
pub mod matcheseventfilter;
pub mod withinarea;

use crate::filters::rules::{Msg, RuleClass};

/// `rules.place.AllPlaces`.
pub static ALL_PLACES: RuleClass = RuleClass {
    module: "place",
    class_name: "AllPlaces",
    labels: &[],
    name: Msg::tr("Every place"),
    description: Msg::tr("Matches every place in the database"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::everything::make,
};
/// `rules.place.ChangedSince`.
pub static CHANGED_SINCE: RuleClass = RuleClass {
    module: "place",
    class_name: "ChangedSince",
    labels: &[Msg::tr("Changed after:"), Msg::tr("but before:")],
    name: Msg::tr("Places changed after <date time>"),
    description: Msg::tr(
        "Matches place records changed after a specified date-time (yyyy-mm-dd hh:mm:ss) or in the range, if a second date-time is given.",
    ),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::changedsincebase::make,
};
/// `rules.place.HasCitation`.
pub static HAS_CITATION: RuleClass = RuleClass {
    module: "place",
    class_name: "HasCitation",
    labels: &[
        Msg::tr("Volume/Page:"),
        Msg::tr("Date:"),
        Msg::tr("Confidence level:"),
    ],
    name: Msg::tr("Place with the <citation>"),
    description: Msg::tr("Matches places with a citation of a particular value"),
    category: Msg::tr("Citation/source filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::hascitationbase::make,
};
/// `rules.place.HasGallery`.
pub static HAS_GALLERY: RuleClass = RuleClass {
    module: "place",
    class_name: "HasGallery",
    labels: &[Msg::tr("Number of instances:"), Msg::tr("Number must be:")],
    name: Msg::tr("Places with <count> media"),
    description: Msg::tr("Matches places with a certain number of items in the gallery"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasgallerybase::make,
};
/// `rules.place.HasIdOf`.
pub static HAS_ID_OF: RuleClass = RuleClass {
    module: "place",
    class_name: "HasIdOf",
    labels: &[Msg::tr("ID:")],
    name: Msg::tr("Place with <Id>"),
    description: Msg::tr("Matches a place with a specified Gramps ID"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasgrampsid::make,
};
/// `rules.place.HasNote`.
pub static HAS_NOTE: RuleClass = RuleClass {
    module: "place",
    class_name: "HasNote",
    labels: &[Msg::tr("Number of instances:"), Msg::tr("Number must be:")],
    name: Msg::tr("Places having <count> notes"),
    description: Msg::tr("Matches places having a certain number of notes"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasnotebase::make,
};
/// `rules.place.HasNoteMatchingSubstringOf`.
pub static HAS_NOTE_MATCHING_SUBSTRING_OF: RuleClass = RuleClass {
    module: "place",
    class_name: "HasNoteMatchingSubstringOf",
    labels: &[Msg::tr("Substring:")],
    name: Msg::tr("Places having notes containing <substring>"),
    description: Msg::tr("Matches places whose notes contain text matching a substring"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasnotesubstrbase::make,
};
/// `rules.place.HasNoteRegexp`.
pub static HAS_NOTE_REGEXP: RuleClass = RuleClass {
    module: "place",
    class_name: "HasNoteRegexp",
    labels: &[Msg::tr("Text:")],
    name: Msg::tr("Places having notes containing <text>"),
    description: Msg::tr("Matches places whose notes contain text matching a regular expression"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::hasnoteregexbase::make,
};
/// `rules.place.HasNoteType`.
pub static HAS_NOTE_TYPE: RuleClass = RuleClass {
    module: "place",
    class_name: "HasNoteType",
    labels: &[Msg::tr("Note type:")],
    name: Msg::tr("Places with a note of type <type>"),
    description: Msg::tr("Matches places with a note of the specified type"),
    category: Msg::tr("Note filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasnotetypebase::make,
};
/// `rules.place.HasReferenceCountOf`.
pub static HAS_REFERENCE_COUNT_OF: RuleClass = RuleClass {
    module: "place",
    class_name: "HasReferenceCountOf",
    labels: &[
        Msg::tr("Reference count must be:"),
        Msg::tr("Reference count:"),
    ],
    name: Msg::tr("Places with a reference count of <count>"),
    description: Msg::tr("Matches places with a certain reference count"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasreferencecountbase::make,
};
/// `rules.place.HasSourceCount`.
pub static HAS_SOURCE_COUNT: RuleClass = RuleClass {
    module: "place",
    class_name: "HasSourceCount",
    labels: &[Msg::tr("Number of instances:"), Msg::tr("Number must be:")],
    name: Msg::tr("Place with <count> sources"),
    description: Msg::tr("Matches places with a certain number of sources connected to it"),
    category: Msg::tr("Citation/source filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hassourcecountbase::make,
};
/// `rules.place.HasSourceOf`.
pub static HAS_SOURCE_OF: RuleClass = RuleClass {
    module: "place",
    class_name: "HasSourceOf",
    labels: &[Msg::tr("Source ID:")],
    name: Msg::tr("Places with the <source>"),
    description: Msg::tr("Matches places who have a particular source"),
    category: Msg::tr("Citation/source filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hassourceofbase::make,
};
/// `rules.place.HasTag`.
pub static HAS_TAG: RuleClass = RuleClass {
    module: "place",
    class_name: "HasTag",
    labels: &[Msg::tr("Tag:")],
    name: Msg::tr("Places with the <tag>"),
    description: Msg::tr("Matches places with the particular tag"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hastagbase::make,
};
/// `rules.place.MatchesFilter`.
pub static MATCHES_FILTER: RuleClass = RuleClass {
    module: "place",
    class_name: "MatchesFilter",
    labels: &[Msg::tr("Filter name:")],
    name: Msg::tr("Places matching the <filter>"),
    description: Msg::tr("Matches places matched by the specified filter name"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: Some("Place"),
    make: crate::filters::rules::matchesfilterbase::make,
};
/// `rules.place.MatchesSourceConfidence`.
pub static MATCHES_SOURCE_CONFIDENCE: RuleClass = RuleClass {
    module: "place",
    class_name: "MatchesSourceConfidence",
    labels: &[Msg::tr("Confidence level:")],
    name: Msg::tr("Place with a direct source >= <confidence level>"),
    description: Msg::tr("Matches places with at least one direct source with confidence level(s)"),
    category: Msg::tr("Citation/source filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::matchessourceconfidencebase::make,
};
/// `rules.place.PlacePrivate`.
pub static PLACE_PRIVATE: RuleClass = RuleClass {
    module: "place",
    class_name: "PlacePrivate",
    labels: &[],
    name: Msg::tr("Places marked private"),
    description: Msg::tr("Matches places that are indicated as private"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::isprivate::make,
};
/// `rules.place.RegExpIdOf`.
pub static REG_EXP_ID_OF: RuleClass = RuleClass {
    module: "place",
    class_name: "RegExpIdOf",
    labels: &[Msg::tr("Text:")],
    name: Msg::tr("Places with Id containing <text>"),
    description: Msg::tr("Matches places whose Gramps ID matches the regular expression"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::regexpidbase::make,
};

/// The classes above, by name.
pub(super) static THIN: &[&RuleClass] = &[
    &ALL_PLACES,
    &CHANGED_SINCE,
    &HAS_CITATION,
    &HAS_GALLERY,
    &HAS_ID_OF,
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
    &PLACE_PRIVATE,
    &REG_EXP_ID_OF,
];

/// The classes with code of their own, by name.
static OWN: &[&RuleClass] = &[
    &hasdata::CLASS,
    &hasnolatorlon::CLASS,
    &hasplace::CLASS,
    &hastitle::CLASS,
    &inlatlonneighborhood::CLASS,
    &isenclosedby::CLASS,
    &matcheseventfilter::CLASS,
    &withinarea::CLASS,
];

/// The rule class of this module with that name.
pub fn lookup(name: &str) -> Option<&'static RuleClass> {
    THIN.iter()
        .chain(OWN)
        .copied()
        .find(|class| class.class_name == name)
}
