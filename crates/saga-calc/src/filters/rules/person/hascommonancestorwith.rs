//! Port of gramps/gen/filters/rules/person/_hascommonancestorwith.py: the people who have an ancestor in common with a person, a family without parents counting as an ancestor.
//!
//! The ancestors of each person are kept between calls, as Gramps keeps them, until `reset`. Saga stops the scan at Python's recursion limit with its `RecursionError` (see `kin.rs`).

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};

use saga_model::baseobj::Handle;
use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

use super::kin::{RECURSION_LIMIT, handle, person, recursion_error};

/// `rules.person.HasCommonAncestorWith`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "HasCommonAncestorWith",
    labels: &[Msg::tr("ID:")],
    name: Msg::tr("People with a common ancestor with <person>"),
    description: Msg::tr("Matches people that have a common ancestor with a specified person"),
    category: Msg::tr("Ancestral filters"),
    allow_regex: false,
    namespace: None,
    make: super::hascommonancestorwith::make,
};

/// `HasCommonAncestorWith`.
#[derive(Debug)]
pub struct HasCommonAncestorWith {
    base: RuleBase,
    ancestry: Ancestry,
}

/// `HasCommonAncestorWith(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasCommonAncestorWith {
        base: RuleBase::new(class, arg, use_regex, use_case),
        ancestry: Ancestry::default(),
    })
}

/// `self.ancestor_cache` and `self.with_people`, which this rule and `HasCommonAncestorWithFilterMatch` share.
#[derive(Debug, Default)]
pub(super) struct Ancestry {
    /// `ancestor_cache`: the ancestors of each person met, with the person, and the families without parents above them.
    cache: Mutex<HashMap<Handle, HashSet<Handle>>>,
    /// `with_people`: absent until `prepare` sets it.
    with_people: Mutex<Option<Vec<Handle>>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// `add_ancs`.
fn add_ancs(
    db: &dyn ReadDb,
    cache: &mut HashMap<Handle, HashSet<Handle>>,
    person: &Person,
    depth: usize,
) -> Result<(), Error> {
    if depth > RECURSION_LIMIT {
        return Err(recursion_error());
    }
    let person_handle = handle(person);
    if cache.contains_key(&person_handle) {
        return Ok(());
    }
    cache.insert(
        person_handle.clone(),
        HashSet::from([person_handle.clone()]),
    );
    for fam_handle in &person.parent_family_list {
        let mut parentless_fam = true;
        let fam = db.get_family_from_handle(fam_handle)?;
        for par_handle in [&fam.father_handle, &fam.mother_handle] {
            let Some(par_handle) = par_handle.as_deref().filter(|h| !h.is_empty()) else {
                continue;
            };
            parentless_fam = false;
            let par = db.get_person_from_handle(par_handle)?;
            let par_handle = handle(&par);
            if !cache.contains_key(&par_handle) {
                add_ancs(db, cache, &par, depth + 1)?;
            }
            let par_ancestors = cache.get(&par_handle).cloned().unwrap_or_default();
            if let Some(ancestors) = cache.get_mut(&person_handle) {
                ancestors.extend(par_ancestors);
            }
        }
        if parentless_fam && let Some(ancestors) = cache.get_mut(&person_handle) {
            ancestors.insert(fam_handle.clone());
        }
    }
    Ok(())
}

impl Ancestry {
    /// `self.ancestor_cache = {}`.
    pub(super) fn clear_cache(&self) {
        lock(&self.cache).clear();
    }

    /// `self.with_people = people`.
    pub(super) fn set_with_people(&self, people: Vec<Handle>) {
        *lock(&self.with_people) = Some(people);
    }

    /// `add_ancs(db, person)` when the person is not in the cache.
    pub(super) fn add_ancs(&self, db: &dyn ReadDb, person: &Person) -> Result<(), Error> {
        add_ancs(db, &mut lock(&self.cache), person, 0)
    }

    /// `apply_to_one`: add the ancestors of the person, then `has_common_ancestor`.
    pub(super) fn apply_to_one(
        &self,
        class_name: &str,
        db: &dyn ReadDb,
        obj: &Obj,
    ) -> Result<bool, Error> {
        let person = person(obj, "parent_family_list")?;
        let other = handle(person);
        let mut cache = lock(&self.cache);
        add_ancs(db, &mut cache, person, 0)?;
        let with_people = lock(&self.with_people)
            .clone()
            .ok_or_else(|| Error::attribute(class_name, "with_people"))?;
        for handle in &with_people {
            // `handle in self.ancestor_cache and self.ancestor_cache[handle]` is `False` for a handle not in the cache, which has no `intersection`.
            let left = cache
                .get(handle)
                .ok_or_else(|| Error::attribute("bool", "intersection"))?;
            let right = cache
                .get(&other)
                .ok_or_else(|| Error::raise("TypeError", "'bool' object is not iterable"))?;
            if !left.is_disjoint(right) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

impl Rule for HasCommonAncestorWith {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        self.ancestry.clear_cache();
        match db.get_person_from_gramps_id(&self.base.arg(0)?)? {
            Some(root_person) => {
                self.ancestry.add_ancs(db, &root_person)?;
                self.ancestry.set_with_people(vec![handle(&root_person)]);
            }
            None => self.ancestry.set_with_people(Vec::new()),
        }
        Ok(())
    }

    fn reset(&self) {
        self.ancestry.clear_cache();
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        self.ancestry
            .apply_to_one(self.base.class().class_name, db, obj)
    }
}
