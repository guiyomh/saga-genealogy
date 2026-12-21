//! Port of gramps/gen/filters/rules/_matcheseventfilterbase.py: the objects with an event that a custom event filter matches.

use std::sync::{Arc, Mutex};

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::{GenericFilter, Obj};
use crate::filters::rules::matchesfilterbase::{find_filter, prepare_filter, reset_filter};
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `MatchesEventFilterBase`.
pub static CLASS: RuleClass = RuleClass {
    module: "",
    class_name: "MatchesEventFilterBase",
    labels: &[Msg::plain("Event filter name:")],
    name: Msg::plain("Objects with events matching the <event filter>"),
    description: Msg::plain("Matches objects who have events that match a certain event filter"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: Some("Event"),
    make: super::matcheseventfilterbase::make,
};

/// `MatchesEventFilterBase`.
#[derive(Debug)]
pub struct MatchesEventFilterBase {
    base: RuleBase,
    /// `MEF_filt`, once prepared.
    filt: Mutex<Option<Option<Arc<GenericFilter>>>>,
}

/// `MatchesEventFilterBase(arg, use_regex, use_case)`, and the classes built on it.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(MatchesEventFilterBase {
        base: RuleBase::new(class, arg, use_regex, use_case),
        filt: Mutex::new(None),
    })
}

impl Rule for MatchesEventFilterBase {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        prepare_filter(&self.base, db)?;
        *self.filt.lock().unwrap_or_else(|e| e.into_inner()) = Some(find_filter(&self.base)?);
        Ok(())
    }

    fn reset(&self) {
        reset_filter(&self.base);
    }

    fn find_filter(&self) -> Option<Option<Arc<GenericFilter>>> {
        Some(find_filter(&self.base).ok().flatten())
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let filt = self
            .filt
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .ok_or_else(|| Error::attribute(self.base.class().class_name, "MEF_filt"))?;
        let Some(filt) = filt else {
            return Ok(false);
        };
        for eventhandle in obj.event_handles()? {
            let event = db.get_event_from_handle(&eventhandle)?;
            if filt.apply_to_one(db, &Obj::Event(event))? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
