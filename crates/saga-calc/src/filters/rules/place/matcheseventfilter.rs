//! Port of gramps/gen/filters/rules/place/_matcheseventfilter.py: the places of the events that a custom event filter matches.
//!
//! Gramps goes through the events that reference the place in the order of its reference table; Saga in the order of `find_backlink_handles`, which only decides when an error is raised.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::{GenericFilter, Obj};
use crate::filters::rules::matchesfilterbase::{find_filter, prepare_filter, reset_filter};
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `rules.place.MatchesEventFilter`.
pub static CLASS: RuleClass = RuleClass {
    module: "place",
    class_name: "MatchesEventFilter",
    labels: &[Msg::tr("Event filter name:")],
    name: Msg::tr("Places of events matching the <event filter>"),
    description: Msg::tr(
        "Matches places where events happened that match the specified event filter name",
    ),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: Some("Event"),
    make: self::make,
};

/// `MatchesEventFilter`.
#[derive(Debug)]
pub struct MatchesEventFilter {
    base: RuleBase,
}

/// `MatchesEventFilter(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(MatchesEventFilter {
        base: RuleBase::new(class, arg, use_regex, use_case),
    })
}

impl Rule for MatchesEventFilter {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        prepare_filter(&self.base, db)
    }

    fn reset(&self) {
        reset_filter(&self.base);
    }

    fn find_filter(&self) -> Option<Option<Arc<GenericFilter>>> {
        Some(find_filter(&self.base).ok().flatten())
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let Some(filt) = find_filter(&self.base)? else {
            return Ok(false);
        };
        for (_classname, handle) in db.find_backlink_handles(&obj.handle(), Some(&["Event"])) {
            let event = db.get_event_from_handle(&handle)?;
            if filt.apply_to_one(db, &Obj::Event(event))? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
