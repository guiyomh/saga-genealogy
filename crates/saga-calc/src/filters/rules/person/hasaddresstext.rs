//! Port of gramps/gen/filters/rules/person/_hasaddresstext.py: the people with an address containing a text.

use std::sync::Arc;

use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::rules::person::make_person_rule;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};
use saga_model::baseobj::BaseObject;

/// `rules.person.HasAddressText`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "HasAddressText",
    labels: &[Msg::tr("Text:")],
    name: Msg::tr("People with an address containing <text>"),
    description: Msg::tr("Matches people with a personal address containing the given text"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make,
};

/// `HasAddressText(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    make_person_rule(class, arg, use_regex, use_case, apply, "address_list")
}

/// `apply_to_one`.
pub fn apply(base: &RuleBase, _db: &dyn ReadDb, person: &Person) -> Result<bool, Error> {
    for address in &person.address_list {
        for string in address.get_text_data_list() {
            if base.match_substring(0, &string)? {
                return Ok(true);
            }
        }
    }
    Ok(false)
}
