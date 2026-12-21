//! Port of gramps/gen/filters/rules/place/_hasnolatorlon.py: the places without a latitude or without a longitude.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};
use crate::pyconv::py_strip;

/// `rules.place.HasNoLatOrLon`.
pub static CLASS: RuleClass = RuleClass {
    module: "place",
    class_name: "HasNoLatOrLon",
    labels: &[],
    name: Msg::tr("Places with no latitude or longitude given"),
    description: Msg::tr("Matches places with empty latitude or longitude"),
    category: Msg::tr("Position filters"),
    allow_regex: false,
    namespace: None,
    make: self::make,
};

/// `HasNoLatOrLon`.
#[derive(Debug)]
pub struct HasNoLatOrLon {
    base: RuleBase,
}

/// `HasNoLatOrLon(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasNoLatOrLon {
        base: RuleBase::new(class, arg, use_regex, use_case),
    })
}

impl Rule for HasNoLatOrLon {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let Obj::Place(place) = obj else {
            return Err(obj.no_attribute("lat"));
        };
        Ok(py_strip(&place.lat).is_empty() || py_strip(&place.long).is_empty())
    }
}
