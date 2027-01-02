//! Port of gramps/gen/lib/citation.py

use saga_date::Date;
use saga_i18n::glocale;
use serde_json::{Value, json};

use crate::attrbase::AttributeRootBase;
use crate::baseobj::{BaseObject, FromState, Handle, HandleRef, StateError, read};
use crate::citationbase::{CitationBase, IndirectCitationBase};
use crate::datebase::DateBase;
use crate::locationbase::state_map;
use crate::mediabase::MediaBase;
use crate::mediaref::MediaRef;
use crate::notebase::NoteBase;
use crate::primaryobj::BasicPrimaryObject;
use crate::privacybase::PrivacyBase;
use crate::srcattribute::SrcAttribute;
use crate::tableobj::TableObject;
use crate::tagbase::TagBase;

/// `Citation`: the citation of a source, with the page and confidence of the cited data. Its fields are in the order of the Gramps instance dictionary (`PrimaryObject`, `MediaBase`, `NoteBase`, `DateBase`, then `Citation` and `SrcAttributeBase`), which `get_object_state` follows.
#[derive(Debug, Clone, PartialEq)]
pub struct Citation {
    pub handle: Option<Handle>,
    pub change: i64,
    pub private: bool,
    pub tag_list: Vec<Handle>,
    pub saga_id: Option<String>,
    pub media_list: Vec<MediaRef>,
    pub note_list: Vec<Handle>,
    pub date: Date,
    pub source_handle: Option<Handle>,
    pub page: String,
    pub confidence: i64,
    pub attribute_list: Vec<SrcAttribute>,
}

impl Default for Citation {
    fn default() -> Self {
        Self::new()
    }
}

/// The confidence levels, from the one a merge keeps first (very low) to the one it keeps last (normal).
const LEVEL_PRIORITY: [i64; 5] = [0, 4, 1, 3, 2];

impl Citation {
    pub const CONF_VERY_HIGH: i64 = 4;
    pub const CONF_HIGH: i64 = 3;
    pub const CONF_NORMAL: i64 = 2;
    pub const CONF_LOW: i64 = 1;
    pub const CONF_VERY_LOW: i64 = 0;

    pub fn new() -> Self {
        Self {
            handle: None,
            change: 0,
            private: false,
            tag_list: Vec::new(),
            saga_id: None,
            media_list: Vec::new(),
            note_list: Vec::new(),
            date: Date::new(),
            source_handle: None,
            page: String::new(),
            confidence: Self::CONF_NORMAL,
            attribute_list: Vec::new(),
        }
    }

    /// `serialize(no_text_date)`: the tuple, with the date's text left out when asked.
    pub fn serialize_with(&self, no_text_date: bool) -> Value {
        json!([
            self.handle,
            self.saga_id,
            self.serialize_date(no_text_date),
            self.page,
            self.confidence,
            self.source_handle,
            self.note_list,
            self.serialize_media_list(),
            self.serialize_attribute_list(),
            self.change,
            self.tag_list,
            self.private,
        ])
    }

    /// `merge`: privacy, notes, media, tags, attributes, and the confidence level that comes first in very low, very high, low, high, normal. The source of `acquisition` is lost: a citation refers to one source.
    ///
    /// Gramps raises `ValueError` when a level is outside 0–4; Saga then keeps its own level. See `port/notes.md`, M2.
    pub fn merge(&mut self, acquisition: &Citation) {
        self.merge_privacy(acquisition);
        self.merge_note_list(acquisition);
        self.merge_media_list(acquisition);
        self.merge_tag_list(acquisition);
        let rank = |level: i64| LEVEL_PRIORITY.iter().position(|l| *l == level);
        if let (Some(mine), Some(theirs)) = (rank(self.confidence), rank(acquisition.confidence)) {
            self.confidence = LEVEL_PRIORITY[mine.min(theirs)];
        }
        self.merge_attribute_list(acquisition);
    }

    pub fn set_confidence_level(&mut self, val: i64) {
        self.confidence = val;
    }

    pub fn get_confidence_level(&self) -> i64 {
        self.confidence
    }

    pub fn set_page(&mut self, page: String) {
        self.page = page;
    }

    pub fn get_page(&self) -> &String {
        &self.page
    }

    /// `set_reference_handle`: the source.
    pub fn set_reference_handle(&mut self, val: Option<Handle>) {
        self.source_handle = val;
    }

    /// `get_reference_handle`: the source.
    pub fn get_reference_handle(&self) -> Option<&Handle> {
        self.source_handle.as_ref()
    }
}

