//! Port of gramps/gen/filters/rules/person/_issiblingoffiltermatch.py: the siblings of the people a custom filter matches: the other children of the first family of their parents.

use std::collections::HashSet;
use std::sync::Arc;

use saga_model::baseobj::Handle;
use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

use super::kin::{Selected, SubFilter, matching_people};

/// `rules.person.IsSiblingOfFilterMatch`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "IsSiblingOfFilterMatch",
    labels: &[Msg::tr("Filter name:")],
    name: Msg::tr("Siblings of <filter> match"),
    description: Msg::tr("Matches siblings of anybody matched by a filter"),
    category: Msg::tr("Family filters"),
    allow_regex: false,
    namespace: None,
    make: super::issiblingoffiltermatch::make,
};

/// `IsSiblingOfFilterMatch`.
#[derive(Debug)]
pub struct IsSiblingOfFilterMatch {
    base: RuleBase,
    selected: Selected,
    matchfilt: SubFilter,
}

/// `IsSiblingOfFilterMatch(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(IsSiblingOfFilterMatch {
        base: RuleBase::new(class, arg, use_regex, use_case),
        selected: Selected::default(),
        matchfilt: SubFilter::default(),
    })
}

/// `init_list`: add the other children of the first family of the parents of `person`.
fn init_list(
    db: &dyn ReadDb,
    selected: &mut HashSet<Handle>,
    person: &Person,
) -> Result<(), Error> {
    let Some(fam_id) = person.parent_family_list.first().filter(|h| !h.is_empty()) else {
        return Ok(());
    };
    let fam = db.get_family_from_handle(fam_id)?;
    selected.extend(
        fam.child_ref_list
            .iter()
            .filter(|child_ref| child_ref.r#ref != person.handle)
            .filter_map(|child_ref| child_ref.r#ref.clone()),
    );
    Ok(())
}

impl Rule for IsSiblingOfFilterMatch {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        self.selected.set(HashSet::new());
        let filt = self.matchfilt.prepare(self.base.list(), db)?;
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
