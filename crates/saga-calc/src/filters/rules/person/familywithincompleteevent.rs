//! Port of gramps/gen/filters/rules/person/_familywithincompleteevent.py: the people with a family event without a place.

use std::sync::Arc;

use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::rules::person::make_person_rule;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `rules.person.FamilyWithIncompleteEvent`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "FamilyWithIncompleteEvent",
    labels: &[],
    name: Msg::tr("Families with incomplete events"),
    description: Msg::tr("Matches people with missing date or place in an event of the family"),
    category: Msg::tr("Event filters"),
    allow_regex: false,
    namespace: None,
    make,
};

/// `FamilyWithIncompleteEvent(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    make_person_rule(class, arg, use_regex, use_case, apply, "family_list")
}

/// `apply_to_one`. A Gramps `Date` is always true, so an event without a date is not incomplete: only the place counts, as in Gramps.
pub fn apply(_base: &RuleBase, db: &dyn ReadDb, person: &Person) -> Result<bool, Error> {
    for family_handle in &person.family_list {
        let family = db.get_family_from_handle(family_handle)?;
        for event_ref in &family.event_ref_list {
            let event = db.get_event_from_handle(event_ref.r#ref.as_deref().unwrap_or_default())?;
            if event.place.is_empty() {
                return Ok(true);
            }
        }
    }
    Ok(false)
}
