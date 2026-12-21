//! Port of gramps/gen/filters/rules/person/_disconnected.py: the people who are neither a child nor a parent in any family.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

use super::kin::person;

/// `rules.person.Disconnected`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "Disconnected",
    labels: &[],
    name: Msg::tr("Disconnected people"),
    description: Msg::tr(
        "Matches people that have no family relationships to any other person in the database",
    ),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: super::disconnected::make,
};

/// `Disconnected`.
#[derive(Debug)]
pub struct Disconnected {
    base: RuleBase,
}

/// `Disconnected(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(Disconnected {
        base: RuleBase::new(class, arg, use_regex, use_case),
    })
}

impl Rule for Disconnected {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let person = person(obj, "parent_family_list")?;
        Ok(person.parent_family_list.is_empty() && person.family_list.is_empty())
    }
}
