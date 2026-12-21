//! Port of gramps/gen/filters/rules/person/_isancestorof.py: the ancestors of a person, and the person when the rule is inclusive.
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

/// `rules.person.IsAncestorOf`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "IsAncestorOf",
    labels: &[Msg::tr("ID:"), Msg::tr("Inclusive:")],
    name: Msg::tr("Ancestors of <person>"),
    description: Msg::tr("Matches people that are ancestors of a specified person"),
    category: Msg::tr("Ancestral filters"),
    allow_regex: false,
    namespace: None,
    make: super::isancestorof::make,
};

/// `IsAncestorOf`.
#[derive(Debug)]
pub struct IsAncestorOf {
    base: RuleBase,
    selected: Selected,
}

/// `IsAncestorOf(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(IsAncestorOf {
        base: RuleBase::new(class, arg, use_regex, use_case),
        selected: Selected::default(),
    })
}

/// `init_ancestor_list`: add the ancestors of `person` through the first family of their parents, and the person unless `first`.
pub(super) fn init_ancestor_list(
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
    let Some(fam_id) = person.parent_family_list.first().filter(|h| !h.is_empty()) else {
        return Ok(());
    };
    let fam = db.get_family_from_handle(fam_id)?;
    for parent in [&fam.father_handle, &fam.mother_handle] {
        if let Some(parent) = parent.as_deref().filter(|h| !h.is_empty()) {
            let parent = db.get_person_from_handle(parent)?;
            init_ancestor_list(db, selected, Some(parent), false, depth + 1)?;
        }
    }
    Ok(())
}

impl Rule for IsAncestorOf {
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
            init_ancestor_list(db, &mut selected, root_person, first, 0)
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
