//! Port of gramps/gen/filters/rules/family/_motherhasidof.py: the families whose mother's Gramps ID contains a text or matches a regular expression.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass, regexpidbase};

/// `rules.family.MotherHasIdOf`.
pub static CLASS: RuleClass = RuleClass {
    module: "family",
    class_name: "MotherHasIdOf",
    labels: &[Msg::tr("Person ID:")],
    name: Msg::tr("Families having mother with Id containing <text>"),
    description: Msg::tr("Matches families whose mother has a specified Gramps ID"),
    category: Msg::tr("Mother filters"),
    allow_regex: true,
    namespace: None,
    make,
};

/// `MotherHasIdOf`: a `RegExpIdBase` applied to the mother of the family.
#[derive(Debug)]
pub struct MotherHasIdOf {
    /// The `RegExpIdBase` part of the rule, which holds its arguments.
    id: Arc<dyn Rule>,
}

/// `MotherHasIdOf(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(MotherHasIdOf {
        id: regexpidbase::make(class, arg, use_regex, use_case),
    })
}

impl Rule for MotherHasIdOf {
    fn base(&self) -> &RuleBase {
        self.id.base()
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let Obj::Family(family) = obj else {
            return Err(obj.no_attribute("mother_handle"));
        };
        super::fatherhasidof::apply_to_parent(self.id.as_ref(), db, family.mother_handle.as_deref())
    }
}
