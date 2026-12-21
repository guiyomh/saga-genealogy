//! Port of gramps/gen/filters/rules/family/_isdescendantof.py: the descendant families of a family: the families of each child, and theirs.
//!
//! Gramps does not stop at a family it has already added, so a family that descends from itself makes it recurse until Python's recursion limit; Saga raises the same `RecursionError` at a depth of `crate::alive::MAX_DEPTH`. See `port/notes.md`, M6.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use saga_model::baseobj::Handle;
use saga_model::family::Family;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass, py_int};

/// `rules.family.IsDescendantOf`.
pub static CLASS: RuleClass = RuleClass {
    module: "family",
    class_name: "IsDescendantOf",
    labels: &[Msg::tr("ID:"), Msg::tr("Inclusive:")],
    name: Msg::tr("Descendant families of <family>"),
    description: Msg::tr("Matches descendant families of the specified family"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make,
};

/// `IsDescendantOf`.
#[derive(Debug)]
pub struct IsDescendantOf {
    base: RuleBase,
    selected_handles: Mutex<HashSet<Handle>>,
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
        selected_handles: Mutex::new(HashSet::new()),
    })
}

impl Rule for IsDescendantOf {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        let mut selected = HashSet::new();
        let first = py_int(&self.base.arg(1)?)? == 0;
        let root_family = db.get_family_from_gramps_id(&self.base.arg(0)?)?;
        init_list(db, &mut selected, root_family.as_ref(), first, 0)?;
        *self
            .selected_handles
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = selected;
        Ok(())
    }

    fn reset(&self) {
        self.selected_handles
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }

    fn selected_handles(&self) -> Option<HashSet<Handle>> {
        Some(
            self.selected_handles
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone(),
        )
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        Ok(self
            .selected_handles
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains(&obj.handle()))
    }
}

/// `init_list`: add the family unless it is the first, then the families of each of its children.
fn init_list(
    db: &dyn ReadDb,
    selected: &mut HashSet<Handle>,
    family: Option<&Family>,
    first: bool,
    depth: i64,
) -> Result<(), Error> {
    let Some(family) = family else {
        return Ok(());
    };
    if depth >= crate::alive::MAX_DEPTH {
        return Err(Error::raise(
            "RecursionError",
            "maximum recursion depth exceeded",
        ));
    }
    if !first {
        selected.insert(family.handle.clone().unwrap_or_default());
    }
    for child_ref in &family.child_ref_list {
        let child = db.get_person_from_handle(child_ref.r#ref.as_deref().unwrap_or(""))?;
        for family_handle in &child.family_list {
            let child_family = db.get_family_from_handle(family_handle)?;
            init_list(db, selected, Some(&child_family), false, depth + 1)?;
        }
    }
    Ok(())
}
