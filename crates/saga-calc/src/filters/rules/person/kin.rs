//! What the kinship rules of gramps/gen/filters/rules/person/ share: the person a rule is applied to, the set of handles their `prepare` computes, the custom filter some of them match, and Python's recursion limit.
//!
//! Not a Gramps file: Gramps writes these lines in each rule, or inherits them.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard};

use saga_model::baseobj::Handle;
use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::Rule;

/// The depth at which Gramps' recursive scans hit Python's recursion limit (1000 frames, a few of which the filter and the caller take). Saga stops a recursive scan at this depth with the `RecursionError` Python raises; see `port/notes.md`, M6.
pub(super) const RECURSION_LIMIT: usize = 980;

/// Python's `RecursionError`.
pub(super) fn recursion_error() -> Error {
    Error::raise("RecursionError", "maximum recursion depth exceeded")
}

/// The person a person rule is applied to; the `AttributeError` Gramps raises on another object.
pub(super) fn person<'a>(obj: &'a Obj, attribute: &str) -> Result<&'a Person, Error> {
    match obj {
        Obj::Person(person) => Ok(person),
        other => Err(other.no_attribute(attribute)),
    }
}

/// `person.handle`.
pub(super) fn handle(person: &Person) -> Handle {
    person.handle.clone().unwrap_or_default()
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// `self.selected_handles`, which `prepare` sets: absent until then, as the Python attribute is.
#[derive(Debug, Default)]
pub(super) struct Selected(Mutex<Option<HashSet<Handle>>>);

impl Selected {
    /// `self.selected_handles = handles`.
    pub(super) fn set(&self, handles: HashSet<Handle>) {
        *lock(&self.0) = Some(handles);
    }

    /// `self.selected_handles.clear()`, an `AttributeError` before `prepare`, which Saga ignores as `reset` has no result.
    pub(super) fn clear(&self) {
        if let Some(handles) = lock(&self.0).as_mut() {
            handles.clear();
        }
    }

    /// The attribute, for the optimizer.
    pub(super) fn get(&self) -> Option<HashSet<Handle>> {
        lock(&self.0).clone()
    }

    /// `person.handle in self.selected_handles`.
    pub(super) fn contains(&self, class_name: &str, handle: &str) -> Result<bool, Error> {
        lock(&self.0)
            .as_ref()
            .map(|handles| handles.contains(handle))
            .ok_or_else(|| Error::attribute(class_name, "selected_handles"))
    }
}

/// `self.filt = MatchesFilter(...)`: the rule that matches a custom person filter, made and prepared by `prepare`, reset by `reset`.
#[derive(Debug, Default)]
pub(super) struct SubFilter(Mutex<Option<Arc<dyn Rule>>>);

impl SubFilter {
    /// `self.filt = MatchesFilter(arg); self.filt.requestprepare(db, user)`.
    pub(super) fn prepare(
        &self,
        arg: Vec<String>,
        db: &dyn ReadDb,
    ) -> Result<Arc<dyn Rule>, Error> {
        let rule = super::MATCHES_FILTER.new_rule(arg, false, false);
        *lock(&self.0) = Some(rule.clone());
        rule.requestprepare(db)?;
        Ok(rule)
    }

    /// `self.filt`, an `AttributeError` before `prepare`.
    pub(super) fn rule(&self, class_name: &str, attribute: &str) -> Result<Arc<dyn Rule>, Error> {
        lock(&self.0)
            .clone()
            .ok_or_else(|| Error::attribute(class_name, attribute))
    }

    /// `self.filt.requestreset()`, an `AttributeError` before `prepare`, which Saga ignores as `reset` has no result.
    pub(super) fn reset(&self) {
        let rule = lock(&self.0).clone();
        if let Some(rule) = rule {
            rule.requestreset();
        }
    }
}

/// The people the sub-filter matches, in table order: the loop `for person in db.iter_people(): if self.filt.apply_to_one(db, person)` of the rules that match a filter.
pub(super) fn matching_people(db: &dyn ReadDb, rule: &Arc<dyn Rule>) -> Result<Vec<Person>, Error> {
    let mut out = Vec::new();
    for person in db.iter_people() {
        let obj = Obj::Person(person?);
        if rule.apply_to_one(db, &obj)? {
            let Obj::Person(person) = obj else {
                unreachable!("made as a person above")
            };
            out.push(person);
        }
    }
    Ok(out)
}

/// `int(self.list[index])`.
pub(super) fn int_arg(base: &crate::filters::rules::RuleBase, index: usize) -> Result<i64, Error> {
    crate::filters::rules::py_int(&base.arg(index)?)
}

/// The `first` of the rules with an `Inclusive:` argument: `False if int(self.list[index]) else True`, true when the argument is missing (`IndexError`), a `ValueError` when it is not a number.
pub(super) fn not_inclusive(
    base: &crate::filters::rules::RuleBase,
    index: usize,
) -> Result<bool, Error> {
    match base.arg(index) {
        Ok(text) => Ok(crate::filters::rules::py_int(&text)? == 0),
        Err(_) => Ok(true),
    }
}
