//! Port of gramps/gen/filters/rules/person/_probablyalive.py: the people who may be alive on a date.

use std::sync::{Arc, Mutex};

use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::person::person_of;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};
use saga_date::date::Date;

use crate::alive::{AliveError, probably_alive};

/// `rules.person.ProbablyAlive`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "ProbablyAlive",
    labels: &[Msg::tr("On date:")],
    name: Msg::tr("People probably alive"),
    description: Msg::tr("Matches people without indications of death that are not too old"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make,
};

/// `ProbablyAlive`.
#[derive(Debug)]
pub struct ProbablyAlive {
    base: RuleBase,
    /// `self.current_date`.
    current_date: Mutex<Option<Date>>,
}

/// `ProbablyAlive(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(ProbablyAlive {
        base: RuleBase::new(class, arg, use_regex, use_case),
        current_date: Mutex::new(None),
    })
}

impl Rule for ProbablyAlive {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    /// Gramps ignores any error, a missing argument included: no date is today.
    fn prepare(&self, _db: &dyn ReadDb) -> Result<(), Error> {
        *self.current_date.lock().unwrap_or_else(|e| e.into_inner()) = self
            .base
            .arg(0)
            .ok()
            .map(|text| saga_date::datehandler::parse(&text));
        Ok(())
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let person: &Person = person_of(obj, "primary_name")?;
        let current_date = self
            .current_date
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        match probably_alive(person, db, current_date.as_ref(), 0, None, None, None) {
            Ok(alive) => Ok(alive.alive),
            Err(AliveError::Db(err)) => Err(err.into()),
            Err(AliveError::Loop(message)) => Err(Error::raise("DatabaseError", message)),
        }
    }
}
