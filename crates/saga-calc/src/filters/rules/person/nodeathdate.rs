//! Port of gramps/gen/filters/rules/person/_nodeathdate.py: the people without a known death date.

use std::sync::Arc;

use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::rules::person::make_person_rule;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `rules.person.NoDeathdate`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "NoDeathdate",
    labels: &[],
    name: Msg::tr("People without a known death date"),
    description: Msg::tr("Matches people without a known deathdate"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make,
};

/// `NoDeathdate(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    make_person_rule(class, arg, use_regex, use_case, apply, "death_ref_index")
}

/// `apply_to_one`: a reference and a `Date` are always true in Gramps, so only the index and the sort value count.
pub fn apply(_base: &RuleBase, db: &dyn ReadDb, person: &Person) -> Result<bool, Error> {
    let index = person.death_ref_index;
    let Some(event_ref) = usize::try_from(index)
        .ok()
        .and_then(|index| person.event_ref_list.get(index))
    else {
        return Ok(true);
    };
    let event = db.get_event_from_handle(event_ref.r#ref.as_deref().unwrap_or_default())?;
    Ok(event.date.sortval == 0)
}
