//! Port of gramps/gen/lib/eventref.py

use serde_json::{Value, json};

use saga_i18n::glocale;

use crate::attrbase::AttributeRootBase;
use crate::attribute::{
    Attribute, handle_list_schema, type_from_state, type_from_tuple, type_to_tuple,
};
use crate::baseobj::{BaseObject, Equivalence, FromState, Handle, HandleRef, StateError, read};
use crate::citationbase::CitationBase;
use crate::eventroletype::EventRoleType;
use crate::grampstype::GrampsType;
use crate::notebase::NoteBase;
use crate::privacybase::PrivacyBase;
use crate::refbase::RefBase;
use crate::secondaryobj::SecondaryObject;

/// `EventRef`: a reference to an event, with the role of the referencing object in it.
///
/// Gramps keeps the role in the private `__role`, behind the `role` property; it is the public field `role` here.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EventRef {
    pub private: bool,
    pub citation_list: Vec<Handle>,
    pub note_list: Vec<Handle>,
    pub attribute_list: Vec<Attribute>,
    pub r#ref: Option<Handle>,
    pub role: EventRoleType,
}

impl EventRef {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_role(&self) -> &EventRoleType {
        &self.role
    }

    /// `set_role`. Gramps `GrampsType.set` takes a code, a string, a pair or another type; build the role with the matching constructor.
    pub fn set_role(&mut self, role: EventRoleType) {
        self.role = role;
    }
}

impl PrivacyBase for EventRef {
    fn private(&self) -> bool {
        self.private
    }
    fn private_mut(&mut self) -> &mut bool {
        &mut self.private
    }
}

impl CitationBase for EventRef {
    fn citation_list(&self) -> &Vec<Handle> {
        &self.citation_list
    }
    fn citation_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.citation_list
    }
    fn get_citation_child_list(&self) -> Vec<&dyn CitationBase> {
        self.attribute_list
            .iter()
            .map(|a| a as &dyn CitationBase)
            .collect()
    }
    fn get_citation_child_list_mut(&mut self) -> Vec<&mut dyn CitationBase> {
        self.attribute_list
            .iter_mut()
            .map(|a| a as &mut dyn CitationBase)
            .collect()
    }
}

impl NoteBase for EventRef {
    fn note_list(&self) -> &Vec<Handle> {
        &self.note_list
    }
    fn note_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.note_list
    }
    fn get_note_child_list(&self) -> Vec<&dyn NoteBase> {
        self.attribute_list
            .iter()
            .map(|a| a as &dyn NoteBase)
            .collect()
    }
    fn get_note_child_list_mut(&mut self) -> Vec<&mut dyn NoteBase> {
        self.attribute_list
            .iter_mut()
            .map(|a| a as &mut dyn NoteBase)
            .collect()
    }
}

impl RefBase for EventRef {
    fn reference(&self) -> Option<&Handle> {
        self.r#ref.as_ref()
    }
    fn reference_mut(&mut self) -> &mut Option<Handle> {
        &mut self.r#ref
    }
}

impl AttributeRootBase for EventRef {
    type Attr = Attribute;

    fn attribute_list(&self) -> &Vec<Attribute> {
        &self.attribute_list
    }
    fn attribute_list_mut(&mut self) -> &mut Vec<Attribute> {
        &mut self.attribute_list
    }
}

