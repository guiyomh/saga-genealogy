//! Port of gramps/gen/filters/rules/person/_ischildoffiltermatch.py: the children of the people a custom filter matches.

use std::collections::HashSet;
use std::sync::Arc;

use saga_model::baseobj::Handle;
use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

use super::kin::{Selected, SubFilter, matching_people};

/// `rules.person.IsChildOfFilterMatch`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "IsChildOfFilterMatch",
    labels: &[Msg::tr("Filter name:")],
    name: Msg::tr("Children of <filter> match"),
    description: Msg::tr("Matches children of anybody matched by a filter"),
    category: Msg::tr("Family filters"),
    allow_regex: false,
    namespace: None,
    make: super::ischildoffiltermatch::make,
};

/// `IsChildOfFilterMatch`.
#[derive(Debug)]
pub struct IsChildOfFilterMatch {
    base: RuleBase,
    selected: Selected,
    filt: SubFilter,
}

/// `IsChildOfFilterMatch(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(IsChildOfFilterMatch {
        base: RuleBase::new(class, arg, use_regex, use_case),
        selected: Selected::default(),
        filt: SubFilter::default(),
    })
}

/// `init_list`: add the children of the families of `person`.
fn init_list(
    db: &dyn ReadDb,
    selected: &mut HashSet<Handle>,
    person: &Person,
) -> Result<(), Error> {
    for fam_id in &person.family_list {
        let fam = db.get_family_from_handle(fam_id)?;
        selected.extend(
            fam.child_ref_list
                .iter()
                .filter_map(|child_ref| child_ref.r#ref.clone()),
        );
    }
    Ok(())
}

impl Rule for IsChildOfFilterMatch {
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
