//! Port of gramps/gen/filters/rules/person/_hasrelationship.py: the people with a number of relationships, a relationship type and a number of children.

use std::sync::{Arc, Mutex};

use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::person::person_of;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};
use saga_model::familyreltype::FamilyRelType;
use saga_model::grampstype::GrampsType;

use crate::filters::rules::py_int;

/// `rules.person.HasRelationship`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "HasRelationship",
    labels: &[
        Msg::tr("Number of relationships:"),
        Msg::tr("Relationship type:"),
        Msg::tr("Number of children:"),
    ],
    name: Msg::tr("People with the <relationships>"),
    description: Msg::tr("Matches people with a particular relationship"),
    category: Msg::tr("Family filters"),
    allow_regex: false,
    namespace: None,
    make,
};

/// `HasRelationship`.
#[derive(Debug)]
pub struct HasRelationship {
    base: RuleBase,
    /// What `prepare` sets, kept from a previous preparation when the argument is empty, as in Gramps.
    wanted: Mutex<Option<FamilyRelType>>,
}

/// `HasRelationship(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasRelationship {
        base: RuleBase::new(class, arg, use_regex, use_case),
        wanted: Mutex::new(None),
    })
}

impl Rule for HasRelationship {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, _db: &dyn ReadDb) -> Result<(), Error> {
        let value = self.base.arg(1)?;
        if !value.is_empty() {
            *self.wanted.lock().unwrap_or_else(|e| e.into_inner()) =
                Some(FamilyRelType::from_xml_str(&value));
        }
        Ok(())
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let wanted = self
            .wanted
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let person: &Person = person_of(obj, "family_list")?;
        let mut relationship_type = false;
        let mut total_children = 0;
        let number_relations = person.family_list.len();
        for handle in &person.family_list {
            let family = db.get_family_from_handle(handle)?;
            total_children += family.child_ref_list.len();
            if wanted
                .as_ref()
                .is_some_and(|wanted| wanted.eq_type(&family.r#type))
            {
                relationship_type = true;
            }
        }
        // Gramps reads each count with `int` in a `try` whose `except` is no match.
        let count_is = |index: usize, count: usize| -> Result<bool, Error> {
            let text = self.base.arg(index)?;
            Ok(text.is_empty() || py_int(&text).is_ok_and(|n| i64::try_from(count) == Ok(n)))
        };
        if !count_is(0, number_relations)? || !count_is(2, total_children)? {
            return Ok(false);
        }
        if !self.base.arg(1)?.is_empty() {
            return Ok(relationship_type);
        }
        Ok(true)
    }
}
