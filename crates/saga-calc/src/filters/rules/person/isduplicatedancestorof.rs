//! Port of gramps/gen/filters/rules/person/_isduplicatedancestorof.py: the people who are ancestors of a person more than once.
//!
//! Saga stops the scan at Python's recursion limit with its `RecursionError` (see `kin.rs`).

use std::collections::HashSet;
use std::sync::Arc;

use saga_model::baseobj::Handle;
use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

use super::kin::{RECURSION_LIMIT, Selected, handle, recursion_error};

/// `rules.person.IsDuplicatedAncestorOf`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "IsDuplicatedAncestorOf",
    labels: &[Msg::tr("ID:")],
    name: Msg::tr("Duplicated ancestors of <person>"),
    description: Msg::tr("Matches people that are ancestors twice or more of a specified person"),
    category: Msg::tr("Ancestral filters"),
    allow_regex: false,
    namespace: None,
    make: super::isduplicatedancestorof::make,
};

/// `IsDuplicatedAncestorOf`.
#[derive(Debug)]
pub struct IsDuplicatedAncestorOf {
    base: RuleBase,
    selected: Selected,
}

/// `IsDuplicatedAncestorOf(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(IsDuplicatedAncestorOf {
        base: RuleBase::new(class, arg, use_regex, use_case),
        selected: Selected::default(),
    })
}

/// What `prepare` fills: `self.cache` and `self.selected_handles`.
struct Scan<'a> {
    db: &'a dyn ReadDb,
    cache: HashSet<Handle>,
    selected: HashSet<Handle>,
}

impl Scan<'_> {
    /// `init_ancestor_list`: go to the mother, then the father, of the first family of the parents of `person`.
    fn init_ancestor_list(&mut self, person: &Person, depth: usize) -> Result<(), Error> {
        let Some(fam_id) = person.parent_family_list.first().filter(|h| !h.is_empty()) else {
            return Ok(());
        };
        let fam = self.db.get_family_from_handle(fam_id)?;
        for parent in [&fam.mother_handle, &fam.father_handle] {
            if let Some(parent) = parent.as_deref().filter(|h| !h.is_empty()) {
                let parent = self.db.get_person_from_handle(parent)?;
                self.go_deeper(&parent, depth + 1)?;
            }
        }
        Ok(())
    }

    /// `go_deeper`: a person met a second time is a duplicated ancestor; the first time, go on to their parents.
    fn go_deeper(&mut self, person: &Person, depth: usize) -> Result<(), Error> {
        if depth > RECURSION_LIMIT {
            return Err(recursion_error());
        }
        let person_handle = handle(person);
        if self.cache.contains(&person_handle) {
            self.selected.insert(person_handle);
            return Ok(());
        }
        self.cache.insert(person_handle);
        self.init_ancestor_list(person, depth)
    }
}

impl Rule for IsDuplicatedAncestorOf {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        self.selected.set(HashSet::new());
        let mut scan = Scan {
            db,
            cache: HashSet::new(),
            selected: HashSet::new(),
        };
        let result = (|| -> Result<(), Error> {
            if let Some(root_person) = db.get_person_from_gramps_id(&self.base.arg(0)?)? {
                scan.init_ancestor_list(&root_person, 0)?;
            }
            Ok(())
        })();
        self.selected.set(scan.selected);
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
