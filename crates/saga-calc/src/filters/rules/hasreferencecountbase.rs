//! Port of gramps/gen/filters/rules/_hasreferencecountbase.py: the objects with a number of references.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{CountState, Msg, Rule, RuleBase, RuleClass};

/// `HasReferenceCountBase`.
pub static CLASS: RuleClass = RuleClass {
    module: "",
    class_name: "HasReferenceCountBase",
    labels: &[
        Msg::tr("Reference count must be:"),
        Msg::tr("Reference count:"),
    ],
    name: Msg::plain("Objects with a reference count of <count>"),
    description: Msg::plain("Matches objects with a certain reference count"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: super::hasreferencecountbase::make,
};

/// `HasReferenceCountBase`.
#[derive(Debug)]
pub struct HasReferenceCountBase {
    base: RuleBase,
    count: CountState,
}

/// `HasReferenceCountBase(arg, use_regex, use_case)`, and the classes built on it.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasReferenceCountBase {
        base: RuleBase::new(class, arg, use_regex, use_case),
        count: CountState::default(),
    })
}

impl Rule for HasReferenceCountBase {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, _db: &dyn ReadDb) -> Result<(), Error> {
        self.count.prepare(&self.base.arg(0)?, &self.base.arg(1)?)
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let count = db.find_backlink_handles(&obj.handle(), None).len();
        self.count.matches(&self.base, count)
    }
}
