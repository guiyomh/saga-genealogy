//! Port of gramps/gen/filters/rules/person/: the rules of the person filters.
//!
//! The rules here are the ones that are a base rule of gramps/gen/filters/rules/ under another name and description, `HasIdOf`, and `Everyone`, which is `Everything`; the rules with code of their own are in a module each.

use crate::filters::rules::{Msg, RuleClass};

// The rules on the person's own records, names and events.
pub mod familywithincompleteevent;
pub mod hasaddress;
pub mod hasaddresstext;
pub mod hasalternatename;
pub mod hasassociation;
pub mod hasbirth;
pub mod hasdeath;
pub mod hasevent;
pub mod hasfamilyattribute;
pub mod hasfamilyevent;
pub mod hasgallery;
pub mod hasnameof;
pub mod hasnameorigintype;
pub mod hasnametype;
pub mod hasnickname;
pub mod hasothergender;
pub mod hasrelationship;
pub mod hassoundexname;
pub mod hastextmatchingregexpof;
pub mod hastextmatchingsubstringof;
pub mod hasunknowngender;
pub mod incompletenames;
pub mod isfemale;
pub mod ismale;
pub mod iswitness;
pub mod matchidof;
pub mod nobirthdate;
pub mod nodeathdate;
pub mod personwithincompleteevent;
pub mod probablyalive;
pub mod regexpname;
pub mod searchname;

// The kinship rules.
pub mod deeprelationshippathbetween;
pub mod disconnected;
pub mod hascommonancestorwith;
pub mod hascommonancestorwithfiltermatch;
pub mod havealtfamilies;
pub mod havechildren;
pub mod isancestorof;
pub mod isancestoroffiltermatch;
pub mod isbookmarked;
pub mod ischildoffiltermatch;
pub mod isdefaultperson;
pub mod isdescendantfamilyof;
pub mod isdescendantfamilyoffiltermatch;
pub mod isdescendantof;
pub mod isdescendantoffiltermatch;
pub mod isduplicatedancestorof;
pub mod islessthannthgenerationancestorof;
pub mod islessthannthgenerationancestorofbookmarked;
pub mod islessthannthgenerationancestorofdefaultperson;
pub mod islessthannthgenerationdescendantof;
pub mod ismorethannthgenerationancestorof;
pub mod ismorethannthgenerationdescendantof;
pub mod isparentoffiltermatch;
pub mod isrelatedwith;
pub mod issiblingoffiltermatch;
pub mod isspouseoffiltermatch;
mod kin;
pub mod missingparent;
pub mod multiplemarriages;
pub mod nevermarried;
pub mod relationshippathbetween;
pub mod relationshippathbetweenbookmarks;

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

// The rules on the person's own records, names and events.

/// The rules on the person's own records, names and events, by name.
static RECORDS: &[&RuleClass] = &[
    &familywithincompleteevent::CLASS,
    &hasaddress::CLASS,
    &hasaddresstext::CLASS,
    &hasalternatename::CLASS,
    &hasassociation::CLASS,
    &hasbirth::CLASS,
    &hasdeath::CLASS,
    &hasevent::CLASS,
    &hasfamilyattribute::CLASS,
    &hasfamilyevent::CLASS,
    &hasgallery::CLASS,
    &hasnameof::CLASS,
    &hasnameorigintype::CLASS,
    &hasnametype::CLASS,
    &hasnickname::CLASS,
    &hasothergender::CLASS,
    &hasrelationship::CLASS,
    &hassoundexname::CLASS,
    &hastextmatchingregexpof::CLASS,
    &hastextmatchingsubstringof::CLASS,
    &hasunknowngender::CLASS,
    &incompletenames::CLASS,
    &isfemale::CLASS,
    &ismale::CLASS,
    &iswitness::CLASS,
    &matchidof::CLASS,
    &nobirthdate::CLASS,
    &nodeathdate::CLASS,
    &personwithincompleteevent::CLASS,
    &probablyalive::CLASS,
    &regexpname::CLASS,
    &searchname::CLASS,
];

/// The person a rule is applied to: Gramps raises the `AttributeError` of the attribute it reads on any other object.
pub(crate) fn person_of<'a>(
    obj: &'a crate::filters::Obj,
    attribute: &str,
) -> Result<&'a saga_model::person::Person, crate::filters::Error> {
    match obj {
        crate::filters::Obj::Person(person) => Ok(person),
        _ => Err(obj.no_attribute(attribute)),
    }
}

/// The `apply_to_one` of a person rule that has no state.
pub(crate) type ApplyPerson = fn(
    &crate::filters::RuleBase,
    &dyn crate::dbread::ReadDb,
    &saga_model::person::Person,
) -> Result<bool, crate::filters::Error>;

/// A person rule without `prepare`: its arguments and its `apply_to_one`.
#[derive(Debug)]
pub(crate) struct PersonRule {
    base: crate::filters::RuleBase,
    apply: ApplyPerson,
    /// The attribute Gramps reads first, for the error on another object.
    attribute: &'static str,
}

impl crate::filters::Rule for PersonRule {
    fn base(&self) -> &crate::filters::RuleBase {
        &self.base
    }

    fn apply_to_one(
        &self,
        db: &dyn crate::dbread::ReadDb,
        obj: &crate::filters::Obj,
    ) -> Result<bool, crate::filters::Error> {
        (self.apply)(&self.base, db, person_of(obj, self.attribute)?)
    }
}

/// The constructor of a person rule without `prepare`.
pub(crate) fn make_person_rule(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
    apply: ApplyPerson,
    attribute: &'static str,
) -> std::sync::Arc<dyn crate::filters::Rule> {
    std::sync::Arc::new(PersonRule {
        base: crate::filters::RuleBase::new(class, arg, use_regex, use_case),
        apply,
        attribute,
    })
}

/// The kinship rules, by name.
static KIN: &[&RuleClass] = &[
    &deeprelationshippathbetween::CLASS,
    &disconnected::CLASS,
    &hascommonancestorwith::CLASS,
    &hascommonancestorwithfiltermatch::CLASS,
    &havealtfamilies::CLASS,
    &havechildren::CLASS,
    &isancestorof::CLASS,
    &isancestoroffiltermatch::CLASS,
    &isbookmarked::CLASS,
    &ischildoffiltermatch::CLASS,
    &isdefaultperson::CLASS,
    &isdescendantfamilyof::CLASS,
    &isdescendantfamilyoffiltermatch::CLASS,
    &isdescendantof::CLASS,
    &isdescendantoffiltermatch::CLASS,
    &isduplicatedancestorof::CLASS,
    &islessthannthgenerationancestorof::CLASS,
    &islessthannthgenerationancestorofbookmarked::CLASS,
    &islessthannthgenerationancestorofdefaultperson::CLASS,
    &islessthannthgenerationdescendantof::CLASS,
    &ismorethannthgenerationancestorof::CLASS,
    &ismorethannthgenerationdescendantof::CLASS,
    &isparentoffiltermatch::CLASS,
    &isrelatedwith::CLASS,
    &issiblingoffiltermatch::CLASS,
    &isspouseoffiltermatch::CLASS,
    &missingparent::CLASS,
    &multiplemarriages::CLASS,
    &nevermarried::CLASS,
    &relationshippathbetween::CLASS,
    &relationshippathbetweenbookmarks::CLASS,
];

/// The rule class of this module with that name.
pub fn lookup(name: &str) -> Option<&'static RuleClass> {
    THIN.iter()
        .chain(RECORDS)
        .chain(KIN)
        .copied()
        .find(|class| class.class_name == name)
}
