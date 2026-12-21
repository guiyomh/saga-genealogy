//! Port of gramps/gen/filters/rules/person/_isdefaultperson.py: the Home Person.

use std::collections::HashSet;
use std::sync::Arc;

use saga_model::baseobj::Handle;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

use super::kin::{Selected, handle};

/// `rules.person.IsDefaultPerson`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "IsDefaultPerson",
    labels: &[],
    name: Msg::tr("Home Person"),
    description: Msg::tr("Matches the Home Person"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: super::isdefaultperson::make,
};

/// `IsDefaultPerson`.
#[derive(Debug)]
pub struct IsDefaultPerson {
    base: RuleBase,
    selected: Selected,
}

/// `IsDefaultPerson(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(IsDefaultPerson {
        base: RuleBase::new(class, arg, use_regex, use_case),
        selected: Selected::default(),
    })
}

impl Rule for IsDefaultPerson {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        self.selected.set(HashSet::new());
        let selected = db
            .get_default_person()?
            .map(|p| handle(&p))
            .into_iter()
            .collect();
        self.selected.set(selected);
        Ok(())
    }

    fn selected_handles(&self) -> Option<HashSet<Handle>> {
        self.selected.get()
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        self.selected
            .contains(self.base.class().class_name, &obj.handle())
    }
}
