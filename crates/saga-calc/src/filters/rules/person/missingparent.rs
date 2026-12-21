//! Port of gramps/gen/filters/rules/person/_missingparent.py: the people who are a child in no family, or in a family without a father or without a mother.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

use super::kin::person;

/// `rules.person.MissingParent`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "MissingParent",
    labels: &[],
    name: Msg::tr("People missing parents"),
    description: Msg::tr(
        "Matches people that are children in a family with less than two parents or are not children in any family.",
    ),
    category: Msg::tr("Family filters"),
    allow_regex: false,
    namespace: None,
    make: super::missingparent::make,
};

/// `MissingParent`.
#[derive(Debug)]
pub struct MissingParent {
    base: RuleBase,
}

/// `MissingParent(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(MissingParent {
        base: RuleBase::new(class, arg, use_regex, use_case),
    })
}

impl Rule for MissingParent {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let families = &person(obj, "parent_family_list")?.parent_family_list;
        if families.is_empty() {
            return Ok(true);
        }
        for family_handle in families {
            let family = db.get_family_from_handle(family_handle)?;
            let missing = |h: &Option<String>| h.as_deref().is_none_or(str::is_empty);
            if missing(&family.father_handle) || missing(&family.mother_handle) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
