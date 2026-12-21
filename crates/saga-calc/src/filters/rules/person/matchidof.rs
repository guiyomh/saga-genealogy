//! Port of gramps/gen/filters/rules/person/_matchidof.py: the person whose Gramps ID contains a text.

use std::sync::Arc;

use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::rules::person::make_person_rule;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `rules.person.MatchIdOf`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "MatchIdOf",
    labels: &[Msg::tr("ID:")],
    name: Msg::tr("Person with <Id>"),
    description: Msg::tr("Matches person with a specified Gramps ID"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make,
};

/// `MatchIdOf(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    make_person_rule(class, arg, use_regex, use_case, apply, "gramps_id")
}

/// `apply_to_one`: `gramps_id.find(arg) != -1`.
pub fn apply(base: &RuleBase, _db: &dyn ReadDb, person: &Person) -> Result<bool, Error> {
    Ok(person
        .gramps_id
        .as_deref()
        .unwrap_or_default()
        .contains(base.arg(0)?.as_str()))
}
