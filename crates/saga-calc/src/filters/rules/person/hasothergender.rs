//! Port of gramps/gen/filters/rules/person/_hasothergender.py: the people who are neither male nor female.

use std::sync::Arc;

use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::rules::person::make_person_rule;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `rules.person.HasOtherGender`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "HasOtherGender",
    labels: &[],
    name: Msg::tr("People who are neither male nor female"),
    description: Msg::tr("Matches all people with other gender"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make,
};

/// `HasOtherGender(arg, use_regex, use_case)`.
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
    Ok(person.gender == Person::OTHER)
}