impl BaseObject for Citation {
    fn class_name(&self) -> &'static str {
        Self::CLASS_NAME
    }

    fn serialize(&self) -> Value {
        self.serialize_with(false)
    }

    fn get_object_state(&self) -> Value {
        json!({
            "handle": self.handle,
            "change": self.change,
            "private": self.private,
            "tag_list": self.tag_list,
            "saga_id": self.saga_id,
            "media_list": self.media_list_state(),
            "note_list": self.note_list,
            "date": self.date.get_object_state(),
            "source_handle": self.source_handle,
            "page": self.page,
            "confidence": self.confidence,
            "attribute_list": self.attribute_list_state(),
            "_class": Self::CLASS_NAME,
        })
    }

    /// The page and the Gramps ID; a missing ID (Gramps `None`) is "".
    fn get_text_data_list(&self) -> Vec<String> {
        vec![self.page.clone(), self.saga_id.clone().unwrap_or_default()]
    }

    fn get_text_data_child_list(&self) -> Vec<&dyn BaseObject> {
        let mut list: Vec<&dyn BaseObject> = Vec::new();
        list.extend(self.media_list.iter().map(|m| m as &dyn BaseObject));
        list.extend(self.attribute_list.iter().map(|a| a as &dyn BaseObject));
        list
    }

    /// The notes, the tags, and the source when there is one.
    fn get_referenced_handles(&self) -> Vec<HandleRef> {
        let mut ret = self.get_referenced_note_handles();
        ret.extend(self.get_referenced_tag_handles());
        if let Some(handle) = self.source_handle.as_ref().filter(|h| !h.is_empty()) {
            ret.push(("Source".to_owned(), handle.clone()));
        }
        ret
    }

    fn get_handle_referents(&self) -> Vec<&dyn BaseObject> {
        self.media_list
            .iter()
            .map(|m| m as &dyn BaseObject)
            .collect()
    }
}

impl FromState for Citation {
    const CLASS_NAME: &'static str = "Citation";

    fn unserialize(&mut self, data: &Value) -> Result<(), StateError> {
        let items = read::tuple(data, 12, Self::CLASS_NAME)?;
        self.handle = read::opt_string(&items[0], "handle")?;
        self.saga_id = read::opt_string(&items[1], "saga_id")?;
        self.page = read::string(&items[3], "page")?;
        self.confidence = read::int(&items[4], "confidence")?;
        self.source_handle = read::opt_string(&items[5], "source_handle")?;
        self.change = read::int(&items[9], "change")?;
        self.private = read::bool(&items[11], "private")?;
        self.unserialize_date(&items[2])?;
        self.note_list = read::handles(&items[6], "note_list")?;
        self.unserialize_media_list(&items[7])?;
        self.tag_list = read::handles(&items[10], "tag_list")?;
        self.unserialize_attribute_list(&items[8])?;
        Ok(())
    }

    fn set_object_state(&mut self, state: &Value) -> Result<(), StateError> {
        let state = state_map(state, Self::CLASS_NAME)?;
        if let Some(v) = state.get("handle") {
            self.handle = read::opt_string(v, "handle")?;
        }
        if let Some(v) = state.get("change") {
            self.change = read::int(v, "change")?;
        }
        if let Some(v) = state.get("private") {
            self.private = read::bool(v, "private")?;
        }
        if let Some(v) = state.get("tag_list") {
            self.tag_list = read::handles(v, "tag_list")?;
        }
        if let Some(v) = state.get("saga_id") {
            self.saga_id = read::opt_string(v, "saga_id")?;
        }
        if let Some(v) = state.get("media_list") {
            self.media_list_from_state(v)?;
        }
        if let Some(v) = state.get("note_list") {
            self.note_list = read::handles(v, "note_list")?;
        }
        if let Some(v) = state.get("date") {
            let mut date = Date::new();
            date.set_object_state(v)?;
            self.date = date;
        }
        if let Some(v) = state.get("source_handle") {
            self.source_handle = read::opt_string(v, "source_handle")?;
        }
        if let Some(v) = state.get("page") {
            self.page = read::string(v, "page")?;
        }
        if let Some(v) = state.get("confidence") {
            self.confidence = read::int(v, "confidence")?;
        }
        if let Some(v) = state.get("attribute_list") {
            self.attribute_list_from_state(v)?;
        }
        Ok(())
    }

