//! Port of gramps/gen/filters/rules/family/_hasevent.py: the families with an event of a type, a date, a place, a description and participants.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass, haseventbase};

/// `rules.family.HasEvent`.
pub static CLASS: RuleClass = RuleClass {
    module: "family",
    class_name: "HasEvent",
    labels: &[
        Msg::tr("Family event:"),
        Msg::tr("Date:"),
        Msg::tr("Place:"),
        Msg::tr("Description:"),
        Msg::tr("Main Participants"),
    ],
    name: Msg::tr("Families with the <event>"),
    description: Msg::tr("Matches families with an event of a particular value"),
    category: Msg::tr("Event filters"),
    allow_regex: true,
    namespace: None,
    make,
};

/// `HasEvent`: a `HasEventBase` applied to the events of the family.
#[derive(Debug)]
pub struct HasEvent {
    /// The `HasEventBase` part of the rule, which holds its arguments and what it prepares.
    event: Arc<dyn Rule>,
}

/// `HasEvent(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasEvent {
        event: haseventbase::make(class, arg, use_regex, use_case),
    })
}

impl Rule for HasEvent {
    fn base(&self) -> &RuleBase {
        self.event.base()
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        self.event.prepare(db)
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let Obj::Family(family) = obj else {
            return Err(obj.no_attribute("event_ref_list"));
        };
        for event_ref in &family.event_ref_list {
            let event = db.get_event_from_handle(event_ref.r#ref.as_deref().unwrap_or(""))?;
            if self.event.apply_to_one(db, &Obj::Event(event))? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
