//! Port of gramps/gen/lib/attribute.py
//!
//! Gramps `AttributeRoot` is a base class whose `type` is set by its subclasses (`Attribute`, `SrcAttribute`); here it is the trait [`AttributeRoot`], whose associated `Type` is that type, with the shared behaviour as default methods.

use serde_json::{Value, json};

use saga_i18n::glocale;

use crate::attrtype::AttributeType;
use crate::baseobj::{BaseObject, Equivalence, FromState, Handle, HandleRef, StateError, read};
use crate::citationbase::CitationBase;
use crate::grampstype::GrampsType;
use crate::notebase::NoteBase;
use crate::privacybase::PrivacyBase;
use crate::secondaryobj::SecondaryObject;

/// `AttributeRoot`: a key (the type) and value pair describing a property.
pub trait AttributeRoot: SecondaryObject + PrivacyBase + FromState + Clone {
    /// The class of the `type` attribute.
    type Type: GrampsType;

    /// The `type` attribute.
    fn attr_type(&self) -> &Self::Type;
    fn attr_type_mut(&mut self) -> &mut Self::Type;
    /// The `value` attribute.
    fn value(&self) -> &String;
    fn value_mut(&mut self) -> &mut String;

    /// `set_type`. Gramps `GrampsType.set` takes a code, a string, a pair or another type; build the type with the matching constructor (`from_value`, `from_string`…).
    fn set_type(&mut self, val: Self::Type) {
        *self.attr_type_mut() = val;
    }

    fn get_type(&self) -> &Self::Type {
        self.attr_type()
    }

    fn set_value(&mut self, val: String) {
        *self.value_mut() = val;
    }

    fn get_value(&self) -> &String {
        self.value()
    }

    /// `AttributeRoot.is_equivalent`: different when the type or the value differ.
    fn attribute_is_equivalent(&self, other: &Self) -> Equivalence {
        if !self.attr_type().eq_type(other.attr_type()) || self.value() != other.value() {
            return Equivalence::Different;
        }
        if self.is_equal(other) {
            return Equivalence::Identical;
        }
        Equivalence::Equal
    }
}

/// A Gramps type from its serialized pair.
pub(crate) fn type_from_tuple<T: GrampsType>(data: &Value, what: &str) -> Result<T, StateError> {
    let items = read::tuple(data, 2, what)?;
    let value = i32::try_from(read::int(&items[0], what)?)
        .map_err(|_| StateError(format!("{what}: type code out of range")))?;
    let string = read::string(&items[1], what)?;
    Ok(T::unserialize((value, &string)))
}

/// A Gramps type from its state.
pub(crate) fn type_from_state<T: GrampsType>(state: &Value, what: &str) -> Result<T, StateError> {
    T::from_object_state(state).ok_or_else(|| StateError(format!("{what}: bad type state {state}")))
}

/// A Gramps type as its serialized pair.
pub(crate) fn type_to_tuple<T: GrampsType>(value: &T) -> Value {
    let (code, string) = value.serialize();
    json!([code, string])
}

/// The schema of a list of handles, as Gramps writes it (`title` before or after `items`, as the class does).
pub(crate) fn handle_list_schema(title: &str, title_first: bool) -> Value {
    let title = glocale().gettext(title, "");
    if title_first {
        json!({"type": "array", "title": title, "items": {"type": "string", "maxLength": 50}})
    } else {
        json!({"type": "array", "items": {"type": "string", "maxLength": 50}, "title": title})
    }
}

/// `Attribute`: an attribute with citations and notes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Attribute {
    pub private: bool,
    pub r#type: AttributeType,
    pub value: String,
    pub citation_list: Vec<Handle>,
    pub note_list: Vec<Handle>,
}

impl Attribute {
    pub fn new() -> Self {
        Self::default()
    }
}

impl std::fmt::Display for Attribute {
    /// `__str__`: the value.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.value)
    }
}

impl PrivacyBase for Attribute {
    fn private(&self) -> bool {
        self.private
    }
    fn private_mut(&mut self) -> &mut bool {
        &mut self.private
    }
}

impl CitationBase for Attribute {
    fn citation_list(&self) -> &Vec<Handle> {
        &self.citation_list
    }
    fn citation_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.citation_list
    }
}

impl NoteBase for Attribute {
    fn note_list(&self) -> &Vec<Handle> {
        &self.note_list
    }
    fn note_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.note_list
    }
}

impl BaseObject for Attribute {
    fn class_name(&self) -> &'static str {
        Self::CLASS_NAME
    }

    fn serialize(&self) -> Value {
        json!([
            self.private,
            self.citation_list,
            self.note_list,
            type_to_tuple(&self.r#type),
            self.value,
        ])
    }

    fn get_object_state(&self) -> Value {
        json!({
            "private": self.private,
            "type": GrampsType::get_object_state(&self.r#type),
            "value": self.value,
            "citation_list": self.citation_list,
            "note_list": self.note_list,
            "_class": Self::CLASS_NAME,
        })
    }

    fn get_text_data_list(&self) -> Vec<String> {
        vec![self.value.clone()]
    }

    fn get_referenced_handles(&self) -> Vec<HandleRef> {
        let mut ret = self.get_referenced_note_handles();
        ret.extend(self.get_referenced_citation_handles());
        ret
    }
}

impl FromState for Attribute {
    const CLASS_NAME: &'static str = "Attribute";

    fn unserialize(&mut self, data: &Value) -> Result<(), StateError> {
        let items = read::tuple(data, 5, Self::CLASS_NAME)?;
        self.private = read::bool(&items[0], "private")?;
        self.citation_list = read::handles(&items[1], "citation_list")?;
        self.note_list = read::handles(&items[2], "note_list")?;
        self.r#type = type_from_tuple(&items[3], "type")?;
        self.value = read::string(&items[4], "value")?;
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
        if let Some(v) = state.get("citation_list") {
            self.citation_list = read::handles(v, "citation_list")?;
        }
        if let Some(v) = state.get("note_list") {
            self.note_list = read::handles(v, "note_list")?;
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
                "citation_list": handle_list_schema("Citations", true),
                "note_list": handle_list_schema("Notes", false),
                "type": <AttributeType as GrampsType>::get_schema(),
                "value": {"type": "string", "title": tr.gettext("Value", "")},
            },
        })
    }
}

impl SecondaryObject for Attribute {
    fn is_equivalent(&self, other: &Self) -> Equivalence {
        self.attribute_is_equivalent(other)
    }

    /// `merge`. Lost: the type and value of the acquisition.
    fn merge(&mut self, acquisition: &Self) {
        self.merge_privacy(acquisition);
        self.merge_citation_list(acquisition);
        self.merge_note_list(acquisition);
    }
}

impl AttributeRoot for Attribute {
    type Type = AttributeType;

    fn attr_type(&self) -> &AttributeType {
        &self.r#type
    }
    fn attr_type_mut(&mut self) -> &mut AttributeType {
        &mut self.r#type
    }
    fn value(&self) -> &String {
        &self.value
    }
    fn value_mut(&mut self) -> &mut String {
        &mut self.value
    }
}
