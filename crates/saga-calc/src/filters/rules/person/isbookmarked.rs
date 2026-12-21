//! Port of gramps/gen/filters/rules/person/_isbookmarked.py: the bookmarked people.

use std::collections::HashSet;
use std::sync::Arc;

use saga_model::baseobj::Handle;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

use super::kin::Selected;

/// `rules.person.IsBookmarked`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "IsBookmarked",
    labels: &[],
    name: Msg::tr("Bookmarked people"),
    description: Msg::tr("Matches the people on the bookmark list"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: super::isbookmarked::make,
};

/// `IsBookmarked`.
#[derive(Debug)]
pub struct IsBookmarked {
    base: RuleBase,
    selected: Selected,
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
        selected: Selected::default(),
    })
}

impl Rule for IsBookmarked {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        self.selected.set(db.get_bookmarks().into_iter().collect());
        Ok(())
    }

    fn selected_handles(&self) -> Option<HashSet<Handle>> {
        self.selected.get()
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        self.selected
            .contains(self.base.class().class_name, &obj.handle())
    }
}
