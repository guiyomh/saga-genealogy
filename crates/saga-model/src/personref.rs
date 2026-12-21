//! Port of gramps/gen/lib/personref.py

use saga_i18n::glocale;
use serde_json::{Value, json};

use crate::baseobj::{BaseObject, Equivalence, FromState, Handle, HandleRef, StateError, read};
use crate::citationbase::CitationBase;
use crate::notebase::NoteBase;
use crate::privacybase::PrivacyBase;
use crate::refbase::RefBase;
use crate::secondaryobj::SecondaryObject;

/// `PersonRef`: a reference to a person, with the relation ("association") as free text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PersonRef {
    pub private: bool,
    pub citation_list: Vec<Handle>,
    pub note_list: Vec<Handle>,
    pub r#ref: Option<Handle>,
    pub rel: String,
}

impl PersonRef {
    pub fn new() -> Self {
        Self::default()
    }

    /// `merge`: privacy, citations and notes.
    pub fn merge(&mut self, acquisition: &PersonRef) {
        self.merge_privacy(acquisition);
        self.merge_citation_list(acquisition);
        self.merge_note_list(acquisition);
    }

    pub fn set_relation(&mut self, rel: impl Into<String>) {
        self.rel = rel.into();
    }

    pub fn get_relation(&self) -> &str {
        &self.rel
    }
}

impl PrivacyBase for PersonRef {
    fn private(&self) -> bool {
        self.private
    }
    fn private_mut(&mut self) -> &mut bool {
        &mut self.private
    }
}

impl CitationBase for PersonRef {
    fn citation_list(&self) -> &Vec<Handle> {
        &self.citation_list
    }
    fn citation_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.citation_list
    }
}

impl NoteBase for PersonRef {
    fn note_list(&self) -> &Vec<Handle> {
        &self.note_list
    }
    fn note_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.note_list
    }
}

impl RefBase for PersonRef {
    fn reference(&self) -> Option<&Handle> {
        self.r#ref.as_ref()
    }
    fn reference_mut(&mut self) -> &mut Option<Handle> {
        &mut self.r#ref
    }
}

impl BaseObject for PersonRef {
    fn class_name(&self) -> &'static str {
        "PersonRef"
    }

    fn serialize(&self) -> Value {
        json!([
            self.private,
            self.citation_list,
            self.note_list,
            self.r#ref,
            self.rel
        ])
    }

    /// The attributes in the order `PersonRef.__init__` sets them, then `_class`.
    fn get_object_state(&self) -> Value {
        json!({
            "private": self.private,
            "citation_list": self.citation_list,
            "note_list": self.note_list,
            "ref": self.r#ref,
            "rel": self.rel,
            "_class": "PersonRef",
        })
    }

    fn get_text_data_list(&self) -> Vec<String> {
        vec![self.rel.clone()]
    }

    fn get_referenced_handles(&self) -> Vec<HandleRef> {
        let mut ret = self.get_referenced_note_handles();
        ret.extend(self.get_referenced_citation_handles());
        if let Some(r) = self.r#ref.as_ref().filter(|r| !r.is_empty()) {
            ret.push(("Person".to_owned(), r.clone()));
        }
        ret
    }
}

impl FromState for PersonRef {
    const CLASS_NAME: &'static str = "PersonRef";

    fn unserialize(&mut self, data: &Value) -> Result<(), StateError> {
        let items = read::tuple(data, 5, "PersonRef")?;
        self.private = read::bool(&items[0], "PersonRef.private")?;
        self.citation_list = read::handles(&items[1], "PersonRef.citation_list")?;
        self.note_list = read::handles(&items[2], "PersonRef.note_list")?;
        self.r#ref = read::opt_string(&items[3], "PersonRef.ref")?;
        self.rel = read::string(&items[4], "PersonRef.rel")?;
        Ok(())
    }

    fn set_object_state(&mut self, state: &Value) -> Result<(), StateError> {
        let state = state
            .as_object()
            .ok_or_else(|| StateError(format!("PersonRef: dictionary expected, got {state}")))?;
        for (key, value) in state {
            match key.as_str() {
                "private" => self.private = read::bool(value, "PersonRef.private")?,
                "citation_list" => {
                    self.citation_list = read::handles(value, "PersonRef.citation_list")?;
                }
                "note_list" => self.note_list = read::handles(value, "PersonRef.note_list")?,
                "ref" => self.r#ref = read::opt_string(value, "PersonRef.ref")?,
                "rel" => self.rel = read::string(value, "PersonRef.rel")?,
                _ => {}
            }
        }
        Ok(())
    }

    fn get_schema() -> Value {
        let t = glocale();
        let tr = |msgid: &str| t.gettext(msgid, "");
        json!({
            "type": "object",
            "title": tr("Person ref"),
            "properties": {
                "_class": {"enum": ["PersonRef"]},
                "private": {"type": "boolean", "title": tr("Private")},
                "citation_list": {
                    "type": "array",
                    "title": tr("Citations"),
                    "items": {"type": "string", "maxLength": 50},
                },
                "note_list": {
                    "type": "array",
                    "title": tr("Notes"),
                    "items": {"type": "string", "maxLength": 50},
                },
                "ref": {"type": "string", "title": tr("Handle"), "maxLength": 50},
                "rel": {"type": "string", "title": tr("Association")},
            },
        })
    }
}

impl SecondaryObject for PersonRef {
    /// `is_equivalent`: the same person and relation.
    fn is_equivalent(&self, other: &Self) -> Equivalence {
        if self.r#ref != other.r#ref || self.get_text_data_list() != other.get_text_data_list() {
            return Equivalence::Different;
        }
        if self.is_equal(other) {
            return Equivalence::Identical;
        }
        Equivalence::Equal
    }
}
