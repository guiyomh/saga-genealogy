//! Port of gramps/gen/filters/rules/person/_hasnickname.py: the people with a nickname.

use std::sync::Arc;

use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::rules::person::make_person_rule;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `rules.person.HasNickname`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "HasNickname",
    labels: &[],
    name: Msg::tr("People with a nickname"),
    description: Msg::tr("Matches people with a nickname"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make,
};

/// `HasNickname(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    make_person_rule(class, arg, use_regex, use_case, apply, "get_nick_name")
}

/// `apply_to_one`.
pub fn apply(_base: &RuleBase, _db: &dyn ReadDb, person: &Person) -> Result<bool, Error> {
    Ok(!person.get_nick_name().is_empty())
}
