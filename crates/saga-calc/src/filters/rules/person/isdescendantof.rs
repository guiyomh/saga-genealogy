//! Port of gramps/gen/filters/rules/person/_isdescendantof.py: the descendants of a person, and the person when the rule is inclusive.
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

use super::kin::{RECURSION_LIMIT, Selected, handle, not_inclusive, recursion_error};

/// `rules.person.IsDescendantOf`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "IsDescendantOf",
    labels: &[Msg::tr("ID:"), Msg::tr("Inclusive:")],
    name: Msg::tr("Descendants of <person>"),
    description: Msg::tr("Matches all descendants for the specified person"),
    category: Msg::tr("Descendant filters"),
    allow_regex: false,
    namespace: None,
    make: super::isdescendantof::make,
};

/// `IsDescendantOf`.
#[derive(Debug)]
pub struct IsDescendantOf {
    base: RuleBase,
    selected: Selected,
}

/// `IsDescendantOf(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(IsDescendantOf {
        base: RuleBase::new(class, arg, use_regex, use_case),
        selected: Selected::default(),
    })
}

/// `init_list`: add the descendants of `person`, and the person unless `first`.
pub(super) fn init_list(
    db: &dyn ReadDb,
    selected: &mut HashSet<Handle>,
    person: Option<Person>,
    first: bool,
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
    if !first {
        selected.insert(person_handle);
    }
    for fam_id in &person.family_list {
        let fam = db.get_family_from_handle(fam_id)?;
        for child_ref in &fam.child_ref_list {
            let child = db.get_person_from_handle(child_ref.r#ref.as_deref().unwrap_or(""))?;
            init_list(db, selected, Some(child), false, depth + 1)?;
        }
    }
    Ok(())
}

impl Rule for IsDescendantOf {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        self.selected.set(HashSet::new());
        let first = not_inclusive(&self.base, 1)?;
        let mut selected = HashSet::new();
        // Gramps: `try: ... except: pass`.
        let _ = (|| -> Result<(), Error> {
            let root_person = db.get_person_from_gramps_id(&self.base.arg(0)?)?;
            init_list(db, &mut selected, root_person, first, 0)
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
