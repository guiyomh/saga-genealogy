//! Port of gramps/gen/filters/rules/person/_isrelatedwith.py: the people related to a person by any chain of parents, children and spouses, with the person.

use std::collections::HashSet;
use std::sync::Arc;

use saga_model::baseobj::Handle;
use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

use super::kin::{Selected, handle};

/// `rules.person.IsRelatedWith`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "IsRelatedWith",
    labels: &[Msg::tr("ID:")],
    name: Msg::tr("People related to <Person>"),
    description: Msg::tr("Matches people related to a specified person"),
    category: Msg::tr("Relationship filters"),
    allow_regex: false,
    namespace: None,
    make: super::isrelatedwith::make,
};

/// `IsRelatedWith`.
#[derive(Debug)]
pub struct IsRelatedWith {
    base: RuleBase,
    selected: Selected,
}

/// `IsRelatedWith(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(IsRelatedWith {
        base: RuleBase::new(class, arg, use_regex, use_case),
        selected: Selected::default(),
    })
}

/// `add_relative`: add `start` and everyone reachable from them through the families they are a parent or a child in.
fn add_relative(
    db: &dyn ReadDb,
    selected: &mut HashSet<Handle>,
    start: Option<Person>,
) -> Result<(), Error> {
    let Some(start) = start else {
        return Ok(());
    };
    let mut queue = vec![start];
    while let Some(person) = queue.pop() {
        let person_handle = handle(&person);
        if selected.contains(&person_handle) {
            continue;
        }
        selected.insert(person_handle);
        for family_handle in person.parent_family_list.iter().chain(&person.family_list) {
            let family = db.get_family_from_handle(family_handle)?;
            for parent_handle in [&family.father_handle, &family.mother_handle] {
                if let Some(parent_handle) = parent_handle.as_deref().filter(|h| !h.is_empty()) {
                    queue.push(db.get_person_from_handle(parent_handle)?);
                }
            }
            for child_ref in &family.child_ref_list {
                queue.push(db.get_person_from_handle(child_ref.r#ref.as_deref().unwrap_or(""))?);
            }
        }
    }
    Ok(())
}

impl Rule for IsRelatedWith {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        self.selected.set(HashSet::new());
        let mut selected = HashSet::new();
        let result = (|| -> Result<(), Error> {
            let start = db.get_person_from_gramps_id(&self.base.arg(0)?)?;
            add_relative(db, &mut selected, start)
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
