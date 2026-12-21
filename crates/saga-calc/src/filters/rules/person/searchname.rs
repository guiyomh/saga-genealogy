//! Port of gramps/gen/filters/rules/person/_searchname.py: the people with a name containing a text, ignoring case.

use std::sync::Arc;

use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::rules::person::make_person_rule;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};
use saga_model::surnamebase::SurnameBase;

/// `rules.person.SearchName`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "SearchName",
    labels: &[Msg::tr("Substring:")],
    name: Msg::tr("People matching the <name>"),
    description: Msg::tr("Matches people with a specified (partial) name"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make,
};

/// `SearchName(arg, use_regex, use_case)`.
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
    let src = base.arg(0)?.to_uppercase();
    if src.is_empty() {
        return Ok(false);
    }
    for name in std::iter::once(&person.primary_name).chain(&person.alternate_names) {
        for field in [
            name.first_name.clone(),
            name.get_surname(),
            name.suffix.clone(),
            name.title.clone(),
            name.nick.clone(),
            name.famnick.clone(),
            name.call.clone(),
        ] {
            if field.to_uppercase().contains(&src) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}
