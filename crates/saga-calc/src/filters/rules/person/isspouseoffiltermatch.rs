//! Port of gramps/gen/filters/rules/person/_isspouseoffiltermatch.py: the spouses of the people a custom filter matches.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

use super::kin::{SubFilter, person};

/// `rules.person.IsSpouseOfFilterMatch`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "IsSpouseOfFilterMatch",
    labels: &[Msg::tr("Filter name:")],
    name: Msg::tr("Spouses of <filter> match"),
    description: Msg::tr("Matches people married to anybody matching a filter"),
    category: Msg::tr("Family filters"),
    allow_regex: false,
    namespace: None,
    make: super::isspouseoffiltermatch::make,
};

/// `IsSpouseOfFilterMatch`.
#[derive(Debug)]
pub struct IsSpouseOfFilterMatch {
    base: RuleBase,
    filt: SubFilter,
}

/// `IsSpouseOfFilterMatch(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(IsSpouseOfFilterMatch {
        base: RuleBase::new(class, arg, use_regex, use_case),
        filt: SubFilter::default(),
    })
}

impl Rule for IsSpouseOfFilterMatch {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        self.filt.prepare(self.base.list(), db)?;
        Ok(())
    }

    fn reset(&self) {
        self.filt.reset();
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let person = person(obj, "family_list")?;
        for family_handle in &person.family_list {
            let family = db.get_family_from_handle(family_handle)?;
            for spouse_id in [&family.father_handle, &family.mother_handle] {
                let Some(spouse_id) = spouse_id.as_deref().filter(|h| !h.is_empty()) else {
                    continue;
                };
                if Some(spouse_id) == person.handle.as_deref() {
                    continue;
                }
                let filt = self.filt.rule(self.base.class().class_name, "filt")?;
                let spouse = Obj::Person(db.get_person_from_handle(spouse_id)?);
                if filt.apply_to_one(db, &spouse)? {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
}
