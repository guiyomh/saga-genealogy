//! Port of gramps/gen/lib/srcattribute.py

use serde_json::{Value, json};

use saga_i18n::glocale;

use crate::attribute::{AttributeRoot, type_from_state, type_from_tuple, type_to_tuple};
use crate::baseobj::{BaseObject, Equivalence, FromState, StateError, read};
use crate::grampstype::GrampsType;
use crate::privacybase::PrivacyBase;
use crate::secondaryobj::SecondaryObject;
use crate::srcattrtype::SrcAttributeType;

/// `SrcAttribute`: an attribute of a source or a citation, without citations or notes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SrcAttribute {
    pub private: bool,
    pub r#type: SrcAttributeType,
    pub value: String,
}

impl SrcAttribute {
    pub fn new() -> Self {
        Self::default()
    }
}

impl std::fmt::Display for SrcAttribute {
    /// `__str__`: the value.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.value)
    }
}

impl PrivacyBase for SrcAttribute {
    fn private(&self) -> bool {
        self.private
    }
    fn private_mut(&mut self) -> &mut bool {
        &mut self.private
    }
}

impl BaseObject for SrcAttribute {
    fn class_name(&self) -> &'static str {
        Self::CLASS_NAME
    }

    /// `AttributeRoot.serialize`.
    fn serialize(&self) -> Value {
        json!([self.private, type_to_tuple(&self.r#type), self.value])
    }

    fn get_object_state(&self) -> Value {
        json!({
            "private": self.private,
            "type": GrampsType::get_object_state(&self.r#type),
            "value": self.value,
            "_class": Self::CLASS_NAME,
        })
    }

    fn get_text_data_list(&self) -> Vec<String> {
        vec![self.value.clone()]
    }
}

impl FromState for SrcAttribute {
    const CLASS_NAME: &'static str = "SrcAttribute";

    /// `AttributeRoot.unserialize`.
    fn unserialize(&mut self, data: &Value) -> Result<(), StateError> {
        let items = read::tuple(data, 3, Self::CLASS_NAME)?;
        self.private = read::bool(&items[0], "private")?;
        self.r#type = type_from_tuple(&items[1], "type")?;
        self.value = read::string(&items[2], "value")?;
        Ok(())
    }

    fn set_object_state(&mut self, state: &Value) -> Result<(), StateError> {
        if let Some(v) = state.get("private") {
            self.private = read::bool(v, "private")?;
        }
        if let Some(v) = state.get("type") {
            self.r#type = type_from_state(v, "type")?;
        }
        if let Some(v) = state.get("value") {
            self.value = read::string(v, "value")?;
        }
        Ok(())
    }

    fn get_schema() -> Value {
        let tr = glocale();
        json!({
            "type": "object",
            "title": tr.gettext("Attribute", ""),
            "properties": {
                "_class": {"enum": [Self::CLASS_NAME]},
                "private": {"type": "boolean", "title": tr.gettext("Private", "")},
                "type": <SrcAttributeType as GrampsType>::get_schema(),
                "value": {"type": "string", "title": tr.gettext("Value", "")},
            },
        })
    }
}

impl SecondaryObject for SrcAttribute {
    fn is_equivalent(&self, other: &Self) -> Equivalence {
        self.attribute_is_equivalent(other)
    }

    /// `AttributeRoot.merge`. Lost: the type and value of the acquisition.
    fn merge(&mut self, acquisition: &Self) {
        self.merge_privacy(acquisition);
    }
}

impl AttributeRoot for SrcAttribute {
    type Type = SrcAttributeType;

    fn attr_type(&self) -> &SrcAttributeType {
        &self.r#type
    }
    fn attr_type_mut(&mut self) -> &mut SrcAttributeType {
        &mut self.r#type
    }
    fn value(&self) -> &String {
        &self.value
    }
    fn value_mut(&mut self) -> &mut String {
        &mut self.value
    }
}
