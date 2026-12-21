//! Port of gramps/gen/filters/rules/person/_hasevent.py: the people with a personal event of a type, a date, a place, a description and participants, in a primary role or any role.

use std::sync::Arc;

use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::person::person_of;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};
use saga_model::eventroletype::EventRoleType;
use saga_model::grampstype::GrampsType;

use crate::filters::rules::{haseventbase, py_int};

/// `rules.person.HasEvent`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "HasEvent",
    labels: &[
        Msg::tr("Personal event:"),
        Msg::tr("Date:"),
        Msg::tr("Place:"),
        Msg::tr("Description:"),
        Msg::tr("Main Participants:"),
        Msg::tr("Primary Role:"),
    ],
    name: Msg::tr("People with the personal <event>"),
    description: Msg::tr("Matches people with a personal event of a particular value"),
    category: Msg::tr("Event filters"),
    allow_regex: true,
    namespace: None,
    make,
};

/// `HasEvent`: `HasEventBase` applied to the events of the person.
///
/// Gramps calls `HasEventBase.apply_to_one` on the same rule; here the `HasEventBase` is a rule of its own, made with the same class and given the arguments of this one each time it is prepared, so it compiles the same expressions.
#[derive(Debug)]
pub struct HasEvent {
    base: RuleBase,
    event_rule: Arc<dyn Rule>,
}

/// `HasEvent(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasEvent {
        event_rule: haseventbase::make(class, arg.clone(), use_regex, use_case),
        base: RuleBase::new(class, arg, use_regex, use_case),
    })
}

impl Rule for HasEvent {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        self.event_rule.set_list(self.base.list());
        self.event_rule.requestprepare(db)
    }

    fn reset(&self) {
        self.event_rule.requestreset();
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let person: &Person = person_of(obj, "event_ref_list")?;
        for event_ref in &person.event_ref_list {
            if py_int(&self.base.arg(5)?)? != 0 && event_ref.role.value() != EventRoleType::PRIMARY
            {
                continue;
            }
            let event = db.get_event_from_handle(event_ref.r#ref.as_deref().unwrap_or_default())?;
            if self.event_rule.apply_to_one(db, &Obj::Event(event))? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
