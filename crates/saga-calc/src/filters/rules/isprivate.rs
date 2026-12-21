//! Port of gramps/gen/filters/rules/_isprivate.py: the objects marked private.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `IsPrivate`.
pub static CLASS: RuleClass = RuleClass {
    module: "",
    class_name: "IsPrivate",
    labels: &[],
    name: Msg::plain("Objects marked private"),
    description: Msg::plain("Matches objects that are indicated as private"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: super::isprivate::make,
};

/// `IsPrivate`.
#[derive(Debug)]
pub struct IsPrivate {
    base: RuleBase,
}

/// `IsPrivate(arg, use_regex, use_case)`, and the classes built on it.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(IsPrivate {
        base: RuleBase::new(class, arg, use_regex, use_case),
    })
}

impl Rule for IsPrivate {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        Ok(obj.primary().private())
    }
}
