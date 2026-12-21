//! Port of gramps/gen/filters/rules/_haseventbase.py: the events of a type, a date, a place, a description and participants.

use std::sync::{Arc, Mutex};

use saga_date::date::{Comparison, Date};
use saga_model::eventtype::EventType;
use saga_model::grampstype::GrampsType;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `HasEventBase`.
pub static CLASS: RuleClass = RuleClass {
    module: "",
    class_name: "HasEventBase",
    labels: &[
        Msg::plain("Event type:"),
        Msg::plain("Date:"),
        Msg::plain("Place:"),
        Msg::plain("Description:"),
        Msg::plain("Main Participants:"),
    ],
    name: Msg::plain("Events matching parameters"),
    description: Msg::plain("Matches events with particular parameters"),
    category: Msg::tr("Event filters"),
    allow_regex: true,
    namespace: None,
    make: super::haseventbase::make,
};

/// What `prepare` sets; each value is kept when its argument is empty.
#[derive(Debug, Default)]
struct Prepared {
    date: Option<Date>,
    event_type: Option<EventType>,
}

/// `HasEventBase`.
#[derive(Debug)]
pub struct HasEventBase {
    base: RuleBase,
    prepared: Mutex<Prepared>,
}

/// `HasEventBase(arg, use_regex, use_case)`, and the classes built on it.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasEventBase {
        base: RuleBase::new(class, arg, use_regex, use_case),
        prepared: Mutex::new(Prepared::default()),
    })
}

impl Rule for HasEventBase {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    /// Gramps ignores any error of the date, a missing argument included.
    fn prepare(&self, _db: &dyn ReadDb) -> Result<(), Error> {
        let event_type = self.base.arg(0)?;
        let mut prepared = self.prepared.lock().unwrap_or_else(|e| e.into_inner());
        if !event_type.is_empty() {
            prepared.event_type = Some(EventType::from_xml_str(&event_type));
        }
        if let Ok(date) = self.base.arg(1) {
            if !date.is_empty() {
                prepared.date = Some(saga_date::datehandler::parse(&date));
            }
        }
        Ok(())
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let Obj::Event(event) = obj else {
            return Err(obj.no_attribute("type"));
        };
        let (event_type, date) = {
            let prepared = self.prepared.lock().unwrap_or_else(|e| e.into_inner());
            (prepared.event_type.clone(), prepared.date.clone())
        };
        if let Some(event_type) = event_type {
            if event_type.is_custom() && self.base.use_regex {
                let regex = self
                    .base
                    .regex(0)
                    .ok_or_else(|| Error::attribute("NoneType", "search"))?;
                if !regex.is_match(&event.r#type.to_string()) {
                    return Ok(false);
                }
            } else if !event.r#type.eq_type(&event_type) {
                return Ok(false);
            }
        }
        if !self.base.match_substring(3, &event.description)? {
            return Ok(false);
        }
        if let Some(date) = date {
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
        let handle = obj.handle();
        let participants = crate::utils_db::get_participant_from_event(db, &handle, true)?;
        self.base.match_substring(4, &participants)
    }
}
