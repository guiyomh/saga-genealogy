//! Port of gramps/gen/filters/rules/person/_hassoundexname.py: the people with a name that sounds like a name, by Soundex.

use std::sync::{Arc, Mutex};

use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::person::person_of;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};
use saga_model::grampstype::GrampsType;
use saga_model::name::Name;
use saga_model::nameorigintype::NameOriginType;
use saga_model::surname::Surname;
use saga_model::surnamebase::SurnameBase;

use crate::soundex::soundex;

/// `rules.person.HasSoundexName`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "HasSoundexName",
    labels: &[Msg::tr("Name:")],
    name: Msg::tr("Soundex match of People with the <name>"),
    description: Msg::tr(
        "Soundex Match of people with a specified name. First name, Surname, Call name, and Nickname are searched in primary and alternate names.",
    ),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make,
};

/// `HasSoundexName`.
#[derive(Debug)]
pub struct HasSoundexName {
    base: RuleBase,
    /// `self.soundex`, kept from a previous preparation when the argument is empty, as in Gramps.
    soundex: Mutex<Option<String>>,
}

/// `HasSoundexName(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasSoundexName {
        base: RuleBase::new(class, arg, use_regex, use_case),
        soundex: Mutex::new(None),
    })
}

impl Rule for HasSoundexName {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, _db: &dyn ReadDb) -> Result<(), Error> {
        let name = self.base.arg(0)?;
        if !name.is_empty() {
            *self.soundex.lock().unwrap_or_else(|e| e.into_inner()) = Some(soundex(&name));
        }
        Ok(())
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let person: &Person = person_of(obj, "primary_name")?;
        let Some(code) = self
            .soundex
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
        else {
            return Ok(false);
        };
        Ok(std::iter::once(&person.primary_name)
            .chain(&person.alternate_names)
            .any(|name| match_name(&code, name)))
    }
}

/// `_match_name`.
fn match_name(code: &str, name: &Name) -> bool {
    [
        name.first_name.clone(),
        name.get_surname(),
        name.call.clone(),
        name.nick.clone(),
        name.famnick.clone(),
    ]
    .iter()
    .any(|text| soundex(text) == code)
        || name
            .surname_list
            .iter()
            .any(|surname| match_surname(code, surname))
}

/// `_match_surname`.
fn match_surname(code: &str, surname: &Surname) -> bool {
    soundex(surname.get_surname()) == code
        || (surname.origintype.value() == NameOriginType::PATRONYMIC
            && soundex(&surname.surname) == code)
}
