//! Port of gramps/gen/lib/ldsord.py

use saga_date::Date;
use saga_i18n::glocale;
use serde_json::{Value, json};

use crate::baseobj::{BaseObject, Equivalence, FromState, Handle, HandleRef, StateError, read};
use crate::citationbase::CitationBase;
use crate::datebase::DateBase;
use crate::notebase::NoteBase;
use crate::placebase::PlaceBase;
use crate::privacybase::PrivacyBase;
use crate::secondaryobj::SecondaryObject;

/// `LdsOrd`: an LDS ordinance, with its type, status, temple, date, place and family. Type and status are plain integers, as in Gramps.
#[derive(Debug, Clone, PartialEq)]
pub struct LdsOrd {
    pub citation_list: Vec<Handle>,
    pub note_list: Vec<Handle>,
    pub date: Date,
    pub place: Handle,
    pub private: bool,
    pub r#type: i64,
    pub famc: Option<Handle>,
    pub temple: String,
    pub status: i64,
}

impl Default for LdsOrd {
    fn default() -> Self {
        Self {
            citation_list: Vec::new(),
            note_list: Vec::new(),
            date: Date::new(),
            place: String::new(),
            private: false,
            r#type: Self::DEFAULT_TYPE,
            famc: None,
            temple: String::new(),
            status: Self::DEFAULT_STATUS,
        }
    }
}

impl LdsOrd {
    pub const BAPTISM: i64 = 0;
    pub const ENDOWMENT: i64 = 1;
    pub const SEAL_TO_PARENTS: i64 = 2;
    pub const SEAL_TO_SPOUSE: i64 = 3;
    pub const CONFIRMATION: i64 = 4;
    pub const INITIATORY: i64 = 5;

    pub const DEFAULT_TYPE: i64 = Self::BAPTISM;

    pub const STATUS_NONE: i64 = 0;
    pub const STATUS_BIC: i64 = 1;
    pub const STATUS_CANCELED: i64 = 2;
    pub const STATUS_CHILD: i64 = 3;
    pub const STATUS_CLEARED: i64 = 4;
    pub const STATUS_COMPLETED: i64 = 5;
    pub const STATUS_DNS: i64 = 6;
    pub const STATUS_INFANT: i64 = 7;
    pub const STATUS_PRE_1970: i64 = 8;
    pub const STATUS_QUALIFIED: i64 = 9;
    pub const STATUS_DNS_CAN: i64 = 10;
    pub const STATUS_STILLBORN: i64 = 11;
    pub const STATUS_SUBMITTED: i64 = 12;
    pub const STATUS_UNCLEARED: i64 = 13;

    pub const DEFAULT_STATUS: i64 = Self::STATUS_NONE;

    /// Gramps `_TYPE_MAP`: (type, English message, XML string). The message is translated when read.
    pub const TYPE_MAP: [(i64, &'static str, &'static str); 6] = [
        (Self::BAPTISM, "Baptism", "baptism"),
        (Self::CONFIRMATION, "Confirmation", "confirmation"),
        (Self::INITIATORY, "Initiatory", "initiatory"),
        (Self::ENDOWMENT, "Endowment", "endowment"),
        (
            Self::SEAL_TO_PARENTS,
            "Sealed to Parents",
            "sealed_to_parents",
        ),
        (Self::SEAL_TO_SPOUSE, "Sealed to Spouse", "sealed_to_spouse"),
    ];

    /// Gramps `_STATUS_MAP`: (status, English message, XML string).
    pub const STATUS_MAP: [(i64, &'static str, &'static str); 14] = [
        (Self::STATUS_NONE, "<No Status>", ""),
        (Self::STATUS_BIC, "Born in Covenant", "BIC"),
        (Self::STATUS_CANCELED, "Canceled", "Canceled"),
        (Self::STATUS_CHILD, "Child", "Child"),
        (Self::STATUS_CLEARED, "Cleared", "Cleared"),
        (Self::STATUS_COMPLETED, "Completed", "Completed"),
        (Self::STATUS_DNS, "Do not seal", "DNS"),
        (Self::STATUS_INFANT, "Infant", "Infant"),
        (Self::STATUS_PRE_1970, "Pre-1970", "Pre-1970"),
        (Self::STATUS_QUALIFIED, "Qualified", "Qualified"),
        (Self::STATUS_DNS_CAN, "Do not seal/Cancel", "DNS/CAN"),
        (Self::STATUS_STILLBORN, "Stillborn", "Stillborn"),
        (Self::STATUS_SUBMITTED, "Submitted", "Submitted"),
        (Self::STATUS_UNCLEARED, "Uncleared", "Uncleared"),
    ];

