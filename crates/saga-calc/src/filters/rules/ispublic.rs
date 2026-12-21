//! Port of gramps/gen/filters/rules/_ispublic.py: the objects not marked private.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `IsPublic`.
pub static CLASS: RuleClass = RuleClass {
    module: "",
    class_name: "IsPublic",
    labels: &[],
    name: Msg::plain("Objects not marked private"),
    description: Msg::plain("Matches objects that are not indicated as private"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: super::ispublic::make,
};

/// `IsPublic`.
#[derive(Debug)]
pub struct IsPublic {
    base: RuleBase,
}

/// `IsPublic(arg, use_regex, use_case)`, and the classes built on it.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(IsPublic {
        base: RuleBase::new(class, arg, use_regex, use_case),
    })
}

impl Rule for IsPublic {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        Ok(!obj.primary().private())
    }
}
