//! Port of gramps/gen/filters/rules/family/_hasreltype.py: the families with a relationship type.

use std::sync::{Arc, Mutex};

use saga_model::familyreltype::FamilyRelType;
use saga_model::grampstype::GrampsType;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `rules.family.HasRelType`.
pub static CLASS: RuleClass = RuleClass {
    module: "family",
    class_name: "HasRelType",
    labels: &[Msg::tr("Relationship type:")],
    name: Msg::tr("Families with the relationship type"),
    description: Msg::tr("Matches families with the relationship type of a particular value"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make,
};

/// `HasRelType`.
#[derive(Debug)]
pub struct HasRelType {
    base: RuleBase,
    /// `relation_type`: `None` until a rule with a type is prepared, and kept by a later `prepare` without one, as in Gramps.
    relation_type: Mutex<Option<FamilyRelType>>,
}

/// `HasRelType(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasRelType {
        base: RuleBase::new(class, arg, use_regex, use_case),
        relation_type: Mutex::new(None),
    })
}

impl Rule for HasRelType {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, _db: &dyn ReadDb) -> Result<(), Error> {
        let relation_type = self.base.arg(0)?;
        if !relation_type.is_empty() {
            *self.relation_type.lock().unwrap_or_else(|e| e.into_inner()) =
                Some(FamilyRelType::from_xml_str(&relation_type));
        }
        Ok(())
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let Obj::Family(family) = obj else {
            return Err(obj.no_attribute("type"));
        };
        let relation_type = self
            .relation_type
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if let Some(relation_type) = relation_type {
            if relation_type.is_custom() && self.base.use_regex {
                let regex = self
                    .base
                    .regex(0)
                    .ok_or_else(|| Error::attribute("NoneType", "search"))?;
                if !regex.is_match(&family.r#type.to_string()) {
                    return Ok(false);
                }
            } else if !relation_type.eq_type(&family.r#type) {
                return Ok(false);
            }
        }
        Ok(true)
    }
}
