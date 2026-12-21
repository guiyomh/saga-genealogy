//! Port of gramps/gen/filters/rules/person/_isdescendantfamilyoffiltermatch.py: the descendants, and their spouses, of the people a custom filter matches, with those people and their spouses.

use std::collections::HashSet;
use std::sync::Arc;

use saga_model::baseobj::Handle;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

use super::isdescendantfamilyof::add_matches;
use super::kin::{Selected, SubFilter, matching_people};

/// `rules.person.IsDescendantFamilyOfFilterMatch`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "IsDescendantFamilyOfFilterMatch",
    labels: &[Msg::tr("Filter name:")],
    name: Msg::tr("Descendant family members of <filter> match"),
    description: Msg::tr(
        "Matches people that are descendants or the spouse of anybody matched by a filter",
    ),
    category: Msg::tr("Descendant filters"),
    allow_regex: false,
    namespace: None,
    make: super::isdescendantfamilyoffiltermatch::make,
};

/// `IsDescendantFamilyOfFilterMatch`.
#[derive(Debug)]
pub struct IsDescendantFamilyOfFilterMatch {
    base: RuleBase,
    selected: Selected,
    matchfilt: SubFilter,
}

/// `IsDescendantFamilyOfFilterMatch(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(IsDescendantFamilyOfFilterMatch {
        base: RuleBase::new(class, arg, use_regex, use_case),
        selected: Selected::default(),
        matchfilt: SubFilter::default(),
    })
}

impl Rule for IsDescendantFamilyOfFilterMatch {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        self.selected.set(HashSet::new());
        let filt = self
            .matchfilt
            .prepare(self.base.list().into_iter().take(1).collect(), db)?;
        let mut selected = HashSet::new();
        let result = (|| -> Result<(), Error> {
            for person in matching_people(db, &filt)? {
                add_matches(db, &mut selected, Some(person))?;
            }
            Ok(())
        })();
        self.selected.set(selected);
        result
    }

    fn reset(&self) {
        self.matchfilt.reset();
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
