//! Port of gramps/gen/filters/rules/event/_hasdayofweek.py: the events on a day of the week (Monday is 0).

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass, py_int};

/// `rules.event.HasDayOfWeek`.
pub static CLASS: RuleClass = RuleClass {
    module: "event",
    class_name: "HasDayOfWeek",
    labels: &[Msg::tr("Day of Week:")],
    name: Msg::tr("Events occurring on a particular day of the week"),
    description: Msg::tr("Matches events occurring on a particular day of the week"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make,
};

/// `HasDayOfWeek`.
#[derive(Debug)]
pub struct HasDayOfWeek {
    base: RuleBase,
}

/// `HasDayOfWeek(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasDayOfWeek {
        base: RuleBase::new(class, arg, use_regex, use_case),
    })
}

impl Rule for HasDayOfWeek {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    /// A date is always true in Python; the day is read as a Python `int` even when the date has none.
    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let Obj::Event(event) = obj else {
            return Err(obj.no_attribute("date"));
        };
        let day = self.base.arg(0)?;
        if day.is_empty() {
            return Ok(false);
        }
        let dow = event.date.get_dow();
        Ok(dow == Some(py_int(&day)?))
    }
}