impl BaseObject for EventRef {
    fn class_name(&self) -> &'static str {
        Self::CLASS_NAME
    }

    fn serialize(&self) -> Value {
        json!([
            self.private,
            self.citation_list,
            self.note_list,
            self.serialize_attribute_list(),
            self.r#ref,
            type_to_tuple(&self.role),
        ])
    }

    /// `get_object_state`: the attributes of `__dict__` (the private role is left out), then `_class`, then `role`, added by `EventRef`.
    fn get_object_state(&self) -> Value {
        json!({
            "private": self.private,
            "citation_list": self.citation_list,
            "note_list": self.note_list,
            "attribute_list": self.attribute_list_state(),
            "ref": self.r#ref,
            "_class": Self::CLASS_NAME,
            "role": GrampsType::get_object_state(&self.role),
        })
    }

    /// `get_text_data_list`: the role's text (`role.string`).
    fn get_text_data_list(&self) -> Vec<String> {
        vec![self.role.string()]
    }

    fn get_text_data_child_list(&self) -> Vec<&dyn BaseObject> {
        self.attribute_list
            .iter()
            .map(|a| a as &dyn BaseObject)
            .collect()
    }

    fn get_referenced_handles(&self) -> Vec<HandleRef> {
        let mut ret = self.get_referenced_citation_handles();
        ret.extend(self.get_referenced_note_handles());
        if let Some(handle) = self.r#ref.as_ref().filter(|h| !h.is_empty()) {
            ret.push(("Event".to_owned(), handle.clone()));
        }
        ret
    }

    /// `get_handle_referents`: the citation children, the attributes.
    fn get_handle_referents(&self) -> Vec<&dyn BaseObject> {
        self.attribute_list
            .iter()
            .map(|a| a as &dyn BaseObject)
            .collect()
    }
}

impl FromState for EventRef {
    const CLASS_NAME: &'static str = "EventRef";

    fn unserialize(&mut self, data: &Value) -> Result<(), StateError> {
        let items = read::tuple(data, 6, Self::CLASS_NAME)?;
        self.private = read::bool(&items[0], "private")?;
        self.citation_list = read::handles(&items[1], "citation_list")?;
        self.note_list = read::handles(&items[2], "note_list")?;
        self.unserialize_attribute_list(&items[3])?;
        self.r#ref = read::opt_string(&items[4], "ref")?;
        self.role = type_from_tuple(&items[5], "role")?;
        Ok(())
    }

    /// `set_object_state`: Gramps pops `role` first, and fails (`KeyError`) without it.
    fn set_object_state(&mut self, state: &Value) -> Result<(), StateError> {
        let role = state
            .get("role")
            .ok_or_else(|| StateError("KeyError: 'role'".to_owned()))?;
        self.role = type_from_state(role, "role")?;
        if let Some(v) = state.get("private") {
            self.private = read::bool(v, "private")?;
        }
        if let Some(v) = state.get("citation_list") {
            self.citation_list = read::handles(v, "citation_list")?;
        }
        if let Some(v) = state.get("note_list") {
            self.note_list = read::handles(v, "note_list")?;
        }
        if let Some(v) = state.get("attribute_list") {
            self.attribute_list_from_state(v)?;
        }
        if let Some(v) = state.get("ref") {
            self.r#ref = read::opt_string(v, "ref")?;
        }
        Ok(())
    }

    fn get_schema() -> Value {
        let tr = glocale();
        json!({
            "type": "object",
            "title": tr.gettext("Event reference", ""),
            "properties": {
                "_class": {"enum": [Self::CLASS_NAME]},
                "private": {"type": "boolean", "title": tr.gettext("Private", "")},
                "citation_list": handle_list_schema("Citations", true),
                "note_list": handle_list_schema("Notes", false),
                "attribute_list": {
                    "type": "array",
                    "items": Attribute::get_schema(),
                    "title": tr.gettext("Attributes", ""),
                },
                "ref": {"type": "string", "maxLength": 50, "title": tr.gettext("Event", "")},
                "role": <EventRoleType as GrampsType>::get_schema(),
            },
        })
    }
}

impl SecondaryObject for EventRef {
    /// `is_equivalent`: different when the event or the role differ.
    fn is_equivalent(&self, other: &Self) -> Equivalence {
        if self.r#ref != other.r#ref || !self.role.eq_type(&other.role) {
            return Equivalence::Different;
        }
        if self.is_equal(other) {
            return Equivalence::Identical;
        }
        Equivalence::Equal
    }

    /// `merge`. Lost: the handle and role of the acquisition.
    fn merge(&mut self, acquisition: &Self) {
        self.merge_privacy(acquisition);
        self.merge_attribute_list(acquisition);
        self.merge_citation_list(acquisition);
        self.merge_note_list(acquisition);
    }
}
