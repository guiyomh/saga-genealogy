//! Port of gramps/gen/filters/rules/person/_hasnameorigintype.py: the people with a surname of an origin type.

use std::sync::{Arc, Mutex};

use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::person::person_of;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};
use saga_model::grampstype::GrampsType;
use saga_model::nameorigintype::NameOriginType;

/// `rules.person.HasNameOriginType`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "HasNameOriginType",
    labels: &[Msg::tr("Surname origin type:")],
    name: Msg::tr("People with the <Surname origin type>"),
    description: Msg::tr("Matches people with a surname origin"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make,
};

/// `HasNameOriginType`.
#[derive(Debug)]
pub struct HasNameOriginType {
    base: RuleBase,
    /// What `prepare` sets, kept from a previous preparation when the argument is empty, as in Gramps.
    wanted: Mutex<Option<NameOriginType>>,
}

/// `HasNameOriginType(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasNameOriginType {
        base: RuleBase::new(class, arg, use_regex, use_case),
        wanted: Mutex::new(None),
    })
}

impl Rule for HasNameOriginType {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, _db: &dyn ReadDb) -> Result<(), Error> {
        let value = self.base.arg(0)?;
        if !value.is_empty() {
            *self.wanted.lock().unwrap_or_else(|e| e.into_inner()) =
                Some(NameOriginType::from_xml_str(&value));
        }
        Ok(())
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let wanted = self
            .wanted
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let _ = db;
        let Some(wanted) = wanted else {
            return Ok(false);
        };
        let person: &Person = person_of(obj, "primary_name")?;
        Ok(std::iter::once(&person.primary_name)
            .chain(&person.alternate_names)
            .flat_map(|name| &name.surname_list)
            .any(|surname| surname.origintype.eq_type(&wanted)))
    }
}
