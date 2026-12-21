//! Port of gramps/gen/filters/rules/person/_iswitness.py: the people who are witnesses of an event, of a type or of any type.

use std::sync::{Arc, Mutex};

use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::person::person_of;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::grampstype::GrampsType;

/// `rules.person.IsWitness`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "IsWitness",
    labels: &[Msg::tr("Event type:")],
    name: Msg::tr("Witnesses"),
    description: Msg::tr("Matches people who are witnesses in any event"),
    category: Msg::tr("Event filters"),
    allow_regex: false,
    namespace: None,
    make,
};

/// `IsWitness`.
#[derive(Debug)]
pub struct IsWitness {
    base: RuleBase,
    /// What `prepare` sets, kept from a previous preparation when the argument is empty, as in Gramps.
    wanted: Mutex<Option<EventType>>,
}

/// `IsWitness(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(IsWitness {
        base: RuleBase::new(class, arg, use_regex, use_case),
        wanted: Mutex::new(None),
    })
}

impl Rule for IsWitness {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, _db: &dyn ReadDb) -> Result<(), Error> {
        let value = self.base.arg(0)?;
        if !value.is_empty() {
            *self.wanted.lock().unwrap_or_else(|e| e.into_inner()) =
                Some(EventType::from_xml_str(&value));
        }
        Ok(())
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let wanted = self
            .wanted
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let person: &Person = person_of(obj, "event_ref_list")?;
        for event_ref in &person.event_ref_list {
            if event_ref.role.value() != EventRoleType::WITNESS {
                continue;
            }
            let Some(wanted) = &wanted else {
                return Ok(true);
            };
            let event = db.get_event_from_handle(event_ref.r#ref.as_deref().unwrap_or_default())?;
            if event.r#type.eq_type(wanted) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
