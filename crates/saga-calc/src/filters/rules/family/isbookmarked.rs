//! Port of gramps/gen/filters/rules/family/_isbookmarked.py: the bookmarked families.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use saga_model::baseobj::Handle;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `rules.family.IsBookmarked`.
pub static CLASS: RuleClass = RuleClass {
    module: "family",
    class_name: "IsBookmarked",
    labels: &[],
    name: Msg::tr("Bookmarked families"),
    description: Msg::tr("Matches the families on the bookmark list"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make,
};

/// `IsBookmarked`.
#[derive(Debug)]
pub struct IsBookmarked {
    base: RuleBase,
    selected_handles: Mutex<HashSet<Handle>>,
}

/// `IsBookmarked(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(IsBookmarked {
        base: RuleBase::new(class, arg, use_regex, use_case),
        selected_handles: Mutex::new(HashSet::new()),
    })
}

impl Rule for IsBookmarked {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        *self
            .selected_handles
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = db.get_family_bookmarks().into_iter().collect();
        Ok(())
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
