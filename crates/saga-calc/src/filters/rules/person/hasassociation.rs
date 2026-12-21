//! Port of gramps/gen/filters/rules/person/_hasassociation.py: the people with a number of associations.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::person::person_of;
use crate::filters::rules::{CountState, Msg, Rule, RuleBase, RuleClass};

/// `rules.person.HasAssociation`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "HasAssociation",
    labels: &[Msg::tr("Number of instances:"), Msg::tr("Number must be:")],
    name: Msg::tr("People with <count> associations"),
    description: Msg::tr("Matches people with a certain number of associations"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make,
};

/// `HasAssociation`.
#[derive(Debug)]
pub struct HasAssociation {
    base: RuleBase,
    count: CountState,
}

/// `HasAssociation(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasAssociation {
        base: RuleBase::new(class, arg, use_regex, use_case),
        count: CountState::default(),
    })
}

impl Rule for HasAssociation {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, _db: &dyn ReadDb) -> Result<(), Error> {
        self.count.prepare(&self.base.arg(1)?, &self.base.arg(0)?)
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let person = person_of(obj, "person_ref_list")?;
        self.count.matches(&self.base, person.person_ref_list.len())
    }
}
