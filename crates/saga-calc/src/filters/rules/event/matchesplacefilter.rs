//! Port of gramps/gen/filters/rules/event/_matchesplacefilter.py: the events at a place a custom place filter matches.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::{GenericFilter, Obj};
use crate::filters::rules::matchesfilterbase::{find_filter, prepare_filter, reset_filter};
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `rules.event.MatchesPlaceFilter`.
pub static CLASS: RuleClass = RuleClass {
    module: "event",
    class_name: "MatchesPlaceFilter",
    labels: &[Msg::tr("Place filter name:")],
    name: Msg::tr("Events of places matching the <place filter>"),
    description: Msg::tr(
        "Matches events that occurred at places that match the specified place filter name",
    ),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: Some("Place"),
    make,
};

/// `MatchesPlaceFilter`.
#[derive(Debug)]
pub struct MatchesPlaceFilter {
    base: RuleBase,
}

/// `MatchesPlaceFilter(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(MatchesPlaceFilter {
        base: RuleBase::new(class, arg, use_regex, use_case),
    })
}

impl Rule for MatchesPlaceFilter {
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
        let Obj::Event(event) = obj else {
            return Err(obj.no_attribute("place"));
        };
        let Some(filt) = find_filter(&self.base)? else {
            return Ok(false);
        };
        if event.place.is_empty() {
            return Ok(false);
        }
        let place = db.get_place_from_handle(&event.place)?;
        filt.apply_to_one(db, &Obj::Place(place))
    }
}
