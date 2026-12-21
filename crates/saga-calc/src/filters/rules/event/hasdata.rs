//! Port of gramps/gen/filters/rules/event/_hasdata.py: the events of a type, a date, a place and a description.

use std::sync::{Arc, Mutex};

use saga_date::date::{Comparison, Date};
use saga_model::eventtype::EventType;
use saga_model::grampstype::GrampsType;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `rules.event.HasData`.
pub static CLASS: RuleClass = RuleClass {
    module: "event",
    class_name: "HasData",
    labels: &[
        Msg::tr("Event type:"),
        Msg::tr("Date:"),
        Msg::tr("Place:"),
        Msg::tr("Description:"),
    ],
    name: Msg::tr("Events with <data>"),
    description: Msg::tr("Matches events with data of a particular value"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make,
};

/// What `prepare` sets: `event_type` and `date`, `None` for an empty argument.
#[derive(Debug, Clone, Default)]
struct Prepared {
    event_type: Option<EventType>,
    date: Option<Date>,
}

/// `HasData`.
#[derive(Debug)]
pub struct HasData {
    base: RuleBase,
    prepared: Mutex<Prepared>,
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
        prepared: Mutex::new(Prepared::default()),
    })
}

impl Rule for HasData {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, _db: &dyn ReadDb) -> Result<(), Error> {
        let event_type = self.base.arg(0)?;
        let date = self.base.arg(1)?;
        *self.prepared.lock().unwrap_or_else(|e| e.into_inner()) = Prepared {
            event_type: (!event_type.is_empty()).then(|| EventType::from_xml_str(&event_type)),
            date: (!date.is_empty()).then(|| saga_date::datehandler::parse(&date)),
        };
        Ok(())
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let Obj::Event(event) = obj else {
            return Err(obj.no_attribute("type"));
        };
        let prepared = self
            .prepared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if let Some(event_type) = prepared.event_type {
            if !event.r#type.eq_type(&event_type) {
                return Ok(false);
            }
        }
        if let Some(date) = prepared.date {
            if !event.date.match_date(&date, Comparison::Overlaps) {
                return Ok(false);
            }
        }
        if !self.base.arg(2)?.is_empty() {
            if event.place.is_empty() {
                return Ok(false);
            }
            let place = db.get_place_from_handle(&event.place)?;
            let place_title =
                crate::display_place::displayer().display(db, Some(&place), None, -1)?;
            if !self.base.match_substring(2, &place_title)? {
                return Ok(false);
            }
        }
        self.base.match_substring(3, &event.description)
    }
}