    fn get_schema() -> Value {
        let t = glocale();
        let tr = |msgid: &str| t.gettext(msgid, "");
        json!({
            "type": "object",
            "title": tr("Citation"),
            "properties": {
                "_class": {"enum": [Self::CLASS_NAME]},
                "handle": {
                    "type": "string",
                    "maxLength": 50,
                    "title": tr("Handle"),
                },
                "saga_id": {"type": "string", "title": tr("Gramps ID")},
                "date": Date::get_schema(),
                "page": {"type": "string", "title": tr("Page")},
                "confidence": {
                    "type": "integer",
                    "minimum": 0,
                    "maximum": 4,
                    "title": tr("Confidence"),
                },
                "source_handle": {
                    "type": "string",
                    "maxLength": 50,
                    "title": tr("Source"),
                },
                "note_list": {
                    "type": "array",
                    "items": {"type": "string", "maxLength": 50},
                    "title": tr("Notes"),
                },
                "media_list": {
                    "type": "array",
                    "items": MediaRef::get_schema(),
                    "title": tr("Media"),
                },
                "attribute_list": {
                    "type": "array",
                    "items": SrcAttribute::get_schema(),
                    "title": tr("Source Attributes"),
                },
                "change": {"type": "integer", "title": tr("Last changed")},
                "tag_list": {
                    "type": "array",
                    "items": {"type": "string", "maxLength": 50},
                    "title": tr("Tags"),
                },
                "private": {"type": "boolean", "title": tr("Private")},
            },
        })
    }
}

impl TableObject for Citation {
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

impl PrivacyBase for Citation {
    fn private(&self) -> bool {
        self.private
    }
    fn private_mut(&mut self) -> &mut bool {
        &mut self.private
    }
}

impl TagBase for Citation {
    fn tag_list(&self) -> &Vec<Handle> {
        &self.tag_list
    }
    fn tag_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.tag_list
    }
}

impl MediaBase for Citation {
    fn media_list(&self) -> &Vec<MediaRef> {
        &self.media_list
    }
    fn media_list_mut(&mut self) -> &mut Vec<MediaRef> {
        &mut self.media_list
    }
}

impl NoteBase for Citation {
    fn note_list(&self) -> &Vec<Handle> {
        &self.note_list
    }
    fn note_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.note_list
    }
    /// The media references.
    fn get_note_child_list(&self) -> Vec<&dyn NoteBase> {
        self.media_list.iter().map(|m| m as &dyn NoteBase).collect()
    }
    fn get_note_child_list_mut(&mut self) -> Vec<&mut dyn NoteBase> {
        self.media_list
            .iter_mut()
            .map(|m| m as &mut dyn NoteBase)
            .collect()
    }
}

impl DateBase for Citation {
    fn date(&self) -> &Date {
        &self.date
    }
    fn date_mut(&mut self) -> &mut Date {
        &mut self.date
    }
}

impl AttributeRootBase for Citation {
    type Attr = SrcAttribute;

    fn attribute_list(&self) -> &Vec<SrcAttribute> {
        &self.attribute_list
    }
    fn attribute_list_mut(&mut self) -> &mut Vec<SrcAttribute> {
        &mut self.attribute_list
    }
}

impl IndirectCitationBase for Citation {
    /// The media references.
    fn get_citation_child_list(&self) -> Vec<&dyn CitationBase> {
        self.media_list
            .iter()
            .map(|m| m as &dyn CitationBase)
            .collect()
    }
    fn get_citation_child_list_mut(&mut self) -> Vec<&mut dyn CitationBase> {
        self.media_list
            .iter_mut()
            .map(|m| m as &mut dyn CitationBase)
            .collect()
    }
}

impl BasicPrimaryObject for Citation {
    fn saga_id(&self) -> Option<&String> {
        self.saga_id.as_ref()
    }
    fn saga_id_mut(&mut self) -> &mut Option<String> {
        &mut self.saga_id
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

    /// `_has_handle_reference`: the notes and the source. (Media go to `MediaBase` before this is reached.)
    ///
    /// Gramps reads `ref.ref` on the items of `note_list`, which are handles, and raises `AttributeError` when the list is not empty; Saga looks for the handle in the list. See `port/notes.md`, M2.
    fn has_handle_reference_other(&self, classname: &str, handle: &str) -> bool {
        match classname {
            "Note" => self.note_list.iter().any(|h| h == handle),
            "Media" => self.has_media_reference(handle),
            "Source" => self.source_handle.as_deref() == Some(handle),
            _ => false,
        }
    }

    /// `_remove_handle_references`: the source, and the citations of the images, which Gramps leaves.
    fn remove_handle_references_other(&mut self, classname: &str, handle_list: &[Handle]) {
        if classname == "Citation" {
            self.remove_citation_references(handle_list);
        }
        if classname == "Source"
            && self
                .source_handle
                .as_ref()
                .is_some_and(|h| handle_list.contains(h))
        {
            self.source_handle = None;
        }
    }

    /// `_replace_handle_reference`: the source.
    fn replace_handle_reference_other(
        &mut self,
        classname: &str,
        old_handle: &str,
        new_handle: &str,
    ) {
        if classname == "Source" && self.source_handle.as_deref() == Some(old_handle) {
            self.source_handle = Some(new_handle.to_owned());
        }
    }
}
