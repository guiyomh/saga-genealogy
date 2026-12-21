//! Port of gramps/gen/filters/rules/person/_hasunknowngender.py: the people of unknown gender.

use std::sync::Arc;

use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::rules::person::make_person_rule;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `rules.person.HasUnknownGender`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "HasUnknownGender",
    labels: &[],
    name: Msg::tr("People with unknown gender"),
    description: Msg::tr("Matches all people with unknown gender"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make,
};

/// `HasUnknownGender(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    make_person_rule(class, arg, use_regex, use_case, apply, "gender")
}

/// `apply_to_one`.
pub fn apply(_base: &RuleBase, _db: &dyn ReadDb, person: &Person) -> Result<bool, Error> {
    Ok(person.gender == Person::UNKNOWN)
}
