//! Port of gramps/gen/filters/rules/person/_islessthannthgenerationancestorofdefaultperson.py: the Home Person and their ancestors at most N generations away (the Home Person is generation 1).
//!
//! Saga stops the scan at Python's recursion limit with its `RecursionError` (see `kin.rs`).

use std::collections::HashSet;
use std::sync::Arc;

use saga_model::baseobj::Handle;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

use super::islessthannthgenerationancestorofbookmarked::init_ancestor_list;
use super::kin::{Selected, handle};

/// `rules.person.IsLessThanNthGenerationAncestorOfDefaultPerson`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "IsLessThanNthGenerationAncestorOfDefaultPerson",
    labels: &[Msg::tr("Number of generations:")],
    name: Msg::tr("Ancestors of the Home Person not more than <N> generations away"),
    description: Msg::tr("Matches ancestors of the Home Person not more than N generations away"),
    category: Msg::tr("Ancestral filters"),
    allow_regex: false,
    namespace: None,
    make: super::islessthannthgenerationancestorofdefaultperson::make,
};

/// `IsLessThanNthGenerationAncestorOfDefaultPerson`.
#[derive(Debug)]
pub struct IsLessThanNthGenerationAncestorOfDefaultPerson {
    base: RuleBase,
    selected: Selected,
}

/// `IsLessThanNthGenerationAncestorOfDefaultPerson(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(IsLessThanNthGenerationAncestorOfDefaultPerson {
        base: RuleBase::new(class, arg, use_regex, use_case),
        selected: Selected::default(),
    })
}

impl Rule for IsLessThanNthGenerationAncestorOfDefaultPerson {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        self.selected.set(HashSet::new());
        let mut selected = HashSet::new();
        let result = (|| -> Result<(), Error> {
            if let Some(p) = db.get_default_person()? {
                init_ancestor_list(&self.base, db, &mut selected, &handle(&p), 1, 0)?;
            }
            Ok(())
        })();
        self.selected.set(selected);
        result
    }

    fn reset(&self) {
        self.selected.clear();
    }

    fn selected_handles(&self) -> Option<HashSet<Handle>> {
        self.selected.get()
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        self.selected
            .contains(self.base.class().class_name, &obj.handle())
    }
}
