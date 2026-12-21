//! Port of gramps/gen/lib/event.py

use saga_date::Date;
use saga_i18n::glocale;
use serde_json::{Value, json};

use crate::attrbase::AttributeRootBase;
use crate::attribute::{Attribute, type_from_state, type_from_tuple, type_to_tuple};
use crate::baseobj::{BaseObject, FromState, Handle, HandleRef, StateError, read};
use crate::citationbase::CitationBase;
use crate::datebase::DateBase;
use crate::eventtype::EventType;
use crate::grampstype::GrampsType;
use crate::mediabase::MediaBase;
use crate::mediaref::MediaRef;
use crate::notebase::NoteBase;
use crate::placebase::PlaceBase;
use crate::primaryobj::BasicPrimaryObject;
use crate::privacybase::PrivacyBase;
use crate::tableobj::TableObject;
use crate::tagbase::TagBase;

/// `Event`: something that happened at some time and place, such as a birth, a death or a marriage.
///
/// Gramps keeps the description and the type in the private `__description` and `__type`, behind the `description` and `type` properties; they are the public fields `description` and `r#type` here. `Event(source)` is `clone`.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub handle: Option<Handle>,
    pub change: i64,
    pub private: bool,
    pub tag_list: Vec<Handle>,
    pub gramps_id: Option<String>,
    pub citation_list: Vec<Handle>,
    pub note_list: Vec<Handle>,
    pub media_list: Vec<MediaRef>,
    pub attribute_list: Vec<Attribute>,
    pub date: Date,
    pub place: Handle,
    pub description: String,
    pub r#type: EventType,
}

impl Default for Event {
    fn default() -> Self {
        Self::new()
    }
}

impl Event {
    /// `Event()`.
    pub fn new() -> Self {
        Self {
            handle: None,
            change: 0,
            private: false,
            tag_list: Vec::new(),
            gramps_id: None,
            citation_list: Vec::new(),
            note_list: Vec::new(),
            media_list: Vec::new(),
            attribute_list: Vec::new(),
            date: Date::new(),
            place: String::new(),
            description: String::new(),
            r#type: EventType::new(),
        }
    }

    /// `is_empty`: a custom type, an empty date, and no place or description.
    pub fn is_empty(&self) -> bool {
        self.r#type.eq_int(EventType::CUSTOM)
            && self.get_date_object().is_empty()
            && self.get_place_handle().is_empty()
            && self.description.is_empty()
    }

    /// `are_equal`: the same type, place, description, privacy, date (`Date.is_equal`) and citations, in order. `None` compares with a new event.
    pub fn are_equal(&self, other: Option<&Event>) -> bool {
        let empty;
        let other = match other {
            Some(other) => other,
            None => {
                empty = Event::new();
                &empty
            }
        };
        if !self.r#type.eq_type(&other.r#type)
            || ((!self.place.is_empty() || !other.place.is_empty()) && self.place != other.place)
            || self.description != other.description
            || self.private != other.private
            || !self.get_date_object().is_equal(other.get_date_object())
            || self.get_citation_list().len() != other.get_citation_list().len()
        {
            return false;
        }
        self.get_citation_list() == other.get_citation_list()
    }

    /// `merge`: privacy, attributes, notes, citations, media and tags. Lost: the handle, ID, type, date, place and description of the acquisition.
    pub fn merge(&mut self, acquisition: &Event) {
        self.merge_privacy(acquisition);
        self.merge_attribute_list(acquisition);
        self.merge_note_list(acquisition);
        self.merge_citation_list(acquisition);
        self.merge_media_list(acquisition);
        self.merge_tag_list(acquisition);
    }

    /// `set_type`. Gramps `GrampsType.set` takes a code, a string, a pair or another type; build the type with the matching constructor.
    pub fn set_type(&mut self, the_type: EventType) {
        self.r#type = the_type;
    }

    pub fn get_type(&self) -> &EventType {
        &self.r#type
    }

    pub fn set_description(&mut self, description: impl Into<String>) {
        self.description = description.into();
    }

