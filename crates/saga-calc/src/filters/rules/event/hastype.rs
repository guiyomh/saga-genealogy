//! Port of gramps/gen/filters/rules/event/_hastype.py: the events of a type.

use std::sync::{Arc, Mutex};

use saga_model::eventtype::EventType;
use saga_model::grampstype::GrampsType;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `rules.event.HasType`.
pub static CLASS: RuleClass = RuleClass {
    module: "event",
    class_name: "HasType",
    labels: &[Msg::tr("Event type:")],
    name: Msg::tr("Events with the particular type"),
    description: Msg::tr("Matches events with the particular type "),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make,
};

/// `HasType`.
#[derive(Debug)]
pub struct HasType {
    base: RuleBase,
    /// `event_type`: `None` until a rule with a type is prepared, and kept by a later `prepare` without one, as in Gramps.
    event_type: Mutex<Option<EventType>>,
}

/// `HasType(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasType {
        base: RuleBase::new(class, arg, use_regex, use_case),
        event_type: Mutex::new(None),
    })
}

impl Rule for HasType {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, _db: &dyn ReadDb) -> Result<(), Error> {
        let event_type = self.base.arg(0)?;
        if !event_type.is_empty() {
            *self.event_type.lock().unwrap_or_else(|e| e.into_inner()) =
                Some(EventType::from_xml_str(&event_type));
        }
        Ok(())
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let Obj::Event(event) = obj else {
            return Err(obj.no_attribute("type"));
        };
        Ok(self
            .event_type
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .is_some_and(|event_type| event.r#type.eq_type(event_type)))
    }
}
