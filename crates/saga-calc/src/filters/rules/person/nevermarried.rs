//! Port of gramps/gen/filters/rules/person/_nevermarried.py: the people who are a parent in no family.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

use super::kin::person;

/// `rules.person.NeverMarried`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "NeverMarried",
    labels: &[],
    name: Msg::tr("People with no marriage records"),
    description: Msg::tr("Matches people who have no spouse"),
    category: Msg::tr("Family filters"),
    allow_regex: false,
    namespace: None,
    make: super::nevermarried::make,
};

/// `NeverMarried`.
#[derive(Debug)]
pub struct NeverMarried {
    base: RuleBase,
}

/// `NeverMarried(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(NeverMarried {
        base: RuleBase::new(class, arg, use_regex, use_case),
    })
}

impl Rule for NeverMarried {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        Ok(person(obj, "family_list")?.family_list.is_empty())
    }
}