    pub fn get_description(&self) -> &str {
        &self.description
    }

    /// `Event.serialize(no_text_date)`; `BaseObject::serialize` is `no_text_date=False`.
    pub fn serialize_event(&self, no_text_date: bool) -> Value {
        json!([
            self.handle,
            self.gramps_id,
            type_to_tuple(&self.r#type),
            self.serialize_date(no_text_date),
            self.description,
            self.place,
            self.citation_list,
            self.note_list,
            self.serialize_media_list(),
            self.serialize_attribute_list(),
            self.change,
            self.tag_list,
            self.private,
        ])
    }

    /// The media references and attributes: the children that `get_text_data_child_list`, `get_citation_child_list`, `get_note_child_list` and `get_handle_referents` return.
    fn children(&self) -> Vec<&dyn BaseObject> {
        let mut list: Vec<&dyn BaseObject> = Vec::new();
        list.extend(self.media_list.iter().map(|m| m as &dyn BaseObject));
        list.extend(self.attribute_list.iter().map(|a| a as &dyn BaseObject));
        list
    }
}

impl BaseObject for Event {
    fn class_name(&self) -> &'static str {
        Self::CLASS_NAME
    }

    fn serialize(&self) -> Value {
        self.serialize_event(false)
    }

    /// The public attributes in `__init__` order, `_class`, then `type` and `description`, which `Event.get_object_state` adds.
    fn get_object_state(&self) -> Value {
        json!({
            "handle": self.handle,
            "change": self.change,
            "private": self.private,
            "tag_list": self.tag_list,
            "gramps_id": self.gramps_id,
            "citation_list": self.citation_list,
            "note_list": self.note_list,
            "media_list": self.media_list_state(),
            "attribute_list": self.attribute_list_state(),
            "date": self.date.get_object_state(),
            "place": self.place,
            "_class": Self::CLASS_NAME,
            "type": GrampsType::get_object_state(&self.r#type),
            "description": self.description,
        })
    }

    /// The description, the type's text and the Gramps ID; a missing ID (Gramps `None`) is "", as for `Note`.
    fn get_text_data_list(&self) -> Vec<String> {
        vec![
            self.description.clone(),
            self.r#type.string(),
            self.gramps_id.clone().unwrap_or_default(),
        ]
    }

    fn get_text_data_child_list(&self) -> Vec<&dyn BaseObject> {
        self.children()
    }

    /// Notes, citations, tags, then the place.
    fn get_referenced_handles(&self) -> Vec<HandleRef> {
        let mut ret = self.get_referenced_note_handles();
        ret.extend(self.get_referenced_citation_handles());
        ret.extend(self.get_referenced_tag_handles());
        if !self.place.is_empty() {
            ret.push(("Place".to_owned(), self.place.clone()));
        }
        ret
    }

    /// `get_handle_referents`: the citation children.
    fn get_handle_referents(&self) -> Vec<&dyn BaseObject> {
        self.children()
    }
}

impl FromState for Event {
    const CLASS_NAME: &'static str = "Event";

    fn unserialize(&mut self, data: &Value) -> Result<(), StateError> {
        let items = read::tuple(data, 13, Self::CLASS_NAME)?;
        self.handle = read::opt_string(&items[0], "Event handle")?;
        self.gramps_id = read::opt_string(&items[1], "Event gramps_id")?;
        self.r#type = type_from_tuple(&items[2], "Event type")?;
        self.unserialize_date(&items[3])?;
        self.description = read::string(&items[4], "Event description")?;
        self.place = read::string(&items[5], "Event place")?;
        self.citation_list = read::handles(&items[6], "Event citation_list")?;
        self.note_list = read::handles(&items[7], "Event note_list")?;
        self.unserialize_media_list(&items[8])?;
        self.unserialize_attribute_list(&items[9])?;
        self.change = read::int(&items[10], "Event change")?;
        self.tag_list = read::handles(&items[11], "Event tag_list")?;
        self.private = read::bool(&items[12], "Event private")?;
        Ok(())
    }

