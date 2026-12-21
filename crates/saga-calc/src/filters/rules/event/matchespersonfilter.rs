//! Port of gramps/gen/filters/rules/event/_matchespersonfilter.py: the events of the people a custom person filter matches, and optionally the events of their families.

use std::sync::{Arc, Mutex};

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::{GenericFilter, Obj};
use crate::filters::rules::matchesfilterbase::{find_filter, prepare_filter, reset_filter};
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass, py_int};

/// `rules.event.MatchesPersonFilter`.
pub static CLASS: RuleClass = RuleClass {
    module: "event",
    class_name: "MatchesPersonFilter",
    labels: &[
        Msg::tr("Person filter name:"),
        Msg::tr("Include Family events:"),
    ],
    name: Msg::tr("Events of persons matching the <person filter>"),
    description: Msg::tr("Matches events of persons matched by the specified person filter name"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: Some("Person"),
    make,
};

/// `MatchesPersonFilter`.
#[derive(Debug)]
pub struct MatchesPersonFilter {
    base: RuleBase,
    /// `MPF_famevents`, once prepared.
    famevents: Mutex<Option<bool>>,
}

/// `MatchesPersonFilter(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(MatchesPersonFilter {
        base: RuleBase::new(class, arg, use_regex, use_case),
        famevents: Mutex::new(None),
    })
}

/// Whether the filter matches the person with that handle, if any.
fn matches_person(
    filt: &GenericFilter,
    db: &dyn ReadDb,
    handle: Option<&str>,
) -> Result<bool, Error> {
    match handle.filter(|h| !h.is_empty()) {
        Some(handle) => filt.apply_to_one(db, &Obj::Person(db.get_person_from_handle(handle)?)),
        None => Ok(false),
    }
}

impl Rule for MatchesPersonFilter {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    /// A missing second argument means no family events; another error of its `int` is raised.
    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        prepare_filter(&self.base, db)?;
        let famevents = match self.base.arg(1) {
            Ok(value) => py_int(&value)? != 0,
            Err(_) => false,
        };
        *self.famevents.lock().unwrap_or_else(|e| e.into_inner()) = Some(famevents);
        Ok(())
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
        let handle = obj.handle();
        for (_, person_handle) in db.find_backlink_handles(&handle, Some(&["Person"])) {
            let person = db.get_person_from_handle(&person_handle)?;
            if filt.apply_to_one(db, &Obj::Person(person))? {
                return Ok(true);
            }
        }
        let famevents = self
            .famevents
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .ok_or_else(|| Error::attribute(self.base.class().class_name, "MPF_famevents"))?;
        if famevents {
            for (_, family_handle) in db.find_backlink_handles(&handle, Some(&["Family"])) {
                let family = db.get_family_from_handle(&family_handle)?;
                if matches_person(&filt, db, family.father_handle.as_deref())?
                    || matches_person(&filt, db, family.mother_handle.as_deref())?
                {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
}
