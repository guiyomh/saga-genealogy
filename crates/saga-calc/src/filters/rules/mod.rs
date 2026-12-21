//! Port of gramps/gen/filters/rules/__init__.py: the filter rules, the base rules here and the rules of each namespace in its module.
//!
//! Gramps finds a rule class by its Python name; [`lookup`] finds it by its module and class name.

pub mod changedsincebase;
pub mod everything;
pub mod hasattributebase;
pub mod hascitationbase;
pub mod haseventbase;
pub mod hasgallerybase;
pub mod hasgrampsid;
pub mod hasldsbase;
pub mod hasnotebase;
pub mod hasnoteregexbase;
pub mod hasnotesubstrbase;
pub mod hasnotetypebase;
pub mod hasreferencecountbase;
pub mod hassourcebase;
pub mod hassourcecountbase;
pub mod hassourceofbase;
pub mod hastagbase;
pub mod hastextmatchingregexpof;
pub mod hastextmatchingsubstringof;
pub mod isprivate;
pub mod ispublic;
pub mod matcheseventfilterbase;
pub mod matchesfilterbase;
pub mod matchessourceconfidencebase;
pub mod matchessourcefilterbase;
pub mod regexpidbase;
pub mod rule;

pub mod citation;
pub mod event;
pub mod family;
pub mod media;
pub mod note;
pub mod person;
pub mod place;
pub mod repository;
pub mod source;

use std::sync::Mutex;

pub use rule::{Msg, Rule, RuleBase, RuleClass, py_int};

use crate::filters::Error;

/// The names `gramps.gen.filters.rules` exports.
static BASE: &[&RuleClass] = &[
    &rule::RULE,
    &everything::CLASS,
    &hasgrampsid::CLASS,
    &regexpidbase::CLASS,
    &isprivate::CLASS,
    &ispublic::CLASS,
    &hastextmatchingsubstringof::CLASS,
    &hastextmatchingregexpof::CLASS,
    &matchesfilterbase::CLASS,
    &matcheseventfilterbase::CLASS,
    &matchessourceconfidencebase::CLASS,
    &matchessourcefilterbase::CLASS,
    &changedsincebase::CLASS,
];

/// `rules.<module>.<name>`, or `rules.<name>` for the empty module: the rule class, `None` when there is none of that name.
pub fn lookup(module: &str, name: &str) -> Option<&'static RuleClass> {
    match module {
        "" => BASE.iter().copied().find(|class| class.class_name == name),
        "person" => person::lookup(name),
        "family" => family::lookup(name),
        "event" => event::lookup(name),
        "source" => source::lookup(name),
        "citation" => citation::lookup(name),
        "place" => place::lookup(name),
        "media" => media::lookup(name),
        "repository" => repository::lookup(name),
        "note" => note::lookup(name),
        _ => None,
    }
}

/// The `count_type` and `userSelectedCount` of the rules that count something, once prepared.
#[derive(Debug, Default)]
pub struct CountState {
    prepared: Mutex<Option<(u8, i64)>>,
}

impl CountState {
    /// `prepare`: `less than` is 0, `greater than` 2, anything else 1; the count is a Python `int`.
    pub fn prepare(&self, count_type: &str, count: &str) -> Result<(), Error> {
        let count_type = match count_type {
            "less than" => 0,
            "greater than" => 2,
            _ => 1,
        };
        let count = py_int(count)?;
        *self.prepared.lock().unwrap_or_else(|e| e.into_inner()) = Some((count_type, count));
        Ok(())
    }

    /// Whether `count` is less than, greater than or equal to the count of the rule.
    pub fn matches(&self, base: &RuleBase, count: usize) -> Result<bool, Error> {
        let (count_type, selected) = self
            .prepared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .ok_or_else(|| Error::attribute(base.class().class_name, "count_type"))?;
        let count = i64::try_from(count).unwrap_or(i64::MAX);
        Ok(match count_type {
            0 => count < selected,
            2 => count > selected,
            _ => count == selected,
        })
    }
}
