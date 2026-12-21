//! Port of gramps/gen/lib/mediaref.py

use serde_json::{Value, json};

use saga_i18n::glocale;

use crate::attrbase::AttributeRootBase;
use crate::attribute::{Attribute, handle_list_schema};
use crate::baseobj::{BaseObject, Equivalence, FromState, Handle, HandleRef, StateError, read};
use crate::citationbase::CitationBase;
use crate::notebase::NoteBase;
use crate::privacybase::PrivacyBase;
use crate::refbase::RefBase;
use crate::secondaryobj::SecondaryObject;

/// The region of a media object a reference shows: the corners (x1, y1, x2, y2), in percent of the image. Gramps stores any value there (its tests use a string); Saga stores the four integers of the schema.
pub type Rect = [i32; 4];

/// `MediaRef`: a reference to a media object, with an optional region.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MediaRef {
    pub private: bool,
    pub citation_list: Vec<Handle>,
    pub note_list: Vec<Handle>,
    pub r#ref: Option<Handle>,
    pub attribute_list: Vec<Attribute>,
    pub rect: Option<Rect>,
}

impl MediaRef {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_rectangle(&mut self, coord: Option<Rect>) {
        self.rect = coord;
    }

    pub fn get_rectangle(&self) -> Option<Rect> {
        self.rect
    }
}

/// The region from a tuple or a state.
pub(crate) fn read_rect(value: &Value) -> Result<Option<Rect>, StateError> {
    if value.is_null() {
        return Ok(None);
    }
    let items = read::tuple(value, 4, "rect")?;
    let mut rect = [0; 4];
    for (slot, item) in rect.iter_mut().zip(items) {
        *slot = i32::try_from(read::int(item, "rect")?)
            .map_err(|_| StateError(format!("rect: {item} out of range")))?;
    }
    Ok(Some(rect))
}

impl PrivacyBase for MediaRef {
    fn private(&self) -> bool {
        self.private
    }
    fn private_mut(&mut self) -> &mut bool {
        &mut self.private
    }
}

impl CitationBase for MediaRef {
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

impl NoteBase for MediaRef {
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

impl RefBase for MediaRef {
    fn reference(&self) -> Option<&Handle> {
        self.r#ref.as_ref()
    }
    fn reference_mut(&mut self) -> &mut Option<Handle> {
        &mut self.r#ref
    }
}

impl AttributeRootBase for MediaRef {
    type Attr = Attribute;

    fn attribute_list(&self) -> &Vec<Attribute> {
        &self.attribute_list
    }
    fn attribute_list_mut(&mut self) -> &mut Vec<Attribute> {
        &mut self.attribute_list
    }
}

impl BaseObject for MediaRef {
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
            self.rect,
        ])
    }

    fn get_object_state(&self) -> Value {
        json!({
            "private": self.private,
            "citation_list": self.citation_list,
            "note_list": self.note_list,
            "ref": self.r#ref,
            "attribute_list": self.attribute_list_state(),
            "rect": self.rect,
            "_class": Self::CLASS_NAME,
        })
    }

    fn get_text_data_child_list(&self) -> Vec<&dyn BaseObject> {
        self.attribute_list
            .iter()
            .map(|a| a as &dyn BaseObject)
            .collect()
    }

    fn get_referenced_handles(&self) -> Vec<HandleRef> {
        let mut ret = self.get_referenced_note_handles();
        ret.extend(self.get_referenced_citation_handles());
        if let Some(handle) = self.r#ref.as_ref().filter(|h| !h.is_empty()) {
            ret.push(("Media".to_owned(), handle.clone()));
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

impl FromState for MediaRef {
    const CLASS_NAME: &'static str = "MediaRef";

    fn unserialize(&mut self, data: &Value) -> Result<(), StateError> {
        let items = read::tuple(data, 6, Self::CLASS_NAME)?;
        self.rect = read_rect(&items[5])?;
        self.private = read::bool(&items[0], "private")?;
        self.citation_list = read::handles(&items[1], "citation_list")?;
        self.note_list = read::handles(&items[2], "note_list")?;
        self.unserialize_attribute_list(&items[3])?;
        self.r#ref = read::opt_string(&items[4], "ref")?;
        Ok(())
    }

    /// `set_object_state`: Gramps reads `rect` first, and fails (`KeyError`) without it.
    fn set_object_state(&mut self, state: &Value) -> Result<(), StateError> {
        let rect = state
            .get("rect")
            .ok_or_else(|| StateError("KeyError: 'rect'".to_owned()))?;
        self.rect = read_rect(rect)?;
        if let Some(v) = state.get("private") {
            self.private = read::bool(v, "private")?;
        }
        if let Some(v) = state.get("citation_list") {
            self.citation_list = read::handles(v, "citation_list")?;
        }
        if let Some(v) = state.get("note_list") {
            self.note_list = read::handles(v, "note_list")?;
        }
        if let Some(v) = state.get("ref") {
            self.r#ref = read::opt_string(v, "ref")?;
        }
        if let Some(v) = state.get("attribute_list") {
            self.attribute_list_from_state(v)?;
        }
        Ok(())
    }

    fn get_schema() -> Value {
        let tr = glocale();
        json!({
            "type": "object",
            "title": tr.gettext("Media ref", ""),
            "properties": {
                "_class": {"enum": [Self::CLASS_NAME]},
                "private": {"type": "boolean", "title": tr.gettext("Private", "")},
                "citation_list": handle_list_schema("Citations", true),
                "note_list": handle_list_schema("Notes", true),
                "attribute_list": {
                    "type": "array",
                    "title": tr.gettext("Attributes", ""),
                    "items": Attribute::get_schema(),
                },
                "ref": {"type": "string", "title": tr.gettext("Handle", ""), "maxLength": 50},
                "rect": {
                    "oneOf": [
                        {"type": "null"},
                        {"type": "array", "items": {"type": "integer"}, "minItems": 4, "maxItems": 4},
                    ],
                    "title": tr.gettext("Region", ""),
                },
            },
        })
    }
}

impl SecondaryObject for MediaRef {
    /// `is_equivalent`: different when the media or the region differ.
    fn is_equivalent(&self, other: &Self) -> Equivalence {
        if self.r#ref != other.r#ref || self.rect != other.rect {
            return Equivalence::Different;
        }
        if self.is_equal(other) {
            return Equivalence::Identical;
        }
        Equivalence::Equal
    }

    /// `merge`. Lost: the handle and region of the acquisition.
    fn merge(&mut self, acquisition: &Self) {
        self.merge_privacy(acquisition);
        self.merge_attribute_list(acquisition);
        self.merge_citation_list(acquisition);
        self.merge_note_list(acquisition);
    }
}
