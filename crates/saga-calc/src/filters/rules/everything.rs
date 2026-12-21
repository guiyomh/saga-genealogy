//! Port of gramps/gen/filters/rules/_everything.py: the rule that matches every object.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `Everything`.
pub static CLASS: RuleClass = RuleClass {
    module: "",
    class_name: "Everything",
    labels: &[],
    name: Msg::plain("Every object"),
    description: Msg::plain("Matches every object in the database"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: super::everything::make,
};

/// `Everything`.
#[derive(Debug)]
pub struct Everything {
    base: RuleBase,
}

/// `Everything(arg, use_regex, use_case)`, and the classes built on it.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(Everything {
        base: RuleBase::new(class, arg, use_regex, use_case),
    })
}

impl Rule for Everything {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn is_empty(&self) -> bool {
        true
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, _obj: &Obj) -> Result<bool, Error> {
        Ok(true)
    }
}
