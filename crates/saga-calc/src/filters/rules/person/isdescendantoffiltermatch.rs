//! Port of gramps/gen/filters/rules/person/_isdescendantoffiltermatch.py: the descendants of the people a custom filter matches.

use std::collections::HashSet;
use std::sync::Arc;

use saga_model::baseobj::Handle;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

use super::isdescendantof::init_list;
use super::kin::{Selected, SubFilter, matching_people, not_inclusive};

/// `rules.person.IsDescendantOfFilterMatch`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "IsDescendantOfFilterMatch",
    labels: &[Msg::tr("Filter name:")],
    name: Msg::tr("Descendants of <filter> match"),
    description: Msg::tr("Matches people that are descendants of anybody matched by a filter"),
    category: Msg::tr("Descendant filters"),
    allow_regex: false,
    namespace: None,
    make: super::isdescendantoffiltermatch::make,
};

/// `IsDescendantOfFilterMatch`.
#[derive(Debug)]
pub struct IsDescendantOfFilterMatch {
    base: RuleBase,
    selected: Selected,
    filt: SubFilter,
}

/// `IsDescendantOfFilterMatch(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(IsDescendantOfFilterMatch {
        base: RuleBase::new(class, arg, use_regex, use_case),
        selected: Selected::default(),
        filt: SubFilter::default(),
    })
}

impl Rule for IsDescendantOfFilterMatch {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        self.selected.set(HashSet::new());
        let first = not_inclusive(&self.base, 1)?;
        let filt = self
            .filt
            .prepare(self.base.list().into_iter().take(1).collect(), db)?;
        let mut selected = HashSet::new();
        let result = (|| -> Result<(), Error> {
            for person in matching_people(db, &filt)? {
                init_list(db, &mut selected, Some(person), first, 0)?;
            }
            Ok(())
        })();
        self.selected.set(selected);
        result
    }

    fn reset(&self) {
        self.filt.reset();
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
