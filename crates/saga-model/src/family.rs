//! Port of gramps/gen/lib/family.py

use saga_i18n::glocale;
use serde_json::{Value, json};

use crate::attrbase::AttributeRootBase;
use crate::attribute::{Attribute, type_from_state, type_from_tuple, type_to_tuple};
use crate::baseobj::{BaseObject, FromState, Handle, HandleRef, StateError, read};
use crate::childref::ChildRef;
use crate::citationbase::CitationBase;
use crate::eventbase::EventBase;
use crate::eventref::EventRef;
use crate::familyreltype::FamilyRelType;
use crate::ldsord::LdsOrd;
use crate::ldsordbase::LdsOrdBase;
use crate::mediabase::MediaBase;
use crate::mediaref::MediaRef;
use crate::notebase::NoteBase;
use crate::primaryobj::BasicPrimaryObject;
use crate::privacybase::PrivacyBase;
use crate::reflist;
use crate::sagatype::SagaType;
use crate::tableobj::TableObject;
use crate::tagbase::TagBase;

/// `Family`: the relationship between two partners, and their children.
#[derive(Debug, Clone, PartialEq)]
pub struct Family {
    pub handle: Option<Handle>,
    pub change: i64,
    pub private: bool,
    pub tag_list: Vec<Handle>,
    pub saga_id: Option<String>,
    pub citation_list: Vec<Handle>,
    pub note_list: Vec<Handle>,
    pub media_list: Vec<MediaRef>,
    pub event_ref_list: Vec<EventRef>,
    pub attribute_list: Vec<Attribute>,
    pub lds_ord_list: Vec<LdsOrd>,
    pub father_handle: Option<Handle>,
    pub mother_handle: Option<Handle>,
    pub child_ref_list: Vec<ChildRef>,
    pub r#type: FamilyRelType,
    /// Set to 0 by `__init__` and kept in the object state, but neither serialized nor used by Gramps.
    pub complete: i64,
}

impl Default for Family {
    fn default() -> Self {
        Self::new()
    }
}

impl Family {
    /// `Family()`.
    pub fn new() -> Self {
        Self {
            handle: None,
            change: 0,
            private: false,
            tag_list: Vec::new(),
            saga_id: None,
            citation_list: Vec::new(),
            note_list: Vec::new(),
            media_list: Vec::new(),
            event_ref_list: Vec::new(),
            attribute_list: Vec::new(),
            lds_ord_list: Vec::new(),
            father_handle: None,
            mother_handle: None,
            child_ref_list: Vec::new(),
            r#type: FamilyRelType::new(),
            complete: 0,
        }
    }

