//! Port of gramps/gen/filters/rules/person/_nobirthdate.py: the people without a known birth date.

use std::sync::Arc;

use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::rules::person::make_person_rule;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `rules.person.NoBirthdate`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "NoBirthdate",
    labels: &[],
    name: Msg::tr("People without a known birth date"),
    description: Msg::tr("Matches people without a known birthdate"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make,
};

/// `NoBirthdate(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    make_person_rule(class, arg, use_regex, use_case, apply, "birth_ref_index")
}

/// `apply_to_one`: a reference and a `Date` are always true in Gramps, so only the index and the sort value count.
pub fn apply(_base: &RuleBase, db: &dyn ReadDb, person: &Person) -> Result<bool, Error> {
    let index = person.birth_ref_index;
    let Some(event_ref) = usize::try_from(index)
        .ok()
        .and_then(|index| person.event_ref_list.get(index))
    else {
        return Ok(true);
    };
    let event = db.get_event_from_handle(event_ref.r#ref.as_deref().unwrap_or_default())?;
    Ok(event.date.sortval == 0)
}
