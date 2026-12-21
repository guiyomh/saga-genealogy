//! Port of gramps/gen/filters/rules/person/_multiplemarriages.py: the people who are a parent in more than one family.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

use super::kin::person;

/// `rules.person.MultipleMarriages`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "MultipleMarriages",
    labels: &[],
    name: Msg::tr("People with multiple marriage records"),
    description: Msg::tr("Matches people who have more than one spouse"),
    category: Msg::tr("Family filters"),
    allow_regex: false,
    namespace: None,
    make: super::multiplemarriages::make,
};

/// `MultipleMarriages`.
#[derive(Debug)]
pub struct MultipleMarriages {
    base: RuleBase,
}

/// `MultipleMarriages(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(MultipleMarriages {
        base: RuleBase::new(class, arg, use_regex, use_case),
    })
}

impl Rule for MultipleMarriages {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        Ok(person(obj, "family_list")?.family_list.len() > 1)
    }
}