    /// `set_object_state`: Gramps pops `type` and `description` first, and fails (`KeyError`) without them; the other attributes present are set.
    fn set_object_state(&mut self, state: &Value) -> Result<(), StateError> {
        let the_type = state
            .get("type")
            .ok_or_else(|| StateError("KeyError: 'type'".to_owned()))?;
        let description = state
            .get("description")
            .ok_or_else(|| StateError("KeyError: 'description'".to_owned()))?;
        self.r#type = type_from_state(the_type, "Event type")?;
        self.description = read::string(description, "Event description")?;
        if let Some(v) = state.get("handle") {
            self.handle = read::opt_string(v, "Event handle")?;
        }
        if let Some(v) = state.get("change") {
            self.change = read::int(v, "Event change")?;
        }
        if let Some(v) = state.get("private") {
            self.private = read::bool(v, "Event private")?;
        }
        if let Some(v) = state.get("tag_list") {
            self.tag_list = read::handles(v, "Event tag_list")?;
        }
        if let Some(v) = state.get("gramps_id") {
            self.gramps_id = read::opt_string(v, "Event gramps_id")?;
        }
        if let Some(v) = state.get("citation_list") {
            self.citation_list = read::handles(v, "Event citation_list")?;
        }
        if let Some(v) = state.get("note_list") {
            self.note_list = read::handles(v, "Event note_list")?;
        }
        if let Some(v) = state.get("media_list") {
            self.media_list_from_state(v)?;
        }
        if let Some(v) = state.get("attribute_list") {
            self.attribute_list_from_state(v)?;
        }
        if let Some(v) = state.get("date") {
            let mut date = Date::new();
            date.set_object_state(v)?;
            self.date = date;
        }
        if let Some(v) = state.get("place") {
            self.place = read::string(v, "Event place")?;
        }
        Ok(())
    }

    fn get_schema() -> Value {
        let t = glocale();
        let tr = |msgid: &str| t.gettext(msgid, "");
        let handles = |title: &str| json!({"type": "array", "items": {"type": "string", "maxLength": 50}, "title": tr(title)});
        json!({
            "type": "object",
            "title": tr("Event"),
            "properties": {
                "_class": {"enum": [Self::CLASS_NAME]},
                "handle": {"type": "string", "maxLength": 50, "title": tr("Handle")},
                "gramps_id": {"type": "string", "title": tr("Gramps ID")},
                "type": <EventType as GrampsType>::get_schema(),
                "date": Date::get_schema(),
                "description": {"type": "string", "title": tr("Description")},
                "place": {"type": ["string", "null"], "maxLength": 50, "title": tr("Place")},
                "citation_list": handles("Citations"),
                "note_list": handles("Notes"),
                "media_list": {"type": "array", "items": MediaRef::get_schema(), "title": tr("Media")},
                "attribute_list": {
                    "type": "array",
                    "items": Attribute::get_schema(),
                    "title": tr("Attributes"),
                },
                "change": {"type": "integer", "title": tr("Last changed")},
                "tag_list": handles("Tags"),
                "private": {"type": "boolean", "title": tr("Private")},
            },
        })
    }
}

impl TableObject for Event {
    fn handle(&self) -> Option<&Handle> {
        self.handle.as_ref()
    }
    fn handle_mut(&mut self) -> &mut Option<Handle> {
        &mut self.handle
    }
    fn change(&self) -> i64 {
        self.change
    }
    fn change_mut(&mut self) -> &mut i64 {
        &mut self.change
    }
}

impl PrivacyBase for Event {
    fn private(&self) -> bool {
        self.private
    }
    fn private_mut(&mut self) -> &mut bool {
        &mut self.private
    }
}

impl TagBase for Event {
    fn tag_list(&self) -> &Vec<Handle> {
        &self.tag_list
    }
    fn tag_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.tag_list
    }
}