    pub fn new() -> Self {
        Self::default()
    }

    /// `merge`: privacy, notes and citations.
    pub fn merge(&mut self, acquisition: &LdsOrd) {
        self.merge_privacy(acquisition);
        self.merge_note_list(acquisition);
        self.merge_citation_list(acquisition);
    }

    pub fn get_type(&self) -> i64 {
        self.r#type
    }

    pub fn set_type(&mut self, ord_type: i64) {
        self.r#type = ord_type;
    }

    pub fn set_family_handle(&mut self, family: Option<Handle>) {
        self.famc = family;
    }

    pub fn get_family_handle(&self) -> Option<&Handle> {
        self.famc.as_ref()
    }

    pub fn set_status(&mut self, val: i64) {
        self.status = val;
    }

    pub fn get_status(&self) -> i64 {
        self.status
    }

    pub fn set_temple(&mut self, temple: impl Into<String>) {
        self.temple = temple.into();
    }

    pub fn get_temple(&self) -> &str {
        &self.temple
    }

    /// `is_empty`: no family, date, temple, status or place.
    pub fn is_empty(&self) -> bool {
        !(self.famc.as_deref().is_some_and(|f| !f.is_empty())
            || !self.date.is_empty()
            || !self.temple.is_empty()
            || self.status != 0
            || !self.place.is_empty())
    }

    /// `type2xml`: the XML string of the type, "" when it is not listed.
    pub fn type2xml(&self) -> &'static str {
        Self::TYPE_MAP
            .iter()
            .find(|item| item.0 == self.r#type)
            .map_or("", |item| item.2)
    }

    /// `type2str`: the translated name of the type, "" when it is not listed.
    pub fn type2str(&self) -> String {
        Self::TYPE_MAP
            .iter()
            .find(|item| item.0 == self.r#type)
            .map_or_else(String::new, |item| glocale().gettext(item.1, ""))
    }

    /// `set_type_from_xml`: whether the XML string was found.
    pub fn set_type_from_xml(&mut self, xml_str: &str) -> bool {
        match Self::TYPE_MAP.iter().find(|item| item.2 == xml_str) {
            Some(item) => {
                self.r#type = item.0;
                true
            }
            None => false,
        }
    }

    /// `status2xml`: the XML string of the status, "" when it is not listed.
    pub fn status2xml(&self) -> &'static str {
        Self::STATUS_MAP
            .iter()
            .find(|item| item.0 == self.status)
            .map_or("", |item| item.2)
    }

    /// `status2str`: the translated name of the status, "" when it is not listed.
    pub fn status2str(&self) -> String {
        Self::STATUS_MAP
            .iter()
            .find(|item| item.0 == self.status)
            .map_or_else(String::new, |item| glocale().gettext(item.1, ""))
    }

    /// `set_status_from_xml`: whether the XML string was found ("" is `STATUS_NONE`).
    pub fn set_status_from_xml(&mut self, xml_str: &str) -> bool {
        match Self::STATUS_MAP.iter().find(|item| item.2 == xml_str) {
            Some(item) => {
                self.status = item.0;
                true
            }
            None => false,
        }
    }
}

impl CitationBase for LdsOrd {
    fn citation_list(&self) -> &Vec<Handle> {
        &self.citation_list
    }
    fn citation_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.citation_list
    }
}

impl NoteBase for LdsOrd {
    fn note_list(&self) -> &Vec<Handle> {
        &self.note_list
    }
    fn note_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.note_list
    }
}

impl DateBase for LdsOrd {
    fn date(&self) -> &Date {
        &self.date
    }
    fn date_mut(&mut self) -> &mut Date {
        &mut self.date
    }
}

impl PlaceBase for LdsOrd {
    fn place(&self) -> &Handle {
        &self.place
    }
    fn place_mut(&mut self) -> &mut Handle {
        &mut self.place
    }
}

impl PrivacyBase for LdsOrd {
    fn private(&self) -> bool {
        self.private
    }
    fn private_mut(&mut self) -> &mut bool {
        &mut self.private
    }
}

