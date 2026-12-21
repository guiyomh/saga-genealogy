//! Port of gramps/gen/filters/rules/person/_isdescendantfamilyof.py: the descendants of a person and their spouses, and the person and their spouses unless the rule is not inclusive.
//!
//! When the rule is not inclusive, Gramps removes the person and the spouse of each of their families from the matches with `set.remove`, which raises a `KeyError` for a family without a spouse or a spouse met twice; Saga raises it too.

use std::collections::HashSet;
use std::sync::Arc;

use saga_model::baseobj::Handle;
use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass, py_int};

use super::kin::{Selected, handle};

/// `rules.person.IsDescendantFamilyOf`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "IsDescendantFamilyOf",
    labels: &[Msg::tr("ID:"), Msg::tr("Inclusive:")],
    name: Msg::tr("Descendant family members of <person>"),
    description: Msg::tr(
        "Matches people that are descendants or the spouse of a descendant of a specified person",
    ),
    category: Msg::tr("Descendant filters"),
    allow_regex: false,
    namespace: None,
    make: super::isdescendantfamilyof::make,
};

/// `IsDescendantFamilyOf`.
#[derive(Debug)]
pub struct IsDescendantFamilyOf {
    base: RuleBase,
    selected: Selected,
}

/// `IsDescendantFamilyOf(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(IsDescendantFamilyOf {
        base: RuleBase::new(class, arg, use_regex, use_case),
        selected: Selected::default(),
    })
}

/// `add_matches`: add `person`, their descendants and the spouses of all of them.
pub(super) fn add_matches(
    db: &dyn ReadDb,
    selected: &mut HashSet<Handle>,
    person: Option<Person>,
) -> Result<(), Error> {
    let Some(person) = person else {
        return Ok(());
    };
    let mut queue = std::collections::VecDeque::from([person]);
    while let Some(person) = queue.pop_front() {
        let person_handle = handle(&person);
        if selected.contains(&person_handle) {
            continue;
        }
        selected.insert(person_handle.clone());
        for family_handle in &person.family_list {
            let family = db.get_family_from_handle(family_handle)?;
            for child_ref in &family.child_ref_list {
                queue.push_back(
                    db.get_person_from_handle(child_ref.r#ref.as_deref().unwrap_or(""))?,
                );
            }
            let spouse_handle = if family.father_handle.as_deref() == Some(person_handle.as_str()) {
                &family.mother_handle
            } else {
                &family.father_handle
            };
            if let Some(spouse_handle) = spouse_handle.as_deref().filter(|h| !h.is_empty()) {
                selected.insert(spouse_handle.to_owned());
            }
        }
    }
    Ok(())
}

/// Python's `KeyError` of `set.remove`.
fn key_error(key: Option<&str>) -> Error {
    Error::raise(
        "KeyError",
        key.map_or_else(|| "None".to_owned(), |k| format!("'{k}'")),
    )
}

/// `exclude`: remove the person and their spouses.
fn exclude(
    db: &dyn ReadDb,
    selected: &mut HashSet<Handle>,
    root_person: &Person,
) -> Result<(), Error> {
    let root_handle = handle(root_person);
    if !selected.remove(&root_handle) {
        return Err(key_error(Some(&root_handle)));
    }
    for family_handle in &root_person.family_list {
        let family = db.get_family_from_handle(family_handle)?;
        let spouse_handle = if family.father_handle.as_deref() == Some(root_handle.as_str()) {
            family.mother_handle
        } else {
            family.father_handle
        };
        match spouse_handle {
            Some(spouse_handle) if selected.remove(&spouse_handle) => {}
            other => return Err(key_error(other.as_deref())),
        }
    }
    Ok(())
}

impl Rule for IsDescendantFamilyOf {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        self.selected.set(HashSet::new());
        let mut selected = HashSet::new();
        let result = (|| -> Result<(), Error> {
            let root_person = db.get_person_from_gramps_id(&self.base.arg(0)?)?;
            add_matches(db, &mut selected, root_person.clone())?;
            let inclusive = match self.base.arg(1) {
                Ok(text) => py_int(&text)? != 0,
                Err(_) => true,
            };
            if !inclusive && let Some(root_person) = &root_person {
                exclude(db, &mut selected, root_person)?;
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
