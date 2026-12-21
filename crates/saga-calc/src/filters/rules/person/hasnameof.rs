//! Port of gramps/gen/filters/rules/person/_hasnameof.py: the people with a name matching parts.

use std::sync::Arc;

use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::rules::person::make_person_rule;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};
use saga_model::grampstype::GrampsType;
use saga_model::name::Name;
use saga_model::nameorigintype::NameOriginType;
use saga_model::surname::Surname;
use saga_model::surnamebase::SurnameBase;

/// `rules.person.HasNameOf`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "HasNameOf",
    labels: &[
        Msg::tr("Given name:"),
        Msg::tr("Full Family name:"),
        Msg::trc("Title:", "person"),
        Msg::tr("Suffix:"),
        Msg::tr("Call Name:"),
        Msg::tr("Nick Name:"),
        Msg::tr("Prefix:"),
        Msg::tr("Single Surname:"),
        Msg::tr("Connector"),
        Msg::tr("Patronymic:"),
        Msg::tr("Family Nick Name:"),
    ],
    name: Msg::tr("People with the <name>"),
    description: Msg::tr("Matches people with a specified (partial) name"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make,
};

/// `HasNameOf(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    make_person_rule(class, arg, use_regex, use_case, apply, "primary_name")
}

/// `apply_to_one`, which the family rules on the father, the mother and the children call.
pub fn apply(base: &RuleBase, _db: &dyn ReadDb, person: &Person) -> Result<bool, Error> {
    for name in std::iter::once(&person.primary_name).chain(&person.alternate_names) {
        if match_name(base, name)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether the argument is set and the text does not contain it: one test of `match_name`.
fn mismatch(base: &RuleBase, index: usize, text: &str) -> Result<bool, Error> {
    Ok(!base.arg(index)?.is_empty() && !base.match_substring(index, text)?)
}

/// `match_name`.
fn match_name(base: &RuleBase, name: &Name) -> Result<bool, Error> {
    if mismatch(base, 0, &name.first_name)?
        || mismatch(base, 1, &name.get_surname())?
        || mismatch(base, 2, &name.title)?
        || mismatch(base, 3, &name.suffix)?
        || mismatch(base, 4, &name.call)?
        || mismatch(base, 5, &name.nick)?
        || mismatch(base, 10, &name.famnick)?
    {
        return Ok(false);
    }
    for surn in &name.surname_list {
        if match_surname(base, surn)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `match_surname`.
fn match_surname(base: &RuleBase, surn: &Surname) -> Result<bool, Error> {
    if mismatch(base, 6, &surn.prefix)?
        || mismatch(base, 7, &surn.surname)?
        || mismatch(base, 8, &surn.connector)?
    {
        return Ok(false);
    }
    if surn.origintype.value() == NameOriginType::PATRONYMIC && mismatch(base, 9, &surn.surname)? {
        return Ok(false);
    }
    Ok(true)
}