impl BaseObject for LdsOrd {
    fn class_name(&self) -> &'static str {
        "LdsOrd"
    }

    fn serialize(&self) -> Value {
        json!([
            self.citation_list,
            self.note_list,
            self.serialize_date(false),
            self.r#type,
            self.place,
            self.famc,
            self.temple,
            self.status,
            self.private,
        ])
    }

    /// The attributes in the order `LdsOrd.__init__` sets them, then `_class`.
    fn get_object_state(&self) -> Value {
        json!({
            "citation_list": self.citation_list,
            "note_list": self.note_list,
            "date": self.date.get_object_state(),
            "place": self.place,
            "private": self.private,
            "type": self.r#type,
            "famc": self.famc,
            "temple": self.temple,
            "status": self.status,
            "_class": "LdsOrd",
        })
    }

    fn get_text_data_list(&self) -> Vec<String> {
        vec![self.temple.clone()]
    }

    fn get_referenced_handles(&self) -> Vec<HandleRef> {
        let mut ret = self.get_referenced_note_handles();
        ret.extend(self.get_referenced_citation_handles());
        if !self.place.is_empty() {
            ret.push(("Place".to_owned(), self.place.clone()));
        }
        if let Some(famc) = self.famc.as_ref().filter(|f| !f.is_empty()) {
            ret.push(("Family".to_owned(), famc.clone()));
        }
        ret
    }
}

impl FromState for LdsOrd {
    const CLASS_NAME: &'static str = "LdsOrd";

    fn unserialize(&mut self, data: &Value) -> Result<(), StateError> {
        let items = read::tuple(data, 9, "LdsOrd")?;
        self.citation_list = read::handles(&items[0], "LdsOrd.citation_list")?;
        self.note_list = read::handles(&items[1], "LdsOrd.note_list")?;
        self.unserialize_date(&items[2])?;
        self.r#type = read::int(&items[3], "LdsOrd.type")?;
        self.place = read::string(&items[4], "LdsOrd.place")?;
        self.famc = read::opt_string(&items[5], "LdsOrd.famc")?;
        self.temple = read::string(&items[6], "LdsOrd.temple")?;
        self.status = read::int(&items[7], "LdsOrd.status")?;
        self.private = read::bool(&items[8], "LdsOrd.private")?;
        Ok(())
    }

    fn set_object_state(&mut self, state: &Value) -> Result<(), StateError> {
        let state = state
            .as_object()
            .ok_or_else(|| StateError(format!("LdsOrd: dictionary expected, got {state}")))?;
        for (key, value) in state {
            match key.as_str() {
                "citation_list" => {
                    self.citation_list = read::handles(value, "LdsOrd.citation_list")?;
                }
                "note_list" => self.note_list = read::handles(value, "LdsOrd.note_list")?,
                "date" => {
                    let mut date = Date::new();
                    date.set_object_state(value)?;
                    self.date = date;
                }
                "place" => self.place = read::string(value, "LdsOrd.place")?,
                "private" => self.private = read::bool(value, "LdsOrd.private")?,
                "type" => self.r#type = read::int(value, "LdsOrd.type")?,
                "famc" => self.famc = read::opt_string(value, "LdsOrd.famc")?,
                "temple" => self.temple = read::string(value, "LdsOrd.temple")?,
                "status" => self.status = read::int(value, "LdsOrd.status")?,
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
            "title": tr("LDS Ordinance"),
            "properties": {
                "_class": {"enum": ["LdsOrd"]},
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
                "type": {"type": "integer", "title": tr("Type")},
                "place": {"type": "string", "title": tr("Place")},
                "famc": {"type": ["null", "string"], "title": tr("Family")},
                "temple": {"type": "string", "title": tr("Temple")},
                "status": {"type": "integer", "title": tr("Status")},
                "private": {"type": "boolean", "title": tr("Private")},
            },
        })
    }
}

impl SecondaryObject for LdsOrd {
    /// `is_equivalent`: the same type, date (by sort value), temple, status and family.
    fn is_equivalent(&self, other: &Self) -> Equivalence {
        if self.r#type != other.r#type
            || !self.date.same_sortval(&other.date)
            || self.temple != other.temple
            || self.status != other.status
            || self.famc != other.famc
        {
            return Equivalence::Different;
        }
        if self.is_equal(other) {
            return Equivalence::Identical;
        }
        Equivalence::Equal
    }
}
