//! Port of gramps/gen/filters/rules/place/_isenclosedby.py: the places inside a place, at any level, and that place itself when inclusive.

use std::sync::{Arc, Mutex};

use saga_model::baseobj::Handle;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};
use crate::location::located_in;

/// `rules.place.IsEnclosedBy`.
pub static CLASS: RuleClass = RuleClass {
    module: "place",
    class_name: "IsEnclosedBy",
    labels: &[Msg::tr("ID:"), Msg::tr("Inclusive:")],
    name: Msg::tr("Places enclosed by another place"),
    description: Msg::tr("Matches a place enclosed by a particular place"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: self::make,
};

/// `IsEnclosedBy`.
#[derive(Debug)]
pub struct IsEnclosedBy {
    base: RuleBase,
    /// `handle`, once prepared: the handle of the enclosing place, if found.
    handle: Mutex<Option<Option<Handle>>>,
}

/// `IsEnclosedBy(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(IsEnclosedBy {
        base: RuleBase::new(class, arg, use_regex, use_case),
        handle: Mutex::new(None),
    })
}

impl Rule for IsEnclosedBy {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        *self.handle.lock().unwrap_or_else(|e| e.into_inner()) = Some(None);
        let place = db.get_place_from_gramps_id(&self.base.arg(0)?)?;
        *self.handle.lock().unwrap_or_else(|e| e.into_inner()) =
            Some(place.map(|p| p.handle.unwrap_or_default()));
        Ok(())
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let handle = self
            .handle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .ok_or_else(|| Error::attribute(self.base.class().class_name, "handle"))?;
        let Some(handle) = handle else {
            return Ok(false);
        };
        let place_handle = obj.handle();
        if self.base.arg(1)? == "1" && place_handle == handle {
            return Ok(true);
        }
        Ok(located_in(db, &place_handle, &handle)?)
    }
}
