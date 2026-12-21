//! Port of gramps/gen/filters/rules/family/_childhasidof.py: the families with a child whose Gramps ID contains a text or matches a regular expression.

use std::sync::Arc;

use saga_model::family::Family;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass, regexpidbase};

/// `rules.family.ChildHasIdOf`.
pub static CLASS: RuleClass = RuleClass {
    module: "family",
    class_name: "ChildHasIdOf",
    labels: &[Msg::tr("Person ID:")],
    name: Msg::tr("Families having child with Id containing <text>"),
    description: Msg::tr("Matches families where child has a specified Gramps ID"),
    category: Msg::tr("Child filters"),
    allow_regex: true,
    namespace: None,
    make,
};

/// `ChildHasIdOf`: a `RegExpIdBase` applied to each child of the family.
#[derive(Debug)]
pub struct ChildHasIdOf {
    /// The `RegExpIdBase` part of the rule, which holds its arguments.
    id: Arc<dyn Rule>,
}

/// `ChildHasIdOf(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(ChildHasIdOf {
        id: regexpidbase::make(class, arg, use_regex, use_case),
    })
}

impl Rule for ChildHasIdOf {
    fn base(&self) -> &RuleBase {
        self.id.base()
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let Obj::Family(family) = obj else {
            return Err(obj.no_attribute("child_ref_list"));
        };
        apply_to_children(self.id.as_ref(), db, family)
    }
}

/// Whether the rule matches a child of the family.
fn apply_to_children(id: &dyn Rule, db: &dyn ReadDb, family: &Family) -> Result<bool, Error> {
    for child_ref in &family.child_ref_list {
        let child = db.get_person_from_handle(child_ref.r#ref.as_deref().unwrap_or(""))?;
        if id.apply_to_one(db, &Obj::Person(child))? {
            return Ok(true);
        }
    }
    Ok(false)
}
