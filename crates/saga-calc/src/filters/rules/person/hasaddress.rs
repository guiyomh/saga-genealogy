//! Port of gramps/gen/filters/rules/person/_hasaddress.py: the people with a number of addresses.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::person::person_of;
use crate::filters::rules::{CountState, Msg, Rule, RuleBase, RuleClass};

/// `rules.person.HasAddress`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "HasAddress",
    labels: &[Msg::tr("Number of instances:"), Msg::tr("Number must be:")],
    name: Msg::tr("People with <count> addresses"),
    description: Msg::tr("Matches people with a certain number of personal addresses"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make,
};

/// `HasAddress`.
#[derive(Debug)]
pub struct HasAddress {
    base: RuleBase,
    count: CountState,
}

/// `HasAddress(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasAddress {
        base: RuleBase::new(class, arg, use_regex, use_case),
        count: CountState::default(),
    })
}

impl Rule for HasAddress {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, _db: &dyn ReadDb) -> Result<(), Error> {
        self.count.prepare(&self.base.arg(1)?, &self.base.arg(0)?)
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let person = person_of(obj, "address_list")?;
        self.count.matches(&self.base, person.address_list.len())
    }
}
