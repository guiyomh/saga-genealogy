//! Port of gramps/gen/filters/rules/_matchesfilterbase.py: the objects a custom filter matches, the filter found by name among the custom filters of the rule's namespace.
//!
//! Gramps logs a warning when the filter is not found; Saga does not log.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::genericfilter::{GenericFilter, Obj};
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};
use crate::filters::{Error, custom_filters};

/// `MatchesFilterBase`.
pub static CLASS: RuleClass = RuleClass {
    module: "",
    class_name: "MatchesFilterBase",
    labels: &[Msg::tr("Filter name:")],
    name: Msg::plain("Objects matching the <filter>"),
    description: Msg::plain("Matches objects matched by the specified filter name"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: super::matchesfilterbase::make,
};

/// `MatchesFilterBase`.
#[derive(Debug)]
pub struct MatchesFilterBase {
    base: RuleBase,
}

/// `MatchesFilterBase(arg, use_regex, use_case)`, and the classes built on it.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(MatchesFilterBase {
        base: RuleBase::new(class, arg, use_regex, use_case),
    })
}

/// `find_filter`: the custom filter of the rule's namespace named by its first argument. A rule class without a namespace finds none.
pub fn find_filter(base: &RuleBase) -> Result<Option<Arc<GenericFilter>>, Error> {
    let Some(filters) = custom_filters() else {
        return Ok(None);
    };
    let name = base.arg(0)?;
    let Some(namespace) = base.class().namespace else {
        return Ok(None);
    };
    Ok(filters.find(namespace, &name))
}

/// `MatchesFilterBase.prepare`: prepare the rules of the filter.
pub fn prepare_filter(base: &RuleBase, db: &dyn ReadDb) -> Result<(), Error> {
    if let Some(filt) = find_filter(base)? {
        for rule in &filt.flist {
            rule.requestprepare(db)?;
        }
    }
    Ok(())
}

/// `MatchesFilterBase.reset`: reset the rules of the filter.
pub fn reset_filter(base: &RuleBase) {
    if let Ok(Some(filt)) = find_filter(base) {
        for rule in &filt.flist {
            rule.requestreset();
        }
    }
}

impl Rule for MatchesFilterBase {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        prepare_filter(&self.base, db)
    }

    fn reset(&self) {
        reset_filter(&self.base);
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        match find_filter(&self.base)? {
            Some(filt) => filt.apply_to_one(db, obj),
            None => Ok(false),
        }
    }

    fn find_filter(&self) -> Option<Option<Arc<GenericFilter>>> {
        Some(find_filter(&self.base).ok().flatten())
    }
}
