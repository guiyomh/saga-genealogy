//! Port of gramps/gen/filters/rules/person/_hasdeath.py: the people with a death of a date, a place and a description.

use std::sync::{Arc, Mutex};

use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::person::person_of;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};
use saga_date::date::{Comparison, Date};
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::grampstype::GrampsType;

/// `rules.person.HasDeath`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "HasDeath",
    labels: &[Msg::tr("Date:"), Msg::tr("Place:"), Msg::tr("Description:")],
    name: Msg::tr("People with the <death data>"),
    description: Msg::tr("Matches people with death data of a particular value"),
    category: Msg::tr("Event filters"),
    allow_regex: true,
    namespace: None,
    make,
};

/// `HasDeath`.
#[derive(Debug)]
pub struct HasDeath {
    base: RuleBase,
    /// `self.date`.
    date: Mutex<Option<Date>>,
}

/// `HasDeath(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasDeath {
        base: RuleBase::new(class, arg, use_regex, use_case),
        date: Mutex::new(None),
    })
}

impl Rule for HasDeath {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, _db: &dyn ReadDb) -> Result<(), Error> {
        let date = self.base.arg(0)?;
        *self.date.lock().unwrap_or_else(|e| e.into_inner()) =
            (!date.is_empty()).then(|| saga_date::datehandler::parse(&date));
        Ok(())
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let person: &Person = person_of(obj, "event_ref_list")?;
        let date = self.date.lock().unwrap_or_else(|e| e.into_inner()).clone();
        for event_ref in &person.event_ref_list {
            if event_ref.role.value() != EventRoleType::PRIMARY {
                continue;
            }
            let event = db.get_event_from_handle(event_ref.r#ref.as_deref().unwrap_or_default())?;
            if event.r#type.value() != EventType::DEATH {
                continue;
            }
            if !self.base.match_substring(2, &event.description)? {
                continue;
            }
            if let Some(date) = &date {
                if !event.date.match_date(date, Comparison::Overlaps) {
                    continue;
                }
            }
            if !self.base.arg(1)?.is_empty() {
                if event.place.is_empty() {
                    continue;
                }
                let place = db.get_place_from_handle(&event.place)?;
                let place_title =
                    crate::display_place::displayer().display(db, Some(&place), None, -1)?;
                if !self.base.match_substring(1, &place_title)? {
                    continue;
                }
            }
            return Ok(true);
        }
        Ok(false)
    }
}
