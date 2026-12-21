//! Port of gramps/gen/filters/rules/person/_hasalternatename.py: the people with an alternate name.

use std::sync::Arc;

use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::rules::person::make_person_rule;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `rules.person.HasAlternateName`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "HasAlternateName",
    labels: &[],
    name: Msg::tr("People with an alternate name"),
    description: Msg::tr("Matches people with an alternate name"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make,
};

/// `HasAlternateName(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    make_person_rule(class, arg, use_regex, use_case, apply, "alternate_names")
}

/// `apply_to_one`.
pub fn apply(_base: &RuleBase, _db: &dyn ReadDb, person: &Person) -> Result<bool, Error> {
    Ok(!person.alternate_names.is_empty())
}
