//! Port of gramps/gen/filters/rules/person/_regexpname.py: the people with a name containing a text or matching a regular expression.

use std::sync::Arc;

use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::rules::person::make_person_rule;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};
use saga_model::surnamebase::SurnameBase;

/// `rules.person.RegExpName`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "RegExpName",
    labels: &[Msg::tr("Text:")],
    name: Msg::tr("People with a name matching <text>"),
    description: Msg::tr(
        "Matches people's names containing a substring or matching a regular expression",
    ),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make,
};

/// `RegExpName(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    make_person_rule(class, arg, use_regex, use_case, apply, "primary_name")
}

/// `apply_to_one`, which the family rules on the father, the mother and the children call.
pub fn apply(base: &RuleBase, _db: &dyn ReadDb, person: &Person) -> Result<bool, Error> {
    for name in std::iter::once(&person.primary_name).chain(&person.alternate_names) {
        for field in [
            name.first_name.clone(),
            name.suffix.clone(),
            name.title.clone(),
            name.nick.clone(),
            name.famnick.clone(),
            name.call.clone(),
            name.get_surname(),
        ] {
            if base.match_substring(0, &field)? {
                return Ok(true);
            }
        }
    }
    Ok(false)
}
