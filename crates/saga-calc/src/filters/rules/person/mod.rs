//! Port of gramps/gen/filters/rules/person/: the rules of the person filters.
//!
//! The rules here are the ones that are a base rule of gramps/gen/filters/rules/ under another name and description, `HasIdOf`, and `Everyone`, which is `Everything`; the rules with code of their own are still to port (`port/ledger/units/gen-filters.md`).

use crate::filters::rules::{Msg, RuleClass};

/// `rules.person.ChangedSince`.
pub static CHANGED_SINCE: RuleClass = RuleClass {
    module: "person",
    class_name: "ChangedSince",
    labels: &[Msg::tr("Changed after:"), Msg::tr("but before:")],
    name: Msg::tr("Persons changed after <date time>"),
    description: Msg::tr(
        "Matches person records changed after a specified date-time (yyyy-mm-dd hh:mm:ss) or in the range, if a second date-time is given.",
    ),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::changedsincebase::make,
};
/// `rules.person.HasAttribute`.
pub static HAS_ATTRIBUTE: RuleClass = RuleClass {
    module: "person",
    class_name: "HasAttribute",
    labels: &[Msg::tr("Personal attribute:"), Msg::tr("Value:")],
    name: Msg::tr("People with the personal <attribute>"),
    description: Msg::tr("Matches people with the personal attribute of a particular value"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::hasattributebase::make,
};
/// `rules.person.HasCitation`.
pub static HAS_CITATION: RuleClass = RuleClass {
    module: "person",
    class_name: "HasCitation",
    labels: &[
        Msg::tr("Volume/Page:"),
        Msg::tr("Date:"),
        Msg::tr("Confidence level:"),
    ],
    name: Msg::tr("People with the <citation>"),
    description: Msg::tr("Matches people with a citation of a particular value"),
    category: Msg::tr("Citation/source filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::hascitationbase::make,
};
/// `rules.person.HasIdOf`.
pub static HAS_ID_OF: RuleClass = RuleClass {
    module: "person",
    class_name: "HasIdOf",
    labels: &[Msg::tr("ID:")],
    name: Msg::tr("Person with <Id>"),
    description: Msg::tr("Matches person with a specified Gramps ID"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasgrampsid::make,
};
/// `rules.person.HasLDS`.
pub static HAS_LDS: RuleClass = RuleClass {
    module: "person",
    class_name: "HasLDS",
    labels: &[Msg::tr("Number of instances:"), Msg::tr("Number must be:")],
    name: Msg::tr("People with <count> LDS events"),
    description: Msg::tr("Matches people with a certain number of LDS events"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasldsbase::make,
};
/// `rules.person.HasNote`.
pub static HAS_NOTE: RuleClass = RuleClass {
    module: "person",
    class_name: "HasNote",
    labels: &[Msg::tr("Number of instances:"), Msg::tr("Number must be:")],
    name: Msg::tr("People having <count> notes"),
    description: Msg::tr("Matches people having a certain number of notes"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasnotebase::make,
};
/// `rules.person.HasNoteMatchingSubstringOf`.
pub static HAS_NOTE_MATCHING_SUBSTRING_OF: RuleClass = RuleClass {
    module: "person",
    class_name: "HasNoteMatchingSubstringOf",
    labels: &[Msg::tr("Substring:")],
    name: Msg::tr("People having notes containing <substring>"),
    description: Msg::tr("Matches people whose notes contain text matching a substring"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasnotesubstrbase::make,
};
/// `rules.person.HasNoteRegexp`.
pub static HAS_NOTE_REGEXP: RuleClass = RuleClass {
    module: "person",
    class_name: "HasNoteRegexp",
    labels: &[Msg::tr("Text:")],
    name: Msg::tr("People having notes containing <text>"),
    description: Msg::tr("Matches people whose notes contain text matching a regular expression"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::hasnoteregexbase::make,
};
/// `rules.person.HasNoteType`.
pub static HAS_NOTE_TYPE: RuleClass = RuleClass {
    module: "person",
    class_name: "HasNoteType",
    labels: &[Msg::tr("Note type:")],
    name: Msg::tr("People with a note of type <type>"),
    description: Msg::tr("Matches people with a note of the specified type"),
    category: Msg::tr("Note filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasnotetypebase::make,
};
/// `rules.person.HasSourceCount`.
pub static HAS_SOURCE_COUNT: RuleClass = RuleClass {
    module: "person",
    class_name: "HasSourceCount",
    labels: &[Msg::tr("Number of instances:"), Msg::tr("Number must be:")],
    name: Msg::tr("People with <count> sources"),
    description: Msg::tr("Matches people with a certain number of sources connected to it"),
    category: Msg::tr("Citation/source filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hassourcecountbase::make,
};
/// `rules.person.HasSourceOf`.
pub static HAS_SOURCE_OF: RuleClass = RuleClass {
    module: "person",
    class_name: "HasSourceOf",
    labels: &[Msg::tr("Source ID:")],
    name: Msg::tr("People with the <source>"),
    description: Msg::tr("Matches people who have a particular source"),
    category: Msg::tr("Citation/source filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hassourceofbase::make,
};
/// `rules.person.HasTag`.
pub static HAS_TAG: RuleClass = RuleClass {
    module: "person",
    class_name: "HasTag",
    labels: &[Msg::tr("Tag:")],
    name: Msg::tr("People with the <tag>"),
    description: Msg::tr("Matches people with the particular tag"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hastagbase::make,
};
/// `rules.person.MatchesEventFilter`.
pub static MATCHES_EVENT_FILTER: RuleClass = RuleClass {
    module: "person",
    class_name: "MatchesEventFilter",
    labels: &[Msg::tr("Event filter name:")],
    name: Msg::tr("Persons with events matching the <event filter>"),
    description: Msg::tr("Matches persons who have events that match a certain event filter"),
    category: Msg::tr("Event filters"),
    allow_regex: false,
    namespace: Some("Event"),
    make: crate::filters::rules::matcheseventfilterbase::make,
};
/// `rules.person.MatchesFilter`.
pub static MATCHES_FILTER: RuleClass = RuleClass {
    module: "person",
    class_name: "MatchesFilter",
    labels: &[Msg::tr("Filter name:")],
    name: Msg::tr("People matching the <filter>"),
    description: Msg::tr("Matches people matched by the specified filter name"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: Some("Person"),
    make: crate::filters::rules::matchesfilterbase::make,
};
/// `rules.person.MatchesSourceConfidence`.
pub static MATCHES_SOURCE_CONFIDENCE: RuleClass = RuleClass {
    module: "person",
    class_name: "MatchesSourceConfidence",
    labels: &[Msg::tr("Confidence level:")],
    name: Msg::tr("Persons with at least one direct source >= <confidence level>"),
    description: Msg::tr(
        "Matches persons with at least one direct source with confidence level(s)",
    ),
    category: Msg::tr("Citation/source filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::matchessourceconfidencebase::make,
};
/// `rules.person.PeoplePrivate`.
pub static PEOPLE_PRIVATE: RuleClass = RuleClass {
    module: "person",
    class_name: "PeoplePrivate",
    labels: &[],
    name: Msg::tr("People marked private"),
    description: Msg::tr("Matches people that are indicated as private"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::isprivate::make,
};
/// `rules.person.PeoplePublic`.
pub static PEOPLE_PUBLIC: RuleClass = RuleClass {
    module: "person",
    class_name: "PeoplePublic",
    labels: &[],
    name: Msg::tr("People not marked private"),
    description: Msg::tr("Matches people that are not indicated as private"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::ispublic::make,
};
/// `rules.person.RegExpIdOf`.
pub static REG_EXP_ID_OF: RuleClass = RuleClass {
    module: "person",
    class_name: "RegExpIdOf",
    labels: &[Msg::tr("Text:")],
    name: Msg::tr("People with Id containing <text>"),
    description: Msg::tr("Matches people whose Gramps ID matches the regular expression"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::regexpidbase::make,
};

/// `rules.person.Everyone`: the `Everything` of people, which Gramps writes again.
pub static EVERYONE: RuleClass = RuleClass {
    module: "person",
    class_name: "Everyone",
    labels: &[],
    name: Msg::tr("Everyone"),
    description: Msg::tr("Matches everyone in the database"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::everything::make,
};

/// The classes above, by name.
pub(super) static THIN: &[&RuleClass] = &[
    &EVERYONE,
    &CHANGED_SINCE,
    &HAS_ATTRIBUTE,
    &HAS_CITATION,
    &HAS_ID_OF,
    &HAS_LDS,
    &HAS_NOTE,
    &HAS_NOTE_MATCHING_SUBSTRING_OF,
    &HAS_NOTE_REGEXP,
    &HAS_NOTE_TYPE,
    &HAS_SOURCE_COUNT,
    &HAS_SOURCE_OF,
    &HAS_TAG,
    &MATCHES_EVENT_FILTER,
    &MATCHES_FILTER,
    &MATCHES_SOURCE_CONFIDENCE,
    &PEOPLE_PRIVATE,
    &PEOPLE_PUBLIC,
    &REG_EXP_ID_OF,
];

/// The rule class of this module with that name.
pub fn lookup(name: &str) -> Option<&'static RuleClass> {
    THIN.iter().copied().find(|class| class.class_name == name)
}
