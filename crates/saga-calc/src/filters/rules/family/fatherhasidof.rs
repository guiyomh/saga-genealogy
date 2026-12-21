//! Port of gramps/gen/filters/rules/family/_fatherhasidof.py: the families whose father's Gramps ID contains a text or matches a regular expression.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass, regexpidbase};

/// `rules.family.FatherHasIdOf`.
pub static CLASS: RuleClass = RuleClass {
    module: "family",
    class_name: "FatherHasIdOf",
    labels: &[Msg::tr("Person ID:")],
    name: Msg::tr("Families having father with Id containing <text>"),
    description: Msg::tr("Matches families whose father has a specified Gramps ID"),
    category: Msg::tr("Father filters"),
    allow_regex: true,
    namespace: None,
    make,
};

/// `FatherHasIdOf`: a `RegExpIdBase` applied to the father of the family.
#[derive(Debug)]
pub struct FatherHasIdOf {
    /// The `RegExpIdBase` part of the rule, which holds its arguments.
    id: Arc<dyn Rule>,
}

/// `FatherHasIdOf(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(FatherHasIdOf {
        id: regexpidbase::make(class, arg, use_regex, use_case),
    })
}

impl Rule for FatherHasIdOf {
    fn base(&self) -> &RuleBase {
        self.id.base()
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let Obj::Family(family) = obj else {
            return Err(obj.no_attribute("father_handle"));
        };
        apply_to_parent(self.id.as_ref(), db, family.father_handle.as_deref())
    }
}

/// Whether the rule matches the parent with that handle, if any.
pub(super) fn apply_to_parent(
    id: &dyn Rule,
    db: &dyn ReadDb,
    parent_handle: Option<&str>,
) -> Result<bool, Error> {
    match parent_handle.filter(|h| !h.is_empty()) {
        Some(handle) => id.apply_to_one(db, &Obj::Person(db.get_person_from_handle(handle)?)),
        None => Ok(false),
    }
}
