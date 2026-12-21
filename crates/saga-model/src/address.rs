//! Port of gramps/gen/lib/address.py

use serde_json::{Map, Value, json};

use saga_date::Date;
use saga_i18n::glocale;

use crate::baseobj::{BaseObject, Equivalence, FromState, Handle, HandleRef, StateError, read};
use crate::citationbase::CitationBase;
use crate::datebase::DateBase;
use crate::locationbase::{LocationBase, location_base, state_map};
use crate::notebase::NoteBase;
use crate::privacybase::PrivacyBase;
use crate::secondaryobj::SecondaryObject;

/// `Address`: a postal address of a person or a repository, with a date, citations and notes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Address {
    pub private: bool,
    pub citation_list: Vec<Handle>,
    pub note_list: Vec<Handle>,
    pub date: Date,
    pub street: String,
    pub locality: String,
    pub city: String,
    pub county: String,
    pub state: String,
    pub country: String,
    pub postal: String,
    pub phone: String,
}

location_base!(Address);

impl PrivacyBase for Address {
    fn private(&self) -> bool {
        self.private
    }
    fn private_mut(&mut self) -> &mut bool {
        &mut self.private
    }
}

impl CitationBase for Address {
    fn citation_list(&self) -> &Vec<Handle> {
        &self.citation_list
    }
    fn citation_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.citation_list
    }
}

impl NoteBase for Address {
    fn note_list(&self) -> &Vec<Handle> {
        &self.note_list
    }
    fn note_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.note_list
    }
}

impl DateBase for Address {
    fn date(&self) -> &Date {
        &self.date
    }
    fn date_mut(&mut self) -> &mut Date {
        &mut self.date
    }
}

impl Address {
    /// `Address()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `merge`: the privacy, notes and citations of the acquisition; its date and address are lost.
    pub fn merge(&mut self, acquisition: &Address) {
        self.merge_privacy(acquisition);
        self.merge_note_list(acquisition);
        self.merge_citation_list(acquisition);
    }
}

impl BaseObject for Address {
    fn class_name(&self) -> &'static str {
        "Address"
    }

    fn serialize(&self) -> Value {
        json!([
            self.private,
            self.citation_list,
            self.note_list,
            self.serialize_date(false),
            self.serialize_location(),
        ])
    }

    fn get_object_state(&self) -> Value {
        let mut state = Map::new();
        state.insert("private".to_owned(), json!(self.private));
        state.insert("citation_list".to_owned(), json!(self.citation_list));
        state.insert("note_list".to_owned(), json!(self.note_list));
        state.insert("date".to_owned(), self.date.get_object_state());
        self.location_state(&mut state);
        state.insert("_class".to_owned(), json!("Address"));
        Value::Object(state)
    }

    /// The parts of the address.
    fn get_text_data_list(&self) -> Vec<String> {
        self.get_location_text_data_list()
    }

    /// Notes, then citations.
    fn get_referenced_handles(&self) -> Vec<HandleRef> {
        let mut ret = self.get_referenced_note_handles();
        ret.extend(self.get_referenced_citation_handles());
        ret
    }
}

impl FromState for Address {
    const CLASS_NAME: &'static str = "Address";

    fn unserialize(&mut self, data: &Value) -> Result<(), StateError> {
        let items = read::tuple(data, 5, "Address")?;
        self.private = read::bool(&items[0], "private")?;
        self.citation_list = read::handles(&items[1], "citation_list")?;
        self.note_list = read::handles(&items[2], "note_list")?;
        self.unserialize_date(&items[3])?;
        self.unserialize_location(&items[4])?;
        Ok(())
    }

    fn set_object_state(&mut self, state: &Value) -> Result<(), StateError> {
        let state = state_map(state, "Address")?;
        if let Some(v) = state.get("private") {
            self.private = read::bool(v, "private")?;
        }
        if let Some(v) = state.get("citation_list") {
            self.citation_list = read::handles(v, "citation_list")?;
        }
        if let Some(v) = state.get("note_list") {
            self.note_list = read::handles(v, "note_list")?;
        }
        if let Some(v) = state.get("date") {
            let mut date = Date::new();
            date.set_object_state(v)?;
            self.date = date;
        }
        self.set_location_state(state)
    }

    fn get_schema() -> Value {
        let t = glocale();
        let tr = |msgid: &str| t.gettext(msgid, "");
        json!({
            "type": "object",
            "title": tr("Address"),
            "properties": {
                "_class": {"enum": ["Address"]},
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
                "date": Date::get_schema(),
                "street": {"type": "string", "title": tr("Street")},
                "locality": {"type": "string", "title": tr("Locality")},
                "city": {"type": "string", "title": tr("City")},
                "county": {"type": "string", "title": tr("County")},
                "state": {"type": "string", "title": tr("State")},
                "country": {"type": "string", "title": tr("Country")},
                "postal": {"type": "string", "title": tr("Postal Code")},
                "phone": {"type": "string", "title": tr("Phone")},
            },
        })
    }
}

impl SecondaryObject for Address {
    /// `DIFFERENT` when the address parts or the dates differ (Gramps compares dates by sort value), `IDENTICAL` when the serialized data are the same, `EQUAL` otherwise.
    fn is_equivalent(&self, other: &Self) -> Equivalence {
        if self.get_text_data_list() != other.get_text_data_list()
            || !self.get_date_object().same_sortval(other.get_date_object())
        {
            return Equivalence::Different;
        }
        if self.is_equal(other) {
            return Equivalence::Identical;
        }
        Equivalence::Equal
    }
}
