//! Port of gramps/gen/filters/rules/repository/: the rules of the repository filters.
//!
//! Each rule with code of its own is in a module named after its Gramps file; the rules that are a base rule of gramps/gen/filters/rules/ under another name and description, and `HasIdOf`, are defined here.

pub mod hasrepo;
pub mod matchesnamesubstringof;

use crate::filters::rules::{Msg, RuleClass};

/// `rules.repository.AllRepos`.
pub static ALL_REPOS: RuleClass = RuleClass {
    module: "repository",
    class_name: "AllRepos",
    labels: &[],
    name: Msg::tr("Every repository"),
    description: Msg::tr("Matches every repository in the database"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::everything::make,
};
/// `rules.repository.ChangedSince`.
pub static CHANGED_SINCE: RuleClass = RuleClass {
    module: "repository",
    class_name: "ChangedSince",
    labels: &[Msg::tr("Changed after:"), Msg::tr("but before:")],
    name: Msg::tr("Repositories changed after <date time>"),
    description: Msg::tr(
        "Matches repository records changed after a specified date/time (yyyy-mm-dd hh:mm:ss) or in the range, if a second date/time is given.",
    ),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::changedsincebase::make,
};
/// `rules.repository.HasAttribute`.
pub static HAS_ATTRIBUTE: RuleClass = RuleClass {
    module: "repository",
    class_name: "HasAttribute",
    labels: &[Msg::tr("Repository attribute:"), Msg::tr("Value:")],
    name: Msg::tr("Repositories with the attribute <attribute>"),
    description: Msg::tr("Matches repositories with the attribute of a particular value"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::hasattributebase::make,
};
/// `rules.repository.HasIdOf`.
pub static HAS_ID_OF: RuleClass = RuleClass {
    module: "repository",
    class_name: "HasIdOf",
    labels: &[Msg::tr("ID:")],
    name: Msg::tr("Repository with <Id>"),
    description: Msg::tr("Matches a repository with a specified Gramps ID"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasgrampsid::make,
};
/// `rules.repository.HasNoteMatchingSubstringOf`.
pub static HAS_NOTE_MATCHING_SUBSTRING_OF: RuleClass = RuleClass {
    module: "repository",
    class_name: "HasNoteMatchingSubstringOf",
    labels: &[Msg::tr("Substring:")],
    name: Msg::tr("Repositories having notes containing <substring>"),
    description: Msg::tr("Matches repositories whose notes contain text matching a substring"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasnotesubstrbase::make,
};
/// `rules.repository.HasNoteRegexp`.
pub static HAS_NOTE_REGEXP: RuleClass = RuleClass {
    module: "repository",
    class_name: "HasNoteRegexp",
    labels: &[Msg::tr("Text:")],
    name: Msg::tr("Repositories having notes containing <text>"),
    description: Msg::tr(
        "Matches repositories whose notes contain text matching a regular expression",
    ),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::hasnoteregexbase::make,
};
/// `rules.repository.HasReferenceCountOf`.
pub static HAS_REFERENCE_COUNT_OF: RuleClass = RuleClass {
    module: "repository",
    class_name: "HasReferenceCountOf",
    labels: &[
        Msg::tr("Reference count must be:"),
        Msg::tr("Reference count:"),
    ],
    name: Msg::tr("Repositories with a reference count of <count>"),
    description: Msg::tr("Matches repositories with a certain reference count"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasreferencecountbase::make,
};
/// `rules.repository.HasTag`.
pub static HAS_TAG: RuleClass = RuleClass {
    module: "repository",
    class_name: "HasTag",
    labels: &[Msg::tr("Tag:")],
    name: Msg::tr("Repositories with the <tag>"),
    description: Msg::tr("Matches repositories with the particular tag"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hastagbase::make,
};
/// `rules.repository.MatchesFilter`.
pub static MATCHES_FILTER: RuleClass = RuleClass {
    module: "repository",
    class_name: "MatchesFilter",
    labels: &[Msg::tr("Filter name:")],
    name: Msg::tr("Repositories matching the <filter>"),
    description: Msg::tr("Matches repositories matched by the specified filter name"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: Some("Repository"),
    make: crate::filters::rules::matchesfilterbase::make,
};
/// `rules.repository.RegExpIdOf`.
pub static REG_EXP_ID_OF: RuleClass = RuleClass {
    module: "repository",
    class_name: "RegExpIdOf",
    labels: &[Msg::tr("Text:")],
    name: Msg::tr("Repositories with Id containing <text>"),
    description: Msg::tr("Matches repositories whose Gramps ID matches the regular expression"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::regexpidbase::make,
};
/// `rules.repository.RepoPrivate`.
pub static REPO_PRIVATE: RuleClass = RuleClass {
    module: "repository",
    class_name: "RepoPrivate",
    labels: &[],
    name: Msg::tr("Repositories marked private"),
    description: Msg::tr("Matches repositories that are indicated as private"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::isprivate::make,
};

/// The classes above, by name.
pub(super) static THIN: &[&RuleClass] = &[
    &ALL_REPOS,
    &CHANGED_SINCE,
    &HAS_ATTRIBUTE,
    &HAS_ID_OF,
    &HAS_NOTE_MATCHING_SUBSTRING_OF,
    &HAS_NOTE_REGEXP,
    &HAS_REFERENCE_COUNT_OF,
    &HAS_TAG,
    &MATCHES_FILTER,
    &REG_EXP_ID_OF,
    &REPO_PRIVATE,
];

/// The classes with code of their own, by name.
static OWN: &[&RuleClass] = &[&hasrepo::CLASS, &matchesnamesubstringof::CLASS];

/// The rule class of this module with that name.
pub fn lookup(name: &str) -> Option<&'static RuleClass> {
    THIN.iter()
        .chain(OWN)
        .copied()
        .find(|class| class.class_name == name)
}
