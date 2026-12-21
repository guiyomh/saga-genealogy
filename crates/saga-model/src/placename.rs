//! Port of gramps/gen/lib/placename.py

use serde_json::{Value, json};

use saga_date::Date;
use saga_i18n::glocale;

use crate::baseobj::{BaseObject, Equivalence, FromState, StateError, read};
use crate::datebase::DateBase;
use crate::locationbase::state_map;
use crate::secondaryobj::SecondaryObject;

/// `PlaceName`: a name of a place, with the date it was used and its language.
///
/// The fields are in the order of Gramps `__init__`, which sets the date first. Gramps `PlaceName(value=…, lang=…)` keyword arguments are a struct literal here.
#[derive(Debug, Clone, Default)]
pub struct PlaceName {
    pub date: Date,
    pub value: String,
    pub lang: String,
}

impl DateBase for PlaceName {
    fn date(&self) -> &Date {
        &self.date
    }
    fn date_mut(&mut self) -> &mut Date {
        &mut self.date
    }
}

/// Gramps `__eq__` and `__ne__`: `is_equal`, the same serialized data.
impl PartialEq for PlaceName {
    fn eq(&self, other: &Self) -> bool {
        self.is_equal(other)
    }
}

impl PlaceName {
    /// `PlaceName()`.
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_value(&mut self, value: String) {
        self.value = value;
    }

    pub fn get_value(&self) -> &str {
        &self.value
    }

    pub fn set_language(&mut self, lang: String) {
        self.lang = lang;
    }

    pub fn get_language(&self) -> &str {
        &self.lang
    }
}

impl BaseObject for PlaceName {
    fn class_name(&self) -> &'static str {
        "PlaceName"
    }

    fn serialize(&self) -> Value {
        json!([self.value, self.serialize_date(false), self.lang])
    }

    fn get_object_state(&self) -> Value {
        json!({
            "date": self.date.get_object_state(),
            "value": self.value,
            "lang": self.lang,
            "_class": "PlaceName",
        })
    }

    fn get_text_data_list(&self) -> Vec<String> {
        vec![self.value.clone()]
    }
}

impl FromState for PlaceName {
    const CLASS_NAME: &'static str = "PlaceName";

    fn unserialize(&mut self, data: &Value) -> Result<(), StateError> {
        let items = read::tuple(data, 3, "PlaceName")?;
        self.value = read::string(&items[0], "value")?;
        self.unserialize_date(&items[1])?;
        self.lang = read::string(&items[2], "lang")?;
        Ok(())
    }

    fn set_object_state(&mut self, state: &Value) -> Result<(), StateError> {
        let state = state_map(state, "PlaceName")?;
        if let Some(v) = state.get("date") {
            let mut date = Date::new();
            date.set_object_state(v)?;
            self.date = date;
        }
        if let Some(v) = state.get("value") {
            self.value = read::string(v, "value")?;
        }
        if let Some(v) = state.get("lang") {
            self.lang = read::string(v, "lang")?;
        }
        Ok(())
    }

    fn get_schema() -> Value {
        let t = glocale();
        let tr = |msgid: &str| t.gettext(msgid, "");
        json!({
            "type": "object",
            "title": tr("Place Name"),
            "properties": {
                "_class": {"enum": ["PlaceName"]},
                "value": {"type": "string", "title": tr("Text")},
                "date": Date::get_schema(),
                "lang": {"type": "string", "title": tr("Language")},
            },
        })
    }
}

impl SecondaryObject for PlaceName {
    /// `DIFFERENT` when the value, the date (by sort value, as Gramps compares dates) or the language differ, `IDENTICAL` when the serialized data are the same, `EQUAL` otherwise.
    fn is_equivalent(&self, other: &Self) -> Equivalence {
        if self.value != other.value
            || !self.date.same_sortval(&other.date)
            || self.lang != other.lang
        {
            return Equivalence::Different;
        }
        if self.is_equal(other) {
            return Equivalence::Identical;
        }
        Equivalence::Equal
    }
}
