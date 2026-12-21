//! Port of gramps/gen/filters/rules/_hassourcecountbase.py: the objects with a number of citations.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{CountState, Msg, Rule, RuleBase, RuleClass};

/// `HasSourceCountBase`.
pub static CLASS: RuleClass = RuleClass {
    module: "",
    class_name: "HasSourceCountBase",
    labels: &[Msg::tr("Number of instances:"), Msg::tr("Number must be:")],
    name: Msg::plain("Objects with <count> sources"),
    description: Msg::plain(
        "Matches objects that have a certain number of sources connected to it (actually citations are counted)",
    ),
    category: Msg::tr("Citation/source filters"),
    allow_regex: false,
    namespace: None,
    make: super::hassourcecountbase::make,
};

/// `HasSourceCountBase`.
#[derive(Debug)]
pub struct HasSourceCountBase {
    base: RuleBase,
    count: CountState,
}

/// `HasSourceCountBase(arg, use_regex, use_case)`, and the classes built on it.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasSourceCountBase {
        base: RuleBase::new(class, arg, use_regex, use_case),
        count: CountState::default(),
    })
}

impl Rule for HasSourceCountBase {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, _db: &dyn ReadDb) -> Result<(), Error> {
        self.count.prepare(&self.base.arg(1)?, &self.base.arg(0)?)
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let count = obj.citation_list()?.len();
        self.count.matches(&self.base, count)
    }
}
