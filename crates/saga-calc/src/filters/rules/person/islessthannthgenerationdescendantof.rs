//! Port of gramps/gen/filters/rules/person/_islessthannthgenerationdescendantof.py: the descendants of a person at most N generations away (their children are generation 1).
//!
//! Gramps catches every exception of the scan, which then stops with the handles found so far; Saga does the same, and stops at Python's recursion limit with its `RecursionError` (see `kin.rs`).

use std::collections::HashSet;
use std::sync::Arc;

use saga_model::baseobj::Handle;
use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

use super::kin::{RECURSION_LIMIT, Selected, handle, int_arg, recursion_error};

/// `rules.person.IsLessThanNthGenerationDescendantOf`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "IsLessThanNthGenerationDescendantOf",
    labels: &[Msg::tr("ID:"), Msg::tr("Number of generations:")],
    name: Msg::tr("Descendants of <person> not more than <N> generations away"),
    description: Msg::tr(
        "Matches people that are descendants of a specified person not more than N generations away",
    ),
    category: Msg::tr("Descendant filters"),
    allow_regex: false,
    namespace: None,
    make: super::islessthannthgenerationdescendantof::make,
};

/// `IsLessThanNthGenerationDescendantOf`.
#[derive(Debug)]
pub struct IsLessThanNthGenerationDescendantOf {
    base: RuleBase,
    selected: Selected,
}

/// `IsLessThanNthGenerationDescendantOf(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(IsLessThanNthGenerationDescendantOf {
        base: RuleBase::new(class, arg, use_regex, use_case),
        selected: Selected::default(),
    })
}

impl IsLessThanNthGenerationDescendantOf {
    /// `init_list`.
    fn init_list(
        &self,
        db: &dyn ReadDb,
        selected: &mut HashSet<Handle>,
        person: Option<Person>,
        generation: i64,
        depth: usize,
    ) -> Result<(), Error> {
        if depth > RECURSION_LIMIT {
            return Err(recursion_error());
        }
        let Some(person) = person else {
            return Ok(());
        };
        let person_handle = handle(&person);
        if selected.contains(&person_handle) {
            return Ok(());
        }
        if generation != 0 {
            selected.insert(person_handle);
            if generation >= int_arg(&self.base, 1)? {
                return Ok(());
            }
        }
        for fam_id in &person.family_list {
            let fam = db.get_family_from_handle(fam_id)?;
            for child_ref in &fam.child_ref_list {
                let child = db.get_person_from_handle(child_ref.r#ref.as_deref().unwrap_or(""))?;
                self.init_list(db, selected, Some(child), generation + 1, depth + 1)?;
            }
        }
        Ok(())
    }
}

impl Rule for IsLessThanNthGenerationDescendantOf {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        let mut selected = HashSet::new();
        // Gramps: `try: ... except: pass`.
        let _ = (|| -> Result<(), Error> {
            let root_person = db.get_person_from_gramps_id(&self.base.arg(0)?)?;
            self.init_list(db, &mut selected, root_person, 0, 0)
        })();
        self.selected.set(selected);
        Ok(())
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
