//! Port of gramps/gen/lib/surname.py

use saga_i18n::glocale;
use serde_json::{Value, json};

use crate::baseobj::{BaseObject, Equivalence, FromState, StateError, read};
use crate::grampstype::GrampsType;
use crate::nameorigintype::NameOriginType;
use crate::secondaryobj::SecondaryObject;

/// `Surname`: provide surname information of a name. A person may have more than one surname in their name.
#[derive(Debug, Clone, PartialEq)]
pub struct Surname {
    pub surname: String,
    pub prefix: String,
    pub primary: bool,
    pub origintype: NameOriginType,
    pub connector: String,
}

impl Default for Surname {
    /// `Surname()`: created as primary.
    fn default() -> Self {
        Self {
            surname: String::new(),
            prefix: String::new(),
            primary: true,
            origintype: NameOriginType::new(),
            connector: String::new(),
        }
    }
}

/// A Gramps type built from a serialized tuple, as `Type(tuple)` does (`GrampsType.__set_tuple`): the empty tuple gives `_DEFAULT`, and the string is kept only with the custom value.
pub(crate) fn type_from_tuple<T: GrampsType>(value: &Value, what: &str) -> Result<T, StateError> {
    let items = read::array(value, what)?;
    let Some(first) = items.first() else {
        return Ok(T::from_tuple(None));
    };
    let code = i32::try_from(read::int(first, what)?)
        .map_err(|_| StateError(format!("{what}: type code out of range")))?;
    let string = match items.get(1) {
        Some(s) => Some(read::string(s, what)?),
        None => None,
    };
    Ok(T::from_tuple(Some((code, string.as_deref()))))
}

/// A Gramps type serialized as its tuple (a JSON array).
pub(crate) fn type_tuple<T: GrampsType>(value: &T) -> Value {
    let (code, string) = value.serialize();
    json!([code, string])
}

/// A Gramps type read from its state, as `json_utils` rebuilds it.
pub(crate) fn type_from_state<T: GrampsType>(value: &Value, what: &str) -> Result<T, StateError> {
    T::from_object_state(value)
        .ok_or_else(|| StateError(format!("{what}: invalid type state {value}")))
}

impl Surname {
    pub fn new() -> Self {
        Self::default()
    }

    /// `is_empty`: no surname, prefix or connector.
    pub fn is_empty(&self) -> bool {
        self.surname.is_empty() && self.prefix.is_empty() && self.connector.is_empty()
    }

    /// `merge`: nothing to merge. Lost: primary, surname, prefix, connector, origintype.
    pub fn merge(&mut self, _acquisition: &Surname) {}

    pub fn get_surname(&self) -> &str {
        &self.surname
    }

    pub fn set_surname(&mut self, val: impl Into<String>) {
        self.surname = val.into();
    }

    pub fn get_prefix(&self) -> &str {
        &self.prefix
    }

    pub fn set_prefix(&mut self, val: impl Into<String>) {
        self.prefix = val.into();
    }

    /// `set_origintype`: Gramps `origintype.set(the_type)`; build the value with the `GrampsType` constructors.
    pub fn set_origintype(&mut self, the_type: NameOriginType) {
        self.origintype = the_type;
    }

    pub fn get_origintype(&self) -> &NameOriginType {
        &self.origintype
    }

    pub fn set_connector(&mut self, connector: impl Into<String>) {
        self.connector = connector.into();
    }

    pub fn get_connector(&self) -> &str {
        &self.connector
    }

    pub fn get_primary(&self) -> bool {
        self.primary
    }

    pub fn set_primary(&mut self, primary: bool) {
        self.primary = primary;
    }
}

impl BaseObject for Surname {
    fn class_name(&self) -> &'static str {
        "Surname"
    }

    fn serialize(&self) -> Value {
        json!([
            self.surname,
            self.prefix,
            self.primary,
            type_tuple(&self.origintype),
            self.connector,
        ])
    }

    /// `Surname.get_object_state`: its own attributes, then `_class`.
    fn get_object_state(&self) -> Value {
        json!({
            "surname": self.surname,
            "prefix": self.prefix,
            "primary": self.primary,
            "origintype": self.origintype.get_object_state(),
            "connector": self.connector,
            "_class": "Surname",
        })
    }

    fn get_text_data_list(&self) -> Vec<String> {
        vec![
            self.surname.clone(),
            self.prefix.clone(),
            self.connector.clone(),
            self.origintype.string(),
        ]
    }
}

impl FromState for Surname {
    const CLASS_NAME: &'static str = "Surname";

    fn unserialize(&mut self, data: &Value) -> Result<(), StateError> {
        let items = read::tuple(data, 5, "Surname")?;
        self.surname = read::string(&items[0], "Surname.surname")?;
        self.prefix = read::string(&items[1], "Surname.prefix")?;
        self.primary = read::bool(&items[2], "Surname.primary")?;
        self.origintype = type_from_tuple(&items[3], "Surname.origintype")?;
        self.connector = read::string(&items[4], "Surname.connector")?;
        Ok(())
    }

    fn set_object_state(&mut self, state: &Value) -> Result<(), StateError> {
        let state = state
            .as_object()
            .ok_or_else(|| StateError(format!("Surname: dictionary expected, got {state}")))?;
        for (key, value) in state {
            match key.as_str() {
                "surname" => self.surname = read::string(value, "Surname.surname")?,
                "prefix" => self.prefix = read::string(value, "Surname.prefix")?,
                "primary" => self.primary = read::bool(value, "Surname.primary")?,
                "origintype" => {
                    self.origintype = type_from_state(value, "Surname.origintype")?;
                }
                "connector" => self.connector = read::string(value, "Surname.connector")?,
                _ => {}
            }
        }
        Ok(())
    }

    fn get_schema() -> Value {
        let tr = glocale();
        json!({
            "type": "object",
            "title": tr.gettext("Surname", ""),
            "properties": {
                "_class": {"enum": ["Surname"]},
                "surname": {"type": "string", "title": tr.gettext("Surname", "")},
                "prefix": {"type": "string", "title": tr.gettext("Prefix", "")},
                "primary": {"type": "boolean", "title": tr.gettext("Primary", "")},
                "origintype": NameOriginType::get_schema(),
                "connector": {"type": "string", "title": tr.gettext("Connector", "")},
            },
        })
    }
}

impl SecondaryObject for Surname {
    /// `is_equivalent`: the same text data and primary flag. A surname is never `Equal` to another: two surnames with the same text and flag serialize the same, except for a custom origin type whose text equals a standard name.
    fn is_equivalent(&self, other: &Self) -> Equivalence {
        if self.get_text_data_list() != other.get_text_data_list() || self.primary != other.primary
        {
            return Equivalence::Different;
        }
        if self.is_equal(other) {
            return Equivalence::Identical;
        }
        Equivalence::Equal
    }
}
