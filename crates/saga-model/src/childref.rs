//! Port of gramps/gen/lib/childref.py

use saga_i18n::glocale;
use serde_json::{Value, json};

use crate::baseobj::{BaseObject, Equivalence, FromState, Handle, HandleRef, StateError, read};
use crate::childreftype::ChildRefType;
use crate::citationbase::CitationBase;
use crate::grampstype::GrampsType;
use crate::notebase::NoteBase;
use crate::privacybase::PrivacyBase;
use crate::refbase::RefBase;
use crate::secondaryobj::SecondaryObject;
use crate::surname::{type_from_state, type_tuple};

/// `ChildRef`: a reference from a family to a child, with the child's relation to the father and to the mother.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChildRef {
    pub private: bool,
    pub citation_list: Vec<Handle>,
    pub note_list: Vec<Handle>,
    pub r#ref: Option<Handle>,
    pub frel: ChildRefType,
    pub mrel: ChildRefType,
}

/// `ChildRefType().unserialize(data)`: the string is kept only with the custom value.
fn type_unserialize(value: &Value, what: &str) -> Result<ChildRefType, StateError> {
    let items = read::tuple(value, 2, what)?;
    let code = i32::try_from(read::int(&items[0], what)?)
        .map_err(|_| StateError(format!("{what}: type code out of range")))?;
    Ok(ChildRefType::unserialize((
        code,
        &read::string(&items[1], what)?,
    )))
}

impl ChildRef {
    pub fn new() -> Self {
        Self::default()
    }

    /// `merge`: privacy, notes and citations; when the relations differ, an UNKNOWN relation takes the acquisition's.
    pub fn merge(&mut self, acquisition: &ChildRef) {
        self.merge_privacy(acquisition);
        self.merge_note_list(acquisition);
        self.merge_citation_list(acquisition);
        if self.mrel != acquisition.mrel || self.frel != acquisition.frel {
            if self.mrel == ChildRefType::UNKNOWN {
                self.set_mother_relation(ChildRefType::from_type(&acquisition.mrel));
            }
            if self.frel == ChildRefType::UNKNOWN {
                self.set_father_relation(ChildRefType::from_type(&acquisition.frel));
            }
        }
    }

    /// `set_mother_relation`: Gramps `mrel.set(rel)`; build the value with the `GrampsType` constructors.
    pub fn set_mother_relation(&mut self, rel: ChildRefType) {
        self.mrel = rel;
    }

    pub fn get_mother_relation(&self) -> &ChildRefType {
        &self.mrel
    }

    /// `set_father_relation`: Gramps `frel.set(frel)`.
    pub fn set_father_relation(&mut self, frel: ChildRefType) {
        self.frel = frel;
    }

    pub fn get_father_relation(&self) -> &ChildRefType {
        &self.frel
    }
}

impl PrivacyBase for ChildRef {
    fn private(&self) -> bool {
        self.private
    }
    fn private_mut(&mut self) -> &mut bool {
        &mut self.private
    }
}

impl CitationBase for ChildRef {
    fn citation_list(&self) -> &Vec<Handle> {
        &self.citation_list
    }
    fn citation_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.citation_list
    }
}

impl NoteBase for ChildRef {
    fn note_list(&self) -> &Vec<Handle> {
        &self.note_list
    }
    fn note_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.note_list
    }
}

impl RefBase for ChildRef {
    fn reference(&self) -> Option<&Handle> {
        self.r#ref.as_ref()
    }
    fn reference_mut(&mut self) -> &mut Option<Handle> {
        &mut self.r#ref
    }
}

impl BaseObject for ChildRef {
    fn class_name(&self) -> &'static str {
        "ChildRef"
    }

    fn serialize(&self) -> Value {
        json!([
            self.private,
            self.citation_list,
            self.note_list,
            self.r#ref,
            type_tuple(&self.frel),
            type_tuple(&self.mrel),
        ])
    }

    /// The attributes in the order `ChildRef.__init__` sets them, then `_class`.
    fn get_object_state(&self) -> Value {
        json!({
            "private": self.private,
            "citation_list": self.citation_list,
            "note_list": self.note_list,
            "ref": self.r#ref,
            "frel": self.frel.get_object_state(),
            "mrel": self.mrel.get_object_state(),
            "_class": "ChildRef",
        })
    }

    fn get_text_data_list(&self) -> Vec<String> {
        vec![self.frel.string(), self.mrel.string()]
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

impl FromState for ChildRef {
    const CLASS_NAME: &'static str = "ChildRef";

    fn unserialize(&mut self, data: &Value) -> Result<(), StateError> {
        let items = read::tuple(data, 6, "ChildRef")?;
        self.private = read::bool(&items[0], "ChildRef.private")?;
        self.citation_list = read::handles(&items[1], "ChildRef.citation_list")?;
        self.note_list = read::handles(&items[2], "ChildRef.note_list")?;
        self.r#ref = read::opt_string(&items[3], "ChildRef.ref")?;
        self.frel = type_unserialize(&items[4], "ChildRef.frel")?;
        self.mrel = type_unserialize(&items[5], "ChildRef.mrel")?;
        Ok(())
    }

    fn set_object_state(&mut self, state: &Value) -> Result<(), StateError> {
        let state = state
            .as_object()
            .ok_or_else(|| StateError(format!("ChildRef: dictionary expected, got {state}")))?;
        for (key, value) in state {
            match key.as_str() {
                "private" => self.private = read::bool(value, "ChildRef.private")?,
                "citation_list" => {
                    self.citation_list = read::handles(value, "ChildRef.citation_list")?;
                }
                "note_list" => self.note_list = read::handles(value, "ChildRef.note_list")?,
                "ref" => self.r#ref = read::opt_string(value, "ChildRef.ref")?,
                "frel" => self.frel = type_from_state(value, "ChildRef.frel")?,
                "mrel" => self.mrel = type_from_state(value, "ChildRef.mrel")?,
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
            "title": tr("Child Reference"),
            "properties": {
                "_class": {"enum": ["ChildRef"]},
                "private": {"type": "boolean", "title": tr("Private")},
                "citation_list": {
                    "type": "array",
                    "items": {"type": "string", "maxLength": 50},
                    "title": tr("Citations"),
                },
                "note_list": {
                    "type": "array",
                    "items": {"type": "string", "maxLength": 50},
                    "title": tr("Notes"),
                },
                "ref": {"type": "string", "maxLength": 50, "title": tr("Handle")},
                "frel": ChildRefType::get_schema(),
                "mrel": ChildRefType::get_schema(),
            },
        })
    }
}

impl SecondaryObject for ChildRef {
    /// `is_equivalent`: the same child.
    fn is_equivalent(&self, other: &Self) -> Equivalence {
        if self.r#ref != other.r#ref {
            return Equivalence::Different;
        }
        if self.is_equal(other) {
            return Equivalence::Identical;
        }
        Equivalence::Equal
    }
}
