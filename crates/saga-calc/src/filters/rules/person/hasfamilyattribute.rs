//! Port of gramps/gen/filters/rules/person/_hasfamilyattribute.py: the people with a family attribute of a value.

use std::sync::Arc;

use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::rules::person::make_person_rule;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};
use saga_model::grampstype::GrampsType;

/// `rules.person.HasFamilyAttribute`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "HasFamilyAttribute",
    labels: &[Msg::tr("Family attribute:"), Msg::tr("Value:")],
    name: Msg::tr("People with the family <attribute>"),
    description: Msg::tr("Matches people with the family attribute of a particular value"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make,
};

/// `HasFamilyAttribute(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    make_person_rule(class, arg, use_regex, use_case, apply, "family_list")
}

/// `apply_to_one`: the attribute's name is compared to the type as Gramps' `==` compares a string to a type, with its custom string or its translated name.
pub fn apply(base: &RuleBase, db: &dyn ReadDb, person: &Person) -> Result<bool, Error> {
    let name = base.arg(0)?;
    if name.is_empty() {
        return Ok(false);
    }
    for family_handle in &person.family_list {
        let family = db.get_family_from_handle(family_handle)?;
        for attr in &family.attribute_list {
            let name_match = attr.r#type.eq_str(&name);
            let value_match = base.match_substring(1, &attr.value)?;
            if name_match && value_match {
                return Ok(true);
            }
        }
    }
    Ok(false)
}
