//! Port of gramps/gen/lib/locationbase.py

use serde_json::{Map, Value, json};

use crate::baseobj::{StateError, read};

/// The attribute names of `LocationBase`, in the order `__init__` sets them.
pub const LOCATION_FIELDS: [&str; 8] = [
    "street", "locality", "city", "county", "state", "country", "postal", "phone",
];

/// `LocationBase`: the parts of a postal address, shared by `Location`, `Address` and `Researcher`.
///
/// Gramps `serialize`, `unserialize` and `get_text_data_list` of the mixin are `serialize_location`, `unserialize_location` and `get_location_text_data_list`, as the object's own methods have the plain names.
pub trait LocationBase {
    /// The eight attributes, in [`LOCATION_FIELDS`] order.
    fn location_fields(&self) -> [&String; 8];
    fn location_fields_mut(&mut self) -> [&mut String; 8];

    /// `LocationBase.serialize`.
    fn serialize_location(&self) -> Value {
        Value::Array(self.location_fields().iter().map(|s| json!(s)).collect())
    }

    /// `LocationBase.unserialize`.
    fn unserialize_location(&mut self, data: &Value) -> Result<(), StateError> {
        let items = read::tuple(data, 8, "LocationBase")?;
        let values = items
            .iter()
            .zip(LOCATION_FIELDS)
            .map(|(v, name)| read::string(v, name))
            .collect::<Result<Vec<_>, _>>()?;
        for (field, value) in self.location_fields_mut().into_iter().zip(values) {
            *field = value;
        }
        Ok(())
    }

    /// The eight attributes as state entries, appended to `state` in Gramps order.
    fn location_state(&self, state: &mut Map<String, Value>) {
        for (name, value) in LOCATION_FIELDS.iter().zip(self.location_fields()) {
            state.insert((*name).to_owned(), json!(value));
        }
    }

    /// Set the attributes present in `state`; the others keep their value.
    fn set_location_state(&mut self, state: &Map<String, Value>) -> Result<(), StateError> {
        for (name, field) in LOCATION_FIELDS.iter().zip(self.location_fields_mut()) {
            if let Some(value) = state.get(*name) {
                *field = read::string(value, name)?;
            }
        }
        Ok(())
    }

    /// `LocationBase.get_text_data_list`.
    fn get_location_text_data_list(&self) -> Vec<String> {
        self.location_fields().into_iter().cloned().collect()
    }

    /// `get_address_lines`: the non-empty parts, with the postal code before the country.
    fn get_address_lines(&self) -> Vec<String> {
        let [
            street,
            locality,
            city,
            county,
            state,
            country,
            postal,
            _phone,
        ] = self.location_fields();
        [street, locality, city, county, state, postal, country]
            .into_iter()
            .filter(|line| !line.is_empty())
            .cloned()
            .collect()
    }

    fn set_street(&mut self, val: String) {
        *self.location_fields_mut()[0] = val;
    }

    fn get_street(&self) -> &str {
        self.location_fields()[0]
    }

    fn set_locality(&mut self, val: String) {
        *self.location_fields_mut()[1] = val;
    }

    fn get_locality(&self) -> &str {
        self.location_fields()[1]
    }

    fn set_city(&mut self, data: String) {
        *self.location_fields_mut()[2] = data;
    }

    fn get_city(&self) -> &str {
        self.location_fields()[2]
    }

    fn set_county(&mut self, data: String) {
        *self.location_fields_mut()[3] = data;
    }

    fn get_county(&self) -> &str {
        self.location_fields()[3]
    }

    fn set_state(&mut self, data: String) {
        *self.location_fields_mut()[4] = data;
    }

    fn get_state(&self) -> &str {
        self.location_fields()[4]
    }

    fn set_country(&mut self, data: String) {
        *self.location_fields_mut()[5] = data;
    }

    fn get_country(&self) -> &str {
        self.location_fields()[5]
    }

    fn set_postal_code(&mut self, data: String) {
        *self.location_fields_mut()[6] = data;
    }

    fn get_postal_code(&self) -> &str {
        self.location_fields()[6]
    }

    fn set_phone(&mut self, data: String) {
        *self.location_fields_mut()[7] = data;
    }

    fn get_phone(&self) -> &str {
        self.location_fields()[7]
    }
}

/// Implement [`LocationBase`] for a struct with the eight public fields.
macro_rules! location_base {
    ($t:ty) => {
        impl $crate::locationbase::LocationBase for $t {
            fn location_fields(&self) -> [&String; 8] {
                [
                    &self.street,
                    &self.locality,
                    &self.city,
                    &self.county,
                    &self.state,
                    &self.country,
                    &self.postal,
                    &self.phone,
                ]
            }

            fn location_fields_mut(&mut self) -> [&mut String; 8] {
                [
                    &mut self.street,
                    &mut self.locality,
                    &mut self.city,
                    &mut self.county,
                    &mut self.state,
                    &mut self.country,
                    &mut self.postal,
                    &mut self.phone,
                ]
            }
        }
    };
}

pub(crate) use location_base;

/// The state dictionary as a map, or an error.
pub(crate) fn state_map<'a>(
    state: &'a Value,
    class: &str,
) -> Result<&'a Map<String, Value>, StateError> {
    state
        .as_object()
        .ok_or_else(|| StateError(format!("{class}: dictionary expected, got {state}")))
}
