//! Port of gramps/gen/filters/rules/person/_isparentoffiltermatch.py: the parents of the people a custom filter matches.

use std::collections::HashSet;
use std::sync::Arc;

use saga_model::baseobj::Handle;
use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

use super::kin::{Selected, SubFilter, matching_people};

/// `rules.person.IsParentOfFilterMatch`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "IsParentOfFilterMatch",
    labels: &[Msg::tr("Filter name:")],
    name: Msg::tr("Parents of <filter> match"),
    description: Msg::tr("Matches parents of anybody matched by a filter"),
    category: Msg::tr("Family filters"),
    allow_regex: false,
    namespace: None,
    make: super::isparentoffiltermatch::make,
};

/// `IsParentOfFilterMatch`.
#[derive(Debug)]
pub struct IsParentOfFilterMatch {
    base: RuleBase,
    selected: Selected,
    filt: SubFilter,
}

/// `IsParentOfFilterMatch(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(IsParentOfFilterMatch {
        base: RuleBase::new(class, arg, use_regex, use_case),
        selected: Selected::default(),
        filt: SubFilter::default(),
    })
}

/// `init_list`: add the parents of the families of the parents of `person`.
fn init_list(
    db: &dyn ReadDb,
    selected: &mut HashSet<Handle>,
    person: &Person,
) -> Result<(), Error> {
    for fam_id in &person.parent_family_list {
        let fam = db.get_family_from_handle(fam_id)?;
        selected.extend(
            [fam.father_handle, fam.mother_handle]
                .into_iter()
                .flatten()
                .filter(|h| !h.is_empty()),
        );
    }
    Ok(())
}

impl Rule for IsParentOfFilterMatch {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        self.selected.set(HashSet::new());
        let filt = self.filt.prepare(self.base.list(), db)?;
        let mut selected = HashSet::new();
        let result = (|| -> Result<(), Error> {
            for person in matching_people(db, &filt)? {
                init_list(db, &mut selected, &person)?;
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
