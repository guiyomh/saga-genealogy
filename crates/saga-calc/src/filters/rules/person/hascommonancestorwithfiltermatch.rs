//! Port of gramps/gen/filters/rules/person/_hascommonancestorwithfiltermatch.py: the people who have an ancestor in common with someone a custom filter matches.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

use super::hascommonancestorwith::Ancestry;
use super::kin::{SubFilter, handle, matching_people};

/// `rules.person.HasCommonAncestorWithFilterMatch`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "HasCommonAncestorWithFilterMatch",
    labels: &[Msg::tr("Filter name:")],
    name: Msg::tr("People with a common ancestor with <filter> match"),
    description: Msg::tr(
        "Matches people that have a common ancestor with anybody matched by a filter",
    ),
    category: Msg::tr("Ancestral filters"),
    allow_regex: false,
    namespace: None,
    make: super::hascommonancestorwithfiltermatch::make,
};

/// `HasCommonAncestorWithFilterMatch`.
#[derive(Debug)]
pub struct HasCommonAncestorWithFilterMatch {
    base: RuleBase,
    ancestry: Ancestry,
    filt: SubFilter,
}

/// `HasCommonAncestorWithFilterMatch(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasCommonAncestorWithFilterMatch {
        base: RuleBase::new(class, arg, use_regex, use_case),
        ancestry: Ancestry::default(),
        filt: SubFilter::default(),
    })
}

impl Rule for HasCommonAncestorWithFilterMatch {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        self.ancestry.clear_cache();
        self.ancestry.set_with_people(Vec::new());
        let filt = self.filt.prepare(self.base.list(), db)?;
        let mut with_people = Vec::new();
        let result = (|| -> Result<(), Error> {
            for person in matching_people(db, &filt)? {
                with_people.push(handle(&person));
                self.ancestry.add_ancs(db, &person)?;
            }
            Ok(())
        })();
        self.ancestry.set_with_people(with_people);
        result
    }

    fn reset(&self) {
        self.filt.reset();
        self.ancestry.clear_cache();
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        self.ancestry
            .apply_to_one(self.base.class().class_name, db, obj)
    }
}
