//! Port of gramps/gen/filters/rules/person/_havealtfamilies.py: the people adopted by the father or the mother of one of their families.

use std::sync::Arc;

use saga_model::childreftype::ChildRefType;
use saga_model::grampstype::GrampsType;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

use super::kin::person;

/// `rules.person.HaveAltFamilies`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "HaveAltFamilies",
    labels: &[],
    name: Msg::tr("Adopted people"),
    description: Msg::tr("Matches people who were adopted"),
    category: Msg::tr("Family filters"),
    allow_regex: false,
    namespace: None,
    make: super::havealtfamilies::make,
};

/// `HaveAltFamilies`.
#[derive(Debug)]
pub struct HaveAltFamilies {
    base: RuleBase,
}

/// `HaveAltFamilies(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HaveAltFamilies {
        base: RuleBase::new(class, arg, use_regex, use_case),
    })
}

impl Rule for HaveAltFamilies {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let person = person(obj, "parent_family_list")?;
        for fhandle in &person.parent_family_list {
            let family = db.get_family_from_handle(fhandle)?;
            // `[ref for ref in family.child_ref_list if ref.ref == person.handle][0]`, an `IndexError` when the person is not a child of the family.
            let child_ref = family
                .child_ref_list
                .iter()
                .find(|child_ref| child_ref.r#ref == person.handle)
                .ok_or_else(Error::index)?;
            if child_ref.frel.value() == ChildRefType::ADOPTED
                || child_ref.mrel.value() == ChildRefType::ADOPTED
            {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
