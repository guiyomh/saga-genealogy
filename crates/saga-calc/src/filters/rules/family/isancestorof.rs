//! Port of gramps/gen/filters/rules/family/_isancestorof.py: the ancestor families of a family: the first family of each parent's parents, and theirs.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use saga_model::baseobj::Handle;
use saga_model::family::Family;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass, py_int};

/// `rules.family.IsAncestorOf`.
pub static CLASS: RuleClass = RuleClass {
    module: "family",
    class_name: "IsAncestorOf",
    labels: &[Msg::tr("ID:"), Msg::tr("Inclusive:")],
    name: Msg::tr("Ancestor families of <family>"),
    description: Msg::tr("Matches ancestor families of the specified family"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make,
};

/// `IsAncestorOf`.
#[derive(Debug)]
pub struct IsAncestorOf {
    base: RuleBase,
    selected_handles: Mutex<HashSet<Handle>>,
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
        selected_handles: Mutex::new(HashSet::new()),
    })
}

impl Rule for IsAncestorOf {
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

/// `init_list`: add the family unless it is the first, then the first parent family of its father and of its mother. A family already added stops the walk.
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
    let handle = family.handle.clone().unwrap_or_default();
    if selected.contains(&handle) {
        return Ok(());
    }
    if depth >= crate::alive::MAX_DEPTH {
        return Err(Error::raise(
            "RecursionError",
            "maximum recursion depth exceeded",
        ));
    }
    if !first {
        selected.insert(handle);
    }
    for parent_handle in [&family.father_handle, &family.mother_handle] {
        let Some(parent_handle) = parent_handle.as_deref().filter(|h| !h.is_empty()) else {
            continue;
        };
        let parent = db.get_person_from_handle(parent_handle)?;
        if let Some(family_handle) = parent.parent_family_list.first().filter(|h| !h.is_empty()) {
            let parent_family = db.get_family_from_handle(family_handle)?;
            init_list(db, selected, Some(&parent_family), false, depth + 1)?;
        }
    }
    Ok(())
}
