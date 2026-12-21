//! Port of gramps/gen/filters/rules/_hasattributebase.py: the objects with an attribute of a type whose value contains a text or matches a regular expression.

use std::sync::{Arc, Mutex};

use saga_model::attrtype::AttributeType;
use saga_model::grampstype::GrampsType;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `HasAttributeBase`.
pub static CLASS: RuleClass = RuleClass {
    module: "",
    class_name: "HasAttributeBase",
    labels: &[Msg::plain("Attribute:"), Msg::plain("Value:")],
    name: Msg::plain("Objects with the <attribute>"),
    description: Msg::plain("Matches objects with the given attribute of a particular value"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: super::hasattributebase::make,
};

/// `HasAttributeBase`.
#[derive(Debug)]
pub struct HasAttributeBase {
    base: RuleBase,
    /// `attribute_type`: set by `prepare` when the type is given, kept otherwise.
    attribute_type: Mutex<Option<AttributeType>>,
}

/// `HasAttributeBase(arg, use_regex, use_case)`, and the classes built on it.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasAttributeBase {
        base: RuleBase::new(class, arg, use_regex, use_case),
        attribute_type: Mutex::new(None),
    })
}

impl Rule for HasAttributeBase {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, _db: &dyn ReadDb) -> Result<(), Error> {
        let text = self.base.arg(0)?;
        if !text.is_empty() {
            *self
                .attribute_type
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = Some(AttributeType::from_xml_str(&text));
        }
        Ok(())
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let Some(attribute_type) = self
            .attribute_type
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
        else {
            return Ok(false);
        };
        // (whether the type is the rule's, the value) of each attribute.
        let attributes: Vec<(bool, &str)> = match obj {
            Obj::Person(o) => o
                .attribute_list
                .iter()
                .map(|a| (a.r#type.eq_type(&attribute_type), a.value.as_str()))
                .collect(),
            Obj::Family(o) => o
                .attribute_list
                .iter()
                .map(|a| (a.r#type.eq_type(&attribute_type), a.value.as_str()))
                .collect(),
            Obj::Event(o) => o
                .attribute_list
                .iter()
                .map(|a| (a.r#type.eq_type(&attribute_type), a.value.as_str()))
                .collect(),
            Obj::Media(o) => o
                .attribute_list
                .iter()
                .map(|a| (a.r#type.eq_type(&attribute_type), a.value.as_str()))
                .collect(),
            Obj::Source(o) => o
                .attribute_list
                .iter()
                .map(|a| (a.r#type.eq_type(&attribute_type), a.value.as_str()))
                .collect(),
            Obj::Citation(o) => o
                .attribute_list
                .iter()
                .map(|a| (a.r#type.eq_type(&attribute_type), a.value.as_str()))
                .collect(),
            _ => return Err(obj.no_attribute("attribute_list")),
        };
        for (name_match, value) in attributes {
            if name_match && self.base.match_substring(1, value)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
