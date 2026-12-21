//! Port of gramps/gen/lib/location.py

use serde_json::{Map, Value, json};

use saga_i18n::glocale;

use crate::baseobj::{BaseObject, Equivalence, FromState, StateError, read};
use crate::locationbase::{LocationBase, location_base, state_map};
use crate::secondaryobj::SecondaryObject;

/// `Location`: an address of a place, with its religious parish.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Location {
    pub street: String,
    pub locality: String,
    pub city: String,
    pub county: String,
    pub state: String,
    pub country: String,
    pub postal: String,
    pub phone: String,
    pub parish: String,
}

location_base!(Location);

impl Location {
    /// `Location()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `merge`: Gramps keeps nothing of the acquisition.
    pub fn merge(&mut self, _acquisition: &Location) {}

    /// `is_empty`: no part of the address is set; the parish is not looked at.
    pub fn is_empty(&self) -> bool {
        self.location_fields().iter().all(|s| s.is_empty())
    }

    pub fn set_parish(&mut self, data: String) {
        self.parish = data;
    }

    pub fn get_parish(&self) -> &str {
        &self.parish
    }
}

impl BaseObject for Location {
    fn class_name(&self) -> &'static str {
        "Location"
    }

    fn serialize(&self) -> Value {
        json!([self.serialize_location(), self.parish])
    }

    fn get_object_state(&self) -> Value {
        let mut state = Map::new();
        self.location_state(&mut state);
        state.insert("parish".to_owned(), json!(self.parish));
        state.insert("_class".to_owned(), json!("Location"));
        Value::Object(state)
    }

    /// The parish first, then the parts of the address.
    fn get_text_data_list(&self) -> Vec<String> {
        let mut list = vec![self.parish.clone()];
        list.extend(self.get_location_text_data_list());
        list
    }
}

impl FromState for Location {
    const CLASS_NAME: &'static str = "Location";

    fn unserialize(&mut self, data: &Value) -> Result<(), StateError> {
        let items = read::tuple(data, 2, "Location")?;
        let parish = read::string(&items[1], "parish")?;
        self.unserialize_location(&items[0])?;
        self.parish = parish;
        Ok(())
    }

    fn set_object_state(&mut self, state: &Value) -> Result<(), StateError> {
        let state = state_map(state, "Location")?;
        self.set_location_state(state)?;
        if let Some(value) = state.get("parish") {
            self.parish = read::string(value, "parish")?;
        }
        Ok(())
    }

    fn get_schema() -> Value {
        let t = glocale();
        let tr = |msgid: &str| t.gettext(msgid, "");
        json!({
            "type": "object",
            "title": tr("Location"),
            "properties": {
                "_class": {"enum": ["Location"]},
                "street": {"type": "string", "title": tr("Street")},
                "locality": {"type": "string", "title": tr("Locality")},
                "city": {"type": "string", "title": tr("City")},
                "county": {"type": "string", "title": tr("County")},
                "state": {"type": "string", "title": tr("State")},
                "country": {"type": "string", "title": tr("Country")},
                "postal": {"type": "string", "title": tr("Postal Code")},
                "phone": {"type": "string", "title": tr("Phone")},
                "parish": {"type": "string", "title": tr("Parish")},
            },
        })
    }
}

impl SecondaryObject for Location {
    /// `IDENTICAL` when the serialized data are the same, `DIFFERENT` otherwise.
    fn is_equivalent(&self, other: &Self) -> Equivalence {
        if self.is_equal(other) {
            Equivalence::Identical
        } else {
            Equivalence::Different
        }
    }
}
