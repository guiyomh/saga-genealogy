//! Port of gramps/gen/lib/reporef.py

use serde_json::{Value, json};

use saga_i18n::glocale;

use crate::attribute::{handle_list_schema, type_from_state, type_from_tuple, type_to_tuple};
use crate::baseobj::{BaseObject, Equivalence, FromState, Handle, HandleRef, StateError, read};
use crate::grampstype::GrampsType;
use crate::notebase::NoteBase;
use crate::privacybase::PrivacyBase;
use crate::refbase::RefBase;
use crate::secondaryobj::SecondaryObject;
use crate::srcmediatype::SourceMediaType;

/// `RepoRef`: a reference from a source to a repository, with the call number and medium there.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RepoRef {
    pub private: bool,
    pub note_list: Vec<Handle>,
    pub r#ref: Option<Handle>,
    pub call_number: String,
    pub media_type: SourceMediaType,
}

impl RepoRef {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_call_number(&mut self, number: String) {
        self.call_number = number;
    }

    pub fn get_call_number(&self) -> &String {
        &self.call_number
    }

    pub fn get_media_type(&self) -> &SourceMediaType {
        &self.media_type
    }

    /// `set_media_type`. Gramps `GrampsType.set` takes a code, a string, a pair or another type; build the type with the matching constructor.
    pub fn set_media_type(&mut self, media_type: SourceMediaType) {
        self.media_type = media_type;
    }
}

impl PrivacyBase for RepoRef {
    fn private(&self) -> bool {
        self.private
    }
    fn private_mut(&mut self) -> &mut bool {
        &mut self.private
    }
}

impl NoteBase for RepoRef {
    fn note_list(&self) -> &Vec<Handle> {
        &self.note_list
    }
    fn note_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.note_list
    }
}

impl RefBase for RepoRef {
    fn reference(&self) -> Option<&Handle> {
        self.r#ref.as_ref()
    }
    fn reference_mut(&mut self) -> &mut Option<Handle> {
        &mut self.r#ref
    }
}

impl BaseObject for RepoRef {
    fn class_name(&self) -> &'static str {
        Self::CLASS_NAME
    }

    fn serialize(&self) -> Value {
        json!([
            self.note_list,
            self.r#ref,
            self.call_number,
            type_to_tuple(&self.media_type),
            self.private,
        ])
    }

    fn get_object_state(&self) -> Value {
        json!({
            "private": self.private,
            "note_list": self.note_list,
            "ref": self.r#ref,
            "call_number": self.call_number,
            "media_type": GrampsType::get_object_state(&self.media_type),
            "_class": Self::CLASS_NAME,
        })
    }

    /// `get_text_data_list`: the call number and the medium's text.
    fn get_text_data_list(&self) -> Vec<String> {
        vec![self.call_number.clone(), self.media_type.string()]
    }

    fn get_referenced_handles(&self) -> Vec<HandleRef> {
        let mut ret = self.get_referenced_note_handles();
        if let Some(handle) = self.r#ref.as_ref().filter(|h| !h.is_empty()) {
            ret.push(("Repository".to_owned(), handle.clone()));
        }
        ret
    }
}

impl FromState for RepoRef {
    const CLASS_NAME: &'static str = "RepoRef";

    fn unserialize(&mut self, data: &Value) -> Result<(), StateError> {
        let items = read::tuple(data, 5, Self::CLASS_NAME)?;
        self.note_list = read::handles(&items[0], "note_list")?;
        self.r#ref = read::opt_string(&items[1], "ref")?;
        self.call_number = read::string(&items[2], "call_number")?;
        self.media_type = type_from_tuple(&items[3], "media_type")?;
        self.private = read::bool(&items[4], "private")?;
        Ok(())
    }

    fn set_object_state(&mut self, state: &Value) -> Result<(), StateError> {
        if let Some(v) = state.get("private") {
            self.private = read::bool(v, "private")?;
        }
        if let Some(v) = state.get("note_list") {
            self.note_list = read::handles(v, "note_list")?;
        }
        if let Some(v) = state.get("ref") {
            self.r#ref = read::opt_string(v, "ref")?;
        }
        if let Some(v) = state.get("call_number") {
            self.call_number = read::string(v, "call_number")?;
        }
        if let Some(v) = state.get("media_type") {
            self.media_type = type_from_state(v, "media_type")?;
        }
        Ok(())
    }

    fn get_schema() -> Value {
        let tr = glocale();
        json!({
            "type": "object",
            "title": tr.gettext("Repository ref", ""),
            "properties": {
                "_class": {"enum": [Self::CLASS_NAME]},
                "note_list": handle_list_schema("Notes", true),
                "ref": {"type": "string", "title": tr.gettext("Handle", ""), "maxLength": 50},
                "call_number": {"type": "string", "title": tr.gettext("Call Number", "")},
                "media_type": <SourceMediaType as GrampsType>::get_schema(),
                "private": {"type": "boolean", "title": tr.gettext("Private", "")},
            },
        })
    }
}

impl SecondaryObject for RepoRef {
    /// `is_equivalent`: different when the repository or the text data (call number, medium) differ.
    fn is_equivalent(&self, other: &Self) -> Equivalence {
        if self.r#ref != other.r#ref || self.get_text_data_list() != other.get_text_data_list() {
            return Equivalence::Different;
        }
        if self.is_equal(other) {
            return Equivalence::Identical;
        }
        Equivalence::Equal
    }

    /// `merge`. Lost: the handle, call number and medium of the acquisition.
    fn merge(&mut self, acquisition: &Self) {
        self.merge_privacy(acquisition);
        self.merge_note_list(acquisition);
    }
}
