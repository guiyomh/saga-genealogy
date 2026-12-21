//! Port of gramps/gen/filters/rules/person/_personwithincompleteevent.py: the people with an event without a place.

use std::sync::Arc;

use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::rules::person::make_person_rule;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `rules.person.PersonWithIncompleteEvent`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "PersonWithIncompleteEvent",
    labels: &[],
    name: Msg::tr("People with incomplete events"),
    description: Msg::tr("Matches people with missing date or place in an event"),
    category: Msg::tr("Event filters"),
    allow_regex: false,
    namespace: None,
    make,
};

/// `PersonWithIncompleteEvent(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    make_person_rule(class, arg, use_regex, use_case, apply, "event_ref_list")
}

/// `apply_to_one`. A Gramps `Date` is always true, so an event without a date is not incomplete: only the place counts, as in Gramps.
pub fn apply(_base: &RuleBase, db: &dyn ReadDb, person: &Person) -> Result<bool, Error> {
    for event_ref in &person.event_ref_list {
        let event = db.get_event_from_handle(event_ref.r#ref.as_deref().unwrap_or_default())?;
        if event.place.is_empty() {
            return Ok(true);
        }
    }
    Ok(false)
}