    /// `merge`: an UNKNOWN relationship takes the acquisition's; then privacy, events, LDS ordinances, media, children, attributes, notes, citations and tags. Lost: the handle, ID, father and mother of the acquisition.
    pub fn merge(&mut self, acquisition: &Family) {
        if !self.r#type.eq_type(&acquisition.r#type) && self.r#type.eq_int(FamilyRelType::UNKNOWN) {
            self.set_relationship(FamilyRelType::from_type(acquisition.get_relationship()));
        }
        self.merge_privacy(acquisition);
        self.merge_event_ref_list(acquisition);
        self.merge_lds_ord_list(acquisition);
        self.merge_media_list(acquisition);
        self.merge_child_ref_list(acquisition);
        self.merge_attribute_list(acquisition);
        self.merge_note_list(acquisition);
        self.merge_citation_list(acquisition);
        self.merge_tag_list(acquisition);
    }

    /// `set_relationship`. Gramps `SagaType.set` takes a code, a string, a pair or another type; build the type with the matching constructor.
    pub fn set_relationship(&mut self, relationship_type: FamilyRelType) {
        self.r#type = relationship_type;
    }

    pub fn get_relationship(&self) -> &FamilyRelType {
        &self.r#type
    }

    pub fn set_father_handle(&mut self, person_handle: Option<Handle>) {
        self.father_handle = person_handle;
    }

    pub fn get_father_handle(&self) -> Option<&Handle> {
        self.father_handle.as_ref()
    }

    pub fn set_mother_handle(&mut self, person_handle: Option<Handle>) {
        self.mother_handle = person_handle;
    }

    pub fn get_mother_handle(&self) -> Option<&Handle> {
        self.mother_handle.as_ref()
    }

    /// `add_child_ref`. The `ValueError` of Gramps for an object that is not a `ChildRef` is the type of the argument here.
    pub fn add_child_ref(&mut self, child_ref: ChildRef) {
        self.child_ref_list.push(child_ref);
    }

    /// `remove_child_ref`: drops every reference to the same child.
    pub fn remove_child_ref(&mut self, child_ref: &ChildRef) {
        self.child_ref_list.retain(|r| r.r#ref != child_ref.r#ref);
    }

    /// `remove_child_handle`: drops every reference to the child.
    pub fn remove_child_handle(&mut self, child_handle: &str) {
        self.child_ref_list
            .retain(|r| r.r#ref.as_deref() != Some(child_handle));
    }

    pub fn get_child_ref_list(&self) -> &Vec<ChildRef> {
        &self.child_ref_list
    }

    pub fn set_child_ref_list(&mut self, child_ref_list: Vec<ChildRef>) {
        self.child_ref_list = child_ref_list;
    }

    /// `_merge_child_ref_list`.
    pub fn merge_child_ref_list(&mut self, acquisition: &Family) {
        reflist::merge_list(&mut self.child_ref_list, acquisition.get_child_ref_list());
    }

    /// `_merge_event_ref_list`.
    pub fn merge_event_ref_list(&mut self, acquisition: &Family) {
        reflist::merge_list(&mut self.event_ref_list, acquisition.get_event_ref_list());
    }

    /// Media references, attributes, LDS ordinances, child references and event references: the children of `get_citation_child_list`, `get_note_child_list` and `get_handle_referents`.
    fn referents(&self) -> Vec<&dyn BaseObject> {
        let mut list: Vec<&dyn BaseObject> = Vec::new();
        list.extend(self.media_list.iter().map(|o| o as &dyn BaseObject));
        list.extend(self.attribute_list.iter().map(|o| o as &dyn BaseObject));
        list.extend(self.lds_ord_list.iter().map(|o| o as &dyn BaseObject));
        list.extend(self.child_ref_list.iter().map(|o| o as &dyn BaseObject));
        list.extend(self.event_ref_list.iter().map(|o| o as &dyn BaseObject));
        list
    }
}

impl BaseObject for Family {
    fn class_name(&self) -> &'static str {
        Self::CLASS_NAME
    }

    fn serialize(&self) -> Value {
        json!([
            self.handle,
            self.saga_id,
            self.father_handle,
            self.mother_handle,
            self.child_ref_list
                .iter()
                .map(BaseObject::serialize)
                .collect::<Vec<_>>(),
            type_to_tuple(&self.r#type),
            self.serialize_event_ref_list(),
            self.serialize_media_list(),
            self.serialize_attribute_list(),
            self.serialize_lds_ord_list(),
            self.citation_list,
            self.note_list,
            self.change,
            self.tag_list,
            self.private,
        ])
    }

    /// The public attributes in `__init__` order, then `_class`.
    fn get_object_state(&self) -> Value {
        json!({
            "handle": self.handle,
            "change": self.change,
            "private": self.private,
            "tag_list": self.tag_list,
            "saga_id": self.saga_id,
            "citation_list": self.citation_list,
            "note_list": self.note_list,
            "media_list": self.media_list_state(),
            "event_ref_list": self.event_ref_list_state(),
            "attribute_list": self.attribute_list_state(),
            "lds_ord_list": self
                .lds_ord_list
                .iter()
                .map(BaseObject::get_object_state)
                .collect::<Vec<_>>(),
            "father_handle": self.father_handle,
            "mother_handle": self.mother_handle,
            "child_ref_list": self
                .child_ref_list
                .iter()
                .map(BaseObject::get_object_state)
                .collect::<Vec<_>>(),
            "type": SagaType::get_object_state(&self.r#type),
            "complete": self.complete,
            "_class": Self::CLASS_NAME,
        })
    }

    /// The Gramps ID; a missing ID (Gramps `None`) is "", as for `Note`.
    fn get_text_data_list(&self) -> Vec<String> {
        vec![self.saga_id.clone().unwrap_or_default()]
    }

    /// Media references, attributes and LDS ordinances (Gramps keeps the true ones, which they all are).
    fn get_text_data_child_list(&self) -> Vec<&dyn BaseObject> {
        let mut list: Vec<&dyn BaseObject> = Vec::new();
        list.extend(self.media_list.iter().map(|o| o as &dyn BaseObject));
        list.extend(self.attribute_list.iter().map(|o| o as &dyn BaseObject));
        list.extend(self.lds_ord_list.iter().map(|o| o as &dyn BaseObject));
        list
    }

    /// Notes, citations, the people (children, father, mother) when set, then tags.
    fn get_referenced_handles(&self) -> Vec<HandleRef> {
        let mut ret = self.get_referenced_note_handles();
        ret.extend(self.get_referenced_citation_handles());
        let people = self
            .child_ref_list
            .iter()
            .map(|r| r.r#ref.as_ref())
            .chain([self.father_handle.as_ref(), self.mother_handle.as_ref()]);
        ret.extend(
            people
                .flatten()
                .filter(|h| !h.is_empty())
                .map(|h| ("Person".to_owned(), h.clone())),
        );
        ret.extend(self.get_referenced_tag_handles());
        ret
    }

    fn get_handle_referents(&self) -> Vec<&dyn BaseObject> {
        self.referents()
    }
}

/// A list of objects in a state.
fn states_to_list<T: FromState>(value: &Value, what: &str) -> Result<Vec<T>, StateError> {
    read::array(value, what)?
        .iter()
        .map(|item| {
            let mut obj = T::default();
            obj.set_object_state(item)?;
            Ok(obj)
        })
        .collect()
}

impl FromState for Family {
    const CLASS_NAME: &'static str = "Family";

    fn unserialize(&mut self, data: &Value) -> Result<(), StateError> {
        let items = read::tuple(data, 15, Self::CLASS_NAME)?;
        self.handle = read::opt_string(&items[0], "Family handle")?;
        self.saga_id = read::opt_string(&items[1], "Family saga_id")?;
        self.father_handle = read::opt_string(&items[2], "Family father_handle")?;
        self.mother_handle = read::opt_string(&items[3], "Family mother_handle")?;
        let mut child_ref_list = Vec::new();
        for item in read::array(&items[4], "Family child_ref_list")? {
            let mut child_ref = ChildRef::default();
            child_ref.unserialize(item)?;
            child_ref_list.push(child_ref);
        }
        self.child_ref_list = child_ref_list;
        self.r#type = type_from_tuple(&items[5], "Family type")?;
        self.unserialize_event_ref_list(&items[6])?;
        self.unserialize_media_list(&items[7])?;
        self.unserialize_attribute_list(&items[8])?;
        self.unserialize_lds_ord_list(&items[9])?;
        self.citation_list = read::handles(&items[10], "Family citation_list")?;
        self.note_list = read::handles(&items[11], "Family note_list")?;
        self.change = read::int(&items[12], "Family change")?;
        self.tag_list = read::handles(&items[13], "Family tag_list")?;
        self.private = read::bool(&items[14], "Family private")?;
        Ok(())
    }

    /// `set_object_state`: the attributes present are set, the others keep their value.
    fn set_object_state(&mut self, state: &Value) -> Result<(), StateError> {
        if let Some(v) = state.get("handle") {
            self.handle = read::opt_string(v, "Family handle")?;
        }
        if let Some(v) = state.get("change") {
            self.change = read::int(v, "Family change")?;
        }
        if let Some(v) = state.get("private") {
            self.private = read::bool(v, "Family private")?;
        }
        if let Some(v) = state.get("tag_list") {
            self.tag_list = read::handles(v, "Family tag_list")?;
        }
        if let Some(v) = state.get("saga_id") {
            self.saga_id = read::opt_string(v, "Family saga_id")?;
        }
        if let Some(v) = state.get("citation_list") {
            self.citation_list = read::handles(v, "Family citation_list")?;
        }
        if let Some(v) = state.get("note_list") {
            self.note_list = read::handles(v, "Family note_list")?;
        }
        if let Some(v) = state.get("media_list") {
            self.media_list_from_state(v)?;
        }
        if let Some(v) = state.get("event_ref_list") {
            self.event_ref_list_from_state(v)?;
        }
        if let Some(v) = state.get("attribute_list") {
            self.attribute_list_from_state(v)?;
        }
        if let Some(v) = state.get("lds_ord_list") {
            self.lds_ord_list = states_to_list(v, "Family lds_ord_list")?;
        }
        if let Some(v) = state.get("father_handle") {
            self.father_handle = read::opt_string(v, "Family father_handle")?;
        }
        if let Some(v) = state.get("mother_handle") {
            self.mother_handle = read::opt_string(v, "Family mother_handle")?;
        }
        if let Some(v) = state.get("child_ref_list") {
            self.child_ref_list = states_to_list(v, "Family child_ref_list")?;
        }
        if let Some(v) = state.get("type") {
            self.r#type = type_from_state(v, "Family type")?;
        }
        if let Some(v) = state.get("complete") {
            self.complete = read::int(v, "Family complete")?;
        }
        Ok(())
    }

    fn get_schema() -> Value {
        let t = glocale();
        let tr = |msgid: &str| t.gettext(msgid, "");
        let handles = |title: &str| json!({"type": "array", "items": {"type": "string", "maxLength": 50}, "title": tr(title)});
        let objects = |items: Value, title: &str| json!({"type": "array", "items": items, "title": tr(title)});
        json!({
            "type": "object",
            "title": tr("Family"),
            "properties": {
                "_class": {"enum": [Self::CLASS_NAME]},
                "handle": {"type": "string", "maxLength": 50, "title": tr("Handle")},
                "saga_id": {"type": "string", "title": tr("Gramps ID")},
                "father_handle": {"type": ["string", "null"], "maxLength": 50, "title": tr("Father")},
                "mother_handle": {"type": ["string", "null"], "maxLength": 50, "title": tr("Mother")},
                "child_ref_list": objects(ChildRef::get_schema(), "Children"),
                "type": <FamilyRelType as SagaType>::get_schema(),
                "event_ref_list": objects(EventRef::get_schema(), "Events"),
                "media_list": objects(MediaRef::get_schema(), "Media"),
                "attribute_list": objects(Attribute::get_schema(), "Attributes"),
                "lds_ord_list": objects(LdsOrd::get_schema(), "LDS ordinances"),
                "citation_list": handles("Citations"),
                "note_list": handles("Notes"),
                "change": {"type": "integer", "title": tr("Last changed")},
                "tag_list": handles("Tags"),
                "private": {"type": "boolean", "title": tr("Private")},
            },
        })
    }
}

impl TableObject for Family {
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

impl PrivacyBase for Family {
    fn private(&self) -> bool {
        self.private
    }
    fn private_mut(&mut self) -> &mut bool {
        &mut self.private
    }
}

impl TagBase for Family {
    fn tag_list(&self) -> &Vec<Handle> {
        &self.tag_list
    }
    fn tag_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.tag_list
    }
}

impl CitationBase for Family {
    fn citation_list(&self) -> &Vec<Handle> {
        &self.citation_list
    }
    fn citation_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.citation_list
    }
    /// Media references, attributes, LDS ordinances, child references, event references.
    fn get_citation_child_list(&self) -> Vec<&dyn CitationBase> {
        let mut list: Vec<&dyn CitationBase> = Vec::new();
        list.extend(self.media_list.iter().map(|o| o as &dyn CitationBase));
        list.extend(self.attribute_list.iter().map(|o| o as &dyn CitationBase));
        list.extend(self.lds_ord_list.iter().map(|o| o as &dyn CitationBase));
        list.extend(self.child_ref_list.iter().map(|o| o as &dyn CitationBase));
        list.extend(self.event_ref_list.iter().map(|o| o as &dyn CitationBase));
        list
    }
    fn get_citation_child_list_mut(&mut self) -> Vec<&mut dyn CitationBase> {
        let mut list: Vec<&mut dyn CitationBase> = Vec::new();
        list.extend(
            self.media_list
                .iter_mut()
                .map(|o| o as &mut dyn CitationBase),
        );
        list.extend(
            self.attribute_list
                .iter_mut()
                .map(|o| o as &mut dyn CitationBase),
        );
        list.extend(
            self.lds_ord_list
                .iter_mut()
                .map(|o| o as &mut dyn CitationBase),
        );
        list.extend(
            self.child_ref_list
                .iter_mut()
                .map(|o| o as &mut dyn CitationBase),
        );
        list.extend(
            self.event_ref_list
                .iter_mut()
                .map(|o| o as &mut dyn CitationBase),
        );
        list
    }
}

impl NoteBase for Family {
    fn note_list(&self) -> &Vec<Handle> {
        &self.note_list
    }
    fn note_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.note_list
    }
    /// Media references, attributes, LDS ordinances, child references, event references.
    fn get_note_child_list(&self) -> Vec<&dyn NoteBase> {
        let mut list: Vec<&dyn NoteBase> = Vec::new();
        list.extend(self.media_list.iter().map(|o| o as &dyn NoteBase));
        list.extend(self.attribute_list.iter().map(|o| o as &dyn NoteBase));
        list.extend(self.lds_ord_list.iter().map(|o| o as &dyn NoteBase));
        list.extend(self.child_ref_list.iter().map(|o| o as &dyn NoteBase));
        list.extend(self.event_ref_list.iter().map(|o| o as &dyn NoteBase));
        list
    }
    fn get_note_child_list_mut(&mut self) -> Vec<&mut dyn NoteBase> {
        let mut list: Vec<&mut dyn NoteBase> = Vec::new();
        list.extend(self.media_list.iter_mut().map(|o| o as &mut dyn NoteBase));
        list.extend(
            self.attribute_list
                .iter_mut()
                .map(|o| o as &mut dyn NoteBase),
        );
        list.extend(self.lds_ord_list.iter_mut().map(|o| o as &mut dyn NoteBase));
        list.extend(
            self.child_ref_list
                .iter_mut()
                .map(|o| o as &mut dyn NoteBase),
        );
        list.extend(
            self.event_ref_list
                .iter_mut()
                .map(|o| o as &mut dyn NoteBase),
        );
        list
    }
}

impl MediaBase for Family {
    fn media_list(&self) -> &Vec<MediaRef> {
        &self.media_list
    }
    fn media_list_mut(&mut self) -> &mut Vec<MediaRef> {
        &mut self.media_list
    }
}

impl EventBase for Family {
    fn event_ref_list(&self) -> &Vec<EventRef> {
        &self.event_ref_list
    }
    fn event_ref_list_mut(&mut self) -> &mut Vec<EventRef> {
        &mut self.event_ref_list
    }
}

impl AttributeRootBase for Family {
    type Attr = Attribute;

    fn attribute_list(&self) -> &Vec<Attribute> {
        &self.attribute_list
    }
    fn attribute_list_mut(&mut self) -> &mut Vec<Attribute> {
        &mut self.attribute_list
    }
}

impl LdsOrdBase for Family {
    fn lds_ord_list(&self) -> &Vec<LdsOrd> {
        &self.lds_ord_list
    }
    fn lds_ord_list_mut(&mut self) -> &mut Vec<LdsOrd> {
        &mut self.lds_ord_list
    }
}

impl BasicPrimaryObject for Family {
    fn saga_id(&self) -> Option<&String> {
        self.saga_id.as_ref()
    }
    fn saga_id_mut(&mut self) -> &mut Option<String> {
        &mut self.saga_id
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

    /// `_has_handle_reference`: events, people (children, father, mother) and the places of the LDS ordinances.
    fn has_handle_reference_other(&self, classname: &str, handle: &str) -> bool {
        match classname {
            "Event" => self.has_event_reference(handle),
            "Person" => {
                self.child_ref_list
                    .iter()
                    .any(|r| r.r#ref.as_deref() == Some(handle))
                    || self.father_handle.as_deref() == Some(handle)
                    || self.mother_handle.as_deref() == Some(handle)
            }
            "Place" => self.lds_ord_list.iter().any(|o| o.place == handle),
            _ => false,
        }
    }

    /// `_remove_handle_references`. Gramps sets the place of an LDS ordinance to `None`; Saga to "", its value for no place. See `port/notes.md`, M2.
    fn remove_handle_references_other(&mut self, classname: &str, handle_list: &[Handle]) {
        match classname {
            "Event" => self.remove_event_references(handle_list),
            "Person" => {
                self.child_ref_list
                    .retain(|r| !r.r#ref.as_ref().is_some_and(|h| handle_list.contains(h)));
                if self
                    .father_handle
                    .as_ref()
                    .is_some_and(|h| handle_list.contains(h))
                {
                    self.father_handle = None;
                }
                if self
                    .mother_handle
                    .as_ref()
                    .is_some_and(|h| handle_list.contains(h))
                {
                    self.mother_handle = None;
                }
            }
            "Place" => {
                for lds_ord in &mut self.lds_ord_list {
                    if handle_list.contains(&lds_ord.place) {
                        lds_ord.place = String::new();
                    }
                }
            }
            // The family of the parents, in an LDS ordinance, which Gramps leaves.
            "Family" => {
                for lds_ord in &mut self.lds_ord_list {
                    if lds_ord
                        .famc
                        .as_ref()
                        .is_some_and(|h| handle_list.contains(h))
                    {
                        lds_ord.famc = None;
                    }
                }
            }
            _ => {}
        }
    }

    /// `_replace_handle_reference`. For people, the child references follow the loop of `replace_media_references`.
    fn replace_handle_reference_other(
        &mut self,
        classname: &str,
        old_handle: &str,
        new_handle: &str,
    ) {
        match classname {
            "Event" => self.replace_event_references(old_handle, new_handle),
            "Person" => {
                reflist::replace_references(&mut self.child_ref_list, old_handle, new_handle);
                if self.father_handle.as_deref() == Some(old_handle) {
                    self.father_handle = Some(new_handle.to_owned());
                }
                if self.mother_handle.as_deref() == Some(old_handle) {
                    self.mother_handle = Some(new_handle.to_owned());
                }
            }
            "Place" => {
                for lds_ord in &mut self.lds_ord_list {
                    if lds_ord.place == old_handle {
                        lds_ord.place = new_handle.to_owned();
                    }
                }
            }
            _ => {}
        }
    }
}