impl CitationBase for Event {
    fn citation_list(&self) -> &Vec<Handle> {
        &self.citation_list
    }
    fn citation_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.citation_list
    }
    /// The media references, then the attributes.
    fn get_citation_child_list(&self) -> Vec<&dyn CitationBase> {
        let mut list: Vec<&dyn CitationBase> = Vec::new();
        list.extend(self.media_list.iter().map(|m| m as &dyn CitationBase));
        list.extend(self.attribute_list.iter().map(|a| a as &dyn CitationBase));
        list
    }
    fn get_citation_child_list_mut(&mut self) -> Vec<&mut dyn CitationBase> {
        let mut list: Vec<&mut dyn CitationBase> = Vec::new();
        list.extend(
            self.media_list
                .iter_mut()
                .map(|m| m as &mut dyn CitationBase),
        );
        list.extend(
            self.attribute_list
                .iter_mut()
                .map(|a| a as &mut dyn CitationBase),
        );
        list
    }
}

impl NoteBase for Event {
    fn note_list(&self) -> &Vec<Handle> {
        &self.note_list
    }
    fn note_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.note_list
    }
    /// The media references, then the attributes.
    fn get_note_child_list(&self) -> Vec<&dyn NoteBase> {
        let mut list: Vec<&dyn NoteBase> = Vec::new();
        list.extend(self.media_list.iter().map(|m| m as &dyn NoteBase));
        list.extend(self.attribute_list.iter().map(|a| a as &dyn NoteBase));
        list
    }
    fn get_note_child_list_mut(&mut self) -> Vec<&mut dyn NoteBase> {
        let mut list: Vec<&mut dyn NoteBase> = Vec::new();
        list.extend(self.media_list.iter_mut().map(|m| m as &mut dyn NoteBase));
        list.extend(
            self.attribute_list
                .iter_mut()
                .map(|a| a as &mut dyn NoteBase),
        );
        list
    }
}

impl MediaBase for Event {
    fn media_list(&self) -> &Vec<MediaRef> {
        &self.media_list
    }
    fn media_list_mut(&mut self) -> &mut Vec<MediaRef> {
        &mut self.media_list
    }
}

impl AttributeRootBase for Event {
    type Attr = Attribute;

    fn attribute_list(&self) -> &Vec<Attribute> {
        &self.attribute_list
    }
    fn attribute_list_mut(&mut self) -> &mut Vec<Attribute> {
        &mut self.attribute_list
    }
}

impl DateBase for Event {
    fn date(&self) -> &Date {
        &self.date
    }
    fn date_mut(&mut self) -> &mut Date {
        &mut self.date
    }
}

impl PlaceBase for Event {
    fn place(&self) -> &Handle {
        &self.place
    }
    fn place_mut(&mut self) -> &mut Handle {
        &mut self.place
    }
}

impl BasicPrimaryObject for Event {
    fn gramps_id(&self) -> Option<&String> {
        self.gramps_id.as_ref()
    }
    fn gramps_id_mut(&mut self) -> &mut Option<String> {
        &mut self.gramps_id
    }

    fn as_citation_base(&self) -> Option<&dyn CitationBase> {
        Some(self)
    }
    fn as_citation_base_mut(&mut self) -> Option<&mut dyn CitationBase> {
        Some(self)
    }
    fn as_media_base(&self) -> Option<&dyn MediaBase> {
        Some(self)
    }
    fn as_media_base_mut(&mut self) -> Option<&mut dyn MediaBase> {
        Some(self)
    }
    fn as_note_base_mut(&mut self) -> Option<&mut dyn NoteBase> {
        Some(self)
    }

    /// `_has_handle_reference`: the place.
    fn has_handle_reference_other(&self, classname: &str, handle: &str) -> bool {
        classname == "Place" && self.place == handle
    }

    /// `_remove_handle_references`: the place becomes "".
    fn remove_handle_references_other(&mut self, classname: &str, handle_list: &[Handle]) {
        if classname == "Place" && handle_list.contains(&self.place) {
            self.place = String::new();
        }
    }

    /// `_replace_handle_reference`: the place.
    fn replace_handle_reference_other(
        &mut self,
        classname: &str,
        old_handle: &str,
        new_handle: &str,
    ) {
        if classname == "Place" && self.place == old_handle {
            self.place = new_handle.to_owned();
        }
    }
}
