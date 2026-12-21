//! Port of gramps/gen/filters/rules/_hasldsbase.py: the objects with a number of LDS ordinances.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{CountState, Msg, Rule, RuleBase, RuleClass};

/// `HasLDSBase`.
pub static CLASS: RuleClass = RuleClass {
    module: "",
    class_name: "HasLDSBase",
    labels: &[Msg::tr("Number of instances:"), Msg::tr("Number must be:")],
    name: Msg::plain("Objects with LDS events"),
    description: Msg::plain("Matches objects with LDS events"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: super::hasldsbase::make,
};

/// `HasLDSBase`.
#[derive(Debug)]
pub struct HasLDSBase {
    base: RuleBase,
    count: CountState,
}

/// `HasLDSBase(arg, use_regex, use_case)`, and the classes built on it.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasLDSBase {
        base: RuleBase::new(class, arg, use_regex, use_case),
        count: CountState::default(),
    })
}

impl Rule for HasLDSBase {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, _db: &dyn ReadDb) -> Result<(), Error> {
        self.count.prepare(&self.base.arg(1)?, &self.base.arg(0)?)
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let count = obj.lds_count()?;
        self.count.matches(&self.base, count)
    }
}
