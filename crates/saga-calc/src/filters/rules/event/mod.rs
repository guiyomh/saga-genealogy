//! Port of gramps/gen/filters/rules/event/: the rules of the event filters.
//!
//! The rules that are a base rule of gramps/gen/filters/rules/ under another name and description, and `HasIdOf`, are here; each rule with code of its own is in its module.

pub mod hasdata;
pub mod hasdayofweek;
pub mod hastype;
pub mod matchespersonfilter;
pub mod matchesplacefilter;

use crate::filters::rules::{Msg, RuleClass};

/// `rules.event.AllEvents`.
pub static ALL_EVENTS: RuleClass = RuleClass {
    module: "event",
    class_name: "AllEvents",
    labels: &[],
    name: Msg::tr("Every event"),
    description: Msg::tr("Matches every event in the database"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::everything::make,
};
/// `rules.event.ChangedSince`.
pub static CHANGED_SINCE: RuleClass = RuleClass {
    module: "event",
    class_name: "ChangedSince",
    labels: &[Msg::tr("Changed after:"), Msg::tr("but before:")],
    name: Msg::tr("Events changed after <date time>"),
    description: Msg::tr(
        "Matches event records changed after a specified date/time (yyyy-mm-dd hh:mm:ss) or in the range, if a second date/time is given.",
    ),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::changedsincebase::make,
};
/// `rules.event.EventPrivate`.
pub static EVENT_PRIVATE: RuleClass = RuleClass {
    module: "event",
    class_name: "EventPrivate",
    labels: &[],
    name: Msg::tr("Events marked private"),
    description: Msg::tr("Matches events that are indicated as private"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::isprivate::make,
};
/// `rules.event.HasAttribute`.
pub static HAS_ATTRIBUTE: RuleClass = RuleClass {
    module: "event",
    class_name: "HasAttribute",
    labels: &[Msg::tr("Event attribute:"), Msg::tr("Value:")],
    name: Msg::tr("Events with the attribute <attribute>"),
    description: Msg::tr("Matches events with the event attribute of a particular value"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::hasattributebase::make,
};
/// `rules.event.HasCitation`.
pub static HAS_CITATION: RuleClass = RuleClass {
    module: "event",
    class_name: "HasCitation",
    labels: &[
        Msg::tr("Volume/Page:"),
        Msg::tr("Date:"),
        Msg::tr("Confidence level:"),
    ],
    name: Msg::tr("Events with the <citation>"),
    description: Msg::tr("Matches events with a citation of a particular value"),
    category: Msg::tr("Citation/source filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::hascitationbase::make,
};
/// `rules.event.HasEvent`.
pub static HAS_EVENT: RuleClass = RuleClass {
    module: "event",
    class_name: "HasEvent",
    labels: &[
        Msg::tr("Event type:"),
        Msg::tr("Date:"),
        Msg::tr("Place:"),
        Msg::tr("Description:"),
        Msg::tr("Main Participants:"),
    ],
    name: Msg::tr("Events matching parameters"),
    description: Msg::tr("Matches events with particular parameters"),
    category: Msg::tr("Event filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::haseventbase::make,
};
/// `rules.event.HasGallery`.
pub static HAS_GALLERY: RuleClass = RuleClass {
    module: "event",
    class_name: "HasGallery",
    labels: &[Msg::tr("Number of instances:"), Msg::tr("Number must be:")],
    name: Msg::tr("Events with <count> media"),
    description: Msg::tr("Matches events with a certain number of items in the gallery"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasgallerybase::make,
};
/// `rules.event.HasIdOf`.
pub static HAS_ID_OF: RuleClass = RuleClass {
    module: "event",
    class_name: "HasIdOf",
    labels: &[Msg::tr("ID:")],
    name: Msg::tr("Event with <Id>"),
    description: Msg::tr("Matches an event with a specified Gramps ID"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasgrampsid::make,
};
/// `rules.event.HasNote`.
pub static HAS_NOTE: RuleClass = RuleClass {
    module: "event",
    class_name: "HasNote",
    labels: &[Msg::tr("Number of instances:"), Msg::tr("Number must be:")],
    name: Msg::tr("Events having <count> notes"),
    description: Msg::tr("Matches events having a certain number of notes"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasnotebase::make,
};
/// `rules.event.HasNoteMatchingSubstringOf`.
pub static HAS_NOTE_MATCHING_SUBSTRING_OF: RuleClass = RuleClass {
    module: "event",
    class_name: "HasNoteMatchingSubstringOf",
    labels: &[Msg::tr("Substring:")],
    name: Msg::tr("Events having notes containing <substring>"),
    description: Msg::tr("Matches events whose notes contain text matching a substring"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasnotesubstrbase::make,
};
/// `rules.event.HasNoteRegexp`.
pub static HAS_NOTE_REGEXP: RuleClass = RuleClass {
    module: "event",
    class_name: "HasNoteRegexp",
    labels: &[Msg::tr("Text:")],
    name: Msg::tr("Events having notes containing <text>"),
    description: Msg::tr("Matches events whose notes contain text matching a regular expression"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::hasnoteregexbase::make,
};
/// `rules.event.HasNoteType`.
pub static HAS_NOTE_TYPE: RuleClass = RuleClass {
    module: "event",
    class_name: "HasNoteType",
    labels: &[Msg::tr("Note type:")],
    name: Msg::tr("Events with a note of type <type>"),
    description: Msg::tr("Matches events with a note of the specified type"),
    category: Msg::tr("Note filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasnotetypebase::make,
};
/// `rules.event.HasReferenceCountOf`.
pub static HAS_REFERENCE_COUNT_OF: RuleClass = RuleClass {
    module: "event",
    class_name: "HasReferenceCountOf",
    labels: &[
        Msg::tr("Reference count must be:"),
        Msg::tr("Reference count:"),
    ],
    name: Msg::tr("Events with a reference count of <count>"),
    description: Msg::tr("Matches events with a certain reference count"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasreferencecountbase::make,
};
/// `rules.event.HasSourceCount`.
pub static HAS_SOURCE_COUNT: RuleClass = RuleClass {
    module: "event",
    class_name: "HasSourceCount",
    labels: &[Msg::tr("Number of instances:"), Msg::tr("Number must be:")],
    name: Msg::tr("Events with <count> sources"),
    description: Msg::tr("Matches events with a certain number of sources connected to it"),
    category: Msg::tr("Citation/source filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hassourcecountbase::make,
};
/// `rules.event.HasTag`.
pub static HAS_TAG: RuleClass = RuleClass {
    module: "event",
    class_name: "HasTag",
    labels: &[Msg::tr("Tag:")],
    name: Msg::tr("Events with the <tag>"),
    description: Msg::tr("Matches events with the particular tag"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hastagbase::make,
};
/// `rules.event.MatchesFilter`.
pub static MATCHES_FILTER: RuleClass = RuleClass {
    module: "event",
    class_name: "MatchesFilter",
    labels: &[Msg::tr("Filter name:")],
    name: Msg::tr("Events matching the <filter>"),
    description: Msg::tr("Matches events matched by the specified filter name"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: Some("Event"),
    make: crate::filters::rules::matchesfilterbase::make,
};
/// `rules.event.MatchesSourceConfidence`.
pub static MATCHES_SOURCE_CONFIDENCE: RuleClass = RuleClass {
    module: "event",
    class_name: "MatchesSourceConfidence",
    labels: &[Msg::tr("Confidence level:")],
    name: Msg::tr("Events with at least one direct source >= <confidence level>"),
    description: Msg::tr("Matches events with at least one direct source with confidence level(s)"),
    category: Msg::tr("Citation/source filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::matchessourceconfidencebase::make,
};
/// `rules.event.MatchesSourceFilter`.
pub static MATCHES_SOURCE_FILTER: RuleClass = RuleClass {
    module: "event",
    class_name: "MatchesSourceFilter",
    labels: &[Msg::tr("Source filter name:")],
    name: Msg::tr("Events with source matching the <source filter>"),
    description: Msg::tr("Matches events with sources that match the specified source filter name"),
    category: Msg::tr("Citation/source filters"),
    allow_regex: false,
    namespace: Some("Source"),
    make: crate::filters::rules::matchessourcefilterbase::make,
};
/// `rules.event.RegExpIdOf`.
pub static REG_EXP_ID_OF: RuleClass = RuleClass {
    module: "event",
    class_name: "RegExpIdOf",
    labels: &[Msg::tr("Text:")],
    name: Msg::tr("Events with Id containing <text>"),
    description: Msg::tr("Matches events whose Gramps ID matches the regular expression"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::regexpidbase::make,
};

/// The classes above, by name.
pub(super) static THIN: &[&RuleClass] = &[
    &ALL_EVENTS,
    &CHANGED_SINCE,
    &EVENT_PRIVATE,
    &HAS_ATTRIBUTE,
    &HAS_CITATION,
    &HAS_EVENT,
    &HAS_GALLERY,
    &HAS_ID_OF,
    &HAS_NOTE,
    &HAS_NOTE_MATCHING_SUBSTRING_OF,
    &HAS_NOTE_REGEXP,
    &HAS_NOTE_TYPE,
    &HAS_REFERENCE_COUNT_OF,
    &HAS_SOURCE_COUNT,
    &HAS_TAG,
    &MATCHES_FILTER,
    &MATCHES_SOURCE_CONFIDENCE,
    &MATCHES_SOURCE_FILTER,
    &REG_EXP_ID_OF,
];

/// The classes with code of their own, in their modules.
static OWN: &[&RuleClass] = &[
    &hasdata::CLASS,
    &hasdayofweek::CLASS,
    &hastype::CLASS,
    &matchespersonfilter::CLASS,
    &matchesplacefilter::CLASS,
];

/// The rule class of this module with that name.
pub fn lookup(name: &str) -> Option<&'static RuleClass> {
    THIN.iter()
        .chain(OWN)
        .copied()
        .find(|class| class.class_name == name)
}
