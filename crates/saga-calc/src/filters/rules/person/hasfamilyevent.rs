//! Port of gramps/gen/filters/rules/person/_hasfamilyevent.py: the people with a family event of a type, a date, a place and a description.

use std::sync::{Arc, Mutex};

use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::person::person_of;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};
use saga_date::date::{Comparison, Date};
use saga_model::eventtype::EventType;
use saga_model::grampstype::GrampsType;

/// `rules.person.HasFamilyEvent`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "HasFamilyEvent",
    labels: &[
        Msg::tr("Family event:"),
        Msg::tr("Date:"),
        Msg::tr("Place:"),
        Msg::tr("Description:"),
    ],
    name: Msg::tr("People with the family <event>"),
    description: Msg::tr("Matches people with a family event of a particular value"),
    category: Msg::tr("Event filters"),
    allow_regex: true,
    namespace: None,
    make,
};

/// What `prepare` sets: `event_type` and `date`, kept from a previous preparation when their argument is empty, as in Gramps.
#[derive(Debug, Default)]
struct Prepared {
    event_type: Option<EventType>,
    date: Option<Date>,
}

/// `HasFamilyEvent`.
#[derive(Debug)]
pub struct HasFamilyEvent {
    base: RuleBase,
    prepared: Mutex<Prepared>,
}

/// `HasFamilyEvent(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasFamilyEvent {
        base: RuleBase::new(class, arg, use_regex, use_case),
        prepared: Mutex::new(Prepared::default()),
    })
}

impl Rule for HasFamilyEvent {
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
        let person: &Person = person_of(obj, "family_list")?;
        let (event_type, date) = {
            let prepared = self.prepared.lock().unwrap_or_else(|e| e.into_inner());
            (prepared.event_type.clone(), prepared.date.clone())
        };
        for handle in &person.family_list {
            let family = db.get_family_from_handle(handle)?;
            for event_ref in &family.event_ref_list {
                let event =
                    db.get_event_from_handle(event_ref.r#ref.as_deref().unwrap_or_default())?;
                let mut val = true;
                if let Some(event_type) = &event_type {
                    if !event.r#type.eq_type(event_type) {
                        val = false;
                    }
                }
                if !self.base.arg(3)?.is_empty()
                    && !self.base.match_substring(3, &event.description)?
                {
                    val = false;
                }
                if let Some(date) = &date {
                    if !event.date.match_date(date, Comparison::Overlaps) {
                        val = false;
                    }
                }
                if !self.base.arg(2)?.is_empty() {
                    if event.place.is_empty() {
                        val = false;
                    } else {
                        let place = db.get_place_from_handle(&event.place)?;
                        let place_title = crate::display_place::displayer().display(
                            db,
                            Some(&place),
                            None,
                            -1,
                        )?;
                        if !self.base.match_substring(2, &place_title)? {
                            val = false;
                        }
                    }
                }
                if val {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
}
