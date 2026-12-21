//! Port of gramps/gen/filters/rules/person/_havechildren.py: the people with a family that has children.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

use super::kin::person;

/// `rules.person.HaveChildren`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "HaveChildren",
    labels: &[],
    name: Msg::tr("People with children"),
    description: Msg::tr("Matches people who have children"),
    category: Msg::tr("Family filters"),
    allow_regex: false,
    namespace: None,
    make: super::havechildren::make,
};

/// `HaveChildren`.
#[derive(Debug)]
pub struct HaveChildren {
    base: RuleBase,
}

/// `HaveChildren(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HaveChildren {
        base: RuleBase::new(class, arg, use_regex, use_case),
    })
}

impl Rule for HaveChildren {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        for family_handle in &person(obj, "family_list")?.family_list {
            if !db
                .get_family_from_handle(family_handle)?
                .child_ref_list
                .is_empty()
            {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
