//! Port of gramps/gen/filters/rules/person/_incompletenames.py: the people with a name without a given name or a surname.

use std::sync::Arc;

use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::rules::person::make_person_rule;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};
use crate::pyconv::py_strip;

/// `rules.person.IncompleteNames`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "IncompleteNames",
    labels: &[],
    name: Msg::tr("People with incomplete names"),
    description: Msg::tr("Matches people with firstname or lastname missing"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make,
};

/// `IncompleteNames(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    make_person_rule(class, arg, use_regex, use_case, apply, "primary_name")
}

/// `apply_to_one`.
pub fn apply(_base: &RuleBase, _db: &dyn ReadDb, person: &Person) -> Result<bool, Error> {
    for name in std::iter::once(&person.primary_name).chain(&person.alternate_names) {
        if py_strip(&name.first_name).is_empty() {
            return Ok(true);
        }
        if name.surname_list.is_empty() {
            return Ok(true);
        }
        if name
            .surname_list
            .iter()
            .any(|surn| py_strip(&surn.surname).is_empty())
        {
            return Ok(true);
        }
    }
    Ok(false)
}
