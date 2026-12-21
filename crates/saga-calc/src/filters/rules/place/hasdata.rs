//! Port of gramps/gen/filters/rules/place/_hasdata.py: the places with a name, a type and a code.

use std::sync::{Arc, Mutex};

use saga_model::grampstype::GrampsType;
use saga_model::placetype::PlaceType;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `rules.place.HasData`.
pub static CLASS: RuleClass = RuleClass {
    module: "place",
    class_name: "HasData",
    labels: &[
        Msg::trc("Name:", "place"),
        Msg::tr("Place type:"),
        Msg::tr("Code:"),
    ],
    name: Msg::tr("Places matching parameters"),
    description: Msg::tr("Matches places with particular parameters"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: self::make,
};

/// `HasData`.
#[derive(Debug)]
pub struct HasData {
    base: RuleBase,
    /// `place_type`: set by `prepare` when a type is given, and kept, as in Gramps, until the next one.
    place_type: Mutex<Option<PlaceType>>,
}

/// `HasData(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasData {
        base: RuleBase::new(class, arg, use_regex, use_case),
        place_type: Mutex::new(None),
    })
}

impl Rule for HasData {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, _db: &dyn ReadDb) -> Result<(), Error> {
        let place_type = self.base.arg(1)?;
        if !place_type.is_empty() {
            *self.place_type.lock().unwrap_or_else(|e| e.into_inner()) =
                Some(PlaceType::from_xml_str(&place_type));
        }
        Ok(())
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let Obj::Place(place) = obj else {
            return Err(obj.no_attribute("get_all_names"));
        };
        // `match_name`: any of the names.
        let mut name_match = false;
        for name in place.get_all_names() {
            if self.base.match_substring(0, &name.value)? {
                name_match = true;
                break;
            }
        }
        if !name_match {
            return Ok(false);
        }
        if let Some(place_type) = &*self.place_type.lock().unwrap_or_else(|e| e.into_inner()) {
            if !place.place_type.eq_type(place_type) {
                return Ok(false);
            }
        }
        self.base.match_substring(2, &place.code)
    }
}
