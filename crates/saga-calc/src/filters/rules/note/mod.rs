//! Port of gramps/gen/filters/rules/note/: the rules of the note filters.
//!
//! The rules that are a base rule of gramps/gen/filters/rules/ under another name and description, and `HasIdOf`, are here; each rule with code of its own is in its module.

pub mod hasnote;
pub mod hastype;
pub mod matchesregexpof;
pub mod matchessubstringof;

use crate::filters::rules::{Msg, RuleClass};

/// `rules.note.AllNotes`.
pub static ALL_NOTES: RuleClass = RuleClass {
    module: "note",
    class_name: "AllNotes",
    labels: &[],
    name: Msg::tr("Every note"),
    description: Msg::tr("Matches every note in the database"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::everything::make,
};
/// `rules.note.ChangedSince`.
pub static CHANGED_SINCE: RuleClass = RuleClass {
    module: "note",
    class_name: "ChangedSince",
    labels: &[Msg::tr("Changed after:"), Msg::tr("but before:")],
    name: Msg::tr("Notes changed after <date time>"),
    description: Msg::tr(
        "Matches note records changed after a specified date-time (yyyy-mm-dd hh:mm:ss) or in the range, if a second date-time is given.",
    ),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::changedsincebase::make,
};
/// `rules.note.HasIdOf`.
pub static HAS_ID_OF: RuleClass = RuleClass {
    module: "note",
    class_name: "HasIdOf",
    labels: &[Msg::tr("ID:")],
    name: Msg::tr("Note with <Id>"),
    description: Msg::tr("Matches a note with a specified Gramps ID"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasgrampsid::make,
};
/// `rules.note.HasReferenceCountOf`.
pub static HAS_REFERENCE_COUNT_OF: RuleClass = RuleClass {
    module: "note",
    class_name: "HasReferenceCountOf",
    labels: &[
        Msg::tr("Reference count must be:"),
        Msg::tr("Reference count:"),
    ],
    name: Msg::tr("Notes with a reference count of <count>"),
    description: Msg::tr("Matches notes with a certain reference count"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hasreferencecountbase::make,
};
/// `rules.note.HasTag`.
pub static HAS_TAG: RuleClass = RuleClass {
    module: "note",
    class_name: "HasTag",
    labels: &[Msg::tr("Tag:")],
    name: Msg::tr("Notes with the <tag>"),
    description: Msg::tr("Matches notes with the particular tag"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::hastagbase::make,
};
/// `rules.note.MatchesFilter`.
pub static MATCHES_FILTER: RuleClass = RuleClass {
    module: "note",
    class_name: "MatchesFilter",
    labels: &[Msg::tr("Filter name:")],
    name: Msg::tr("Notes matching the <filter>"),
    description: Msg::tr("Matches notes matched by the specified filter name"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: Some("Note"),
    make: crate::filters::rules::matchesfilterbase::make,
};
/// `rules.note.NotePrivate`.
pub static NOTE_PRIVATE: RuleClass = RuleClass {
    module: "note",
    class_name: "NotePrivate",
    labels: &[],
    name: Msg::tr("Notes marked private"),
    description: Msg::tr("Matches notes that are indicated as private"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: crate::filters::rules::isprivate::make,
};
/// `rules.note.RegExpIdOf`.
pub static REG_EXP_ID_OF: RuleClass = RuleClass {
    module: "note",
    class_name: "RegExpIdOf",
    labels: &[Msg::tr("Text:")],
    name: Msg::tr("Notes with Id containing <text>"),
    description: Msg::tr("Matches notes whose Gramps ID matches the regular expression"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: crate::filters::rules::regexpidbase::make,
};

/// The classes above, by name.
pub(super) static THIN: &[&RuleClass] = &[
    &ALL_NOTES,
    &CHANGED_SINCE,
    &HAS_ID_OF,
    &HAS_REFERENCE_COUNT_OF,
    &HAS_TAG,
    &MATCHES_FILTER,
    &NOTE_PRIVATE,
    &REG_EXP_ID_OF,
];

/// The classes with code of their own, in their modules.
static OWN: &[&RuleClass] = &[
    &hasnote::CLASS,
    &hastype::CLASS,
    &matchesregexpof::CLASS,
    &matchessubstringof::CLASS,
];

/// The rule class of this module with that name.
pub fn lookup(name: &str) -> Option<&'static RuleClass> {
    THIN.iter()
        .chain(OWN)
        .copied()
        .find(|class| class.class_name == name)
}
