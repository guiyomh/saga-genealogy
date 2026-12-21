//! Port of gramps/gen/filters/rules/family/_hastwins.py: the families with two birth children born on the same date.

use std::sync::Arc;

use saga_model::childreftype::ChildRefType;
use saga_model::grampstype::GrampsType;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `rules.family.HasTwins`.
pub static CLASS: RuleClass = RuleClass {
    module: "family",
    class_name: "HasTwins",
    labels: &[],
    name: Msg::tr("Families with twins"),
    description: Msg::tr("Matches families with twins"),
    category: Msg::tr("Child filters"),
    allow_regex: false,
    namespace: None,
    make,
};

/// `HasTwins`.
#[derive(Debug)]
pub struct HasTwins {
    base: RuleBase,
}

/// `HasTwins(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasTwins {
        base: RuleBase::new(class, arg, use_regex, use_case),
    })
}

impl Rule for HasTwins {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let Obj::Family(family) = obj else {
            return Err(obj.no_attribute("child_ref_list"));
        };
        let mut date_list = Vec::new();
        for childref in &family.child_ref_list {
            if childref.mrel.value() != ChildRefType::BIRTH {
                continue;
            }
            let child = db.get_person_from_handle(childref.r#ref.as_deref().unwrap_or(""))?;
            let Some(birthref) = usize::try_from(child.birth_ref_index)
                .ok()
                .and_then(|index| child.event_ref_list.get(index))
            else {
                continue;
            };
            let birth = db.get_event_from_handle(birthref.r#ref.as_deref().unwrap_or(""))?;
            let sortval = birth.date.sortval;
            if sortval != 0 {
                if date_list.contains(&sortval) {
                    return Ok(true);
                }
                date_list.push(sortval);
            }
        }
        Ok(false)
    }
}
