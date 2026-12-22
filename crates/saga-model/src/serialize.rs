//! Port of gramps/gen/lib/serialize.py
//!
//! `JSONSerializer`: how Gramps' database turns objects into the JSON it stores, and metadata into a JSON document of their type and value. Saga's storage writes objects as this serializer does (`saga_db::sqlite`), and its metadata as the bare JSON value, without the document of `object_to_metadata` (`port/notes.md`, M5). `BlobSerializer`, the pickled tuples of Gramps databases before schema 21, is not ported: Saga opens no Gramps tree (`port/notes.md`, M5). The debug log of each method is not written, Saga having no logger.

use serde_json::{Value, json};

use crate::baseobj::{BaseObject, FromState, StateError};
use crate::json_utils;
use crate::researcher::Researcher;

/// A metadata value as `JSONSerializer` types it: `type(value).__name__` and the value.
#[derive(Debug, Clone, PartialEq)]
pub enum Metadata {
    /// A Python `set`, stored as a list.
    Set(Vec<Value>),
    /// A Python `tuple`, stored as a list.
    Tuple(Vec<Value>),
    /// The database owner.
    Researcher(Researcher),
    /// Any other value, with its Python type name (`str`, `int`, `list`, `dict`, `NoneType`…).
    Other(String, Value),
}

/// `JSONSerializer`.
#[derive(Debug, Clone, Copy, Default)]
pub struct JsonSerializer;

impl JsonSerializer {
    /// `data_field`: the column of an object's data.
    pub const DATA_FIELD: &'static str = "json_data";
    /// `metadata_field`: the column of a metadata value.
    pub const METADATA_FIELD: &'static str = "json_data";

    /// `get_from_data_by_name`: only `handle` can be read; another name is Gramps' `ValueError`.
    pub fn get_from_data_by_name<'a>(data: &'a Value, item: &str) -> Result<&'a Value, StateError> {
        if item == "handle" {
            data.get("handle")
                .ok_or_else(|| StateError("KeyError: 'handle'".to_owned()))
        } else {
            Err(StateError(format!("ValueError: unknown data name: {item}")))
        }
    }

    /// `data_to_object`.
    pub fn data_to_object(data: &Value) -> Result<Box<dyn BaseObject>, StateError> {
        json_utils::data_to_object(data)
    }

    /// `string_to_object`.
    pub fn string_to_object(string: &str) -> Result<Box<dyn BaseObject>, StateError> {
        json_utils::string_to_object(string)
    }

    /// `string_to_data`.
    pub fn string_to_data(string: &str) -> Result<Value, StateError> {
        json_utils::string_to_data(string)
    }

    /// `object_to_string`.
    pub fn object_to_string(obj: &dyn BaseObject) -> String {
        json_utils::object_to_string(obj)
    }

    /// `object_to_data`.
    pub fn object_to_data(obj: &dyn BaseObject) -> Value {
        json_utils::object_to_data(obj)
    }

    /// `data_to_string`.
    pub fn data_to_string(data: &Value) -> String {
        json_utils::data_to_string(data)
    }

    /// `metadata_to_object`: the value of a metadata document `{"type": ..., "value": ...}`.
    pub fn metadata_to_object(string: &str) -> Result<Metadata, StateError> {
        let doc = json_utils::string_to_dict(string)?;
        let type_name = doc
            .get("type")
            .and_then(Value::as_str)
            .ok_or_else(|| StateError("KeyError: 'type'".to_owned()))?;
        let value = doc
            .get("value")
            .cloned()
            .ok_or_else(|| StateError("KeyError: 'value'".to_owned()))?;
        let list = |value: Value| match value {
            Value::Array(items) => Ok(items),
            other => Err(StateError(format!("TypeError: not a list: {other}"))),
        };
        Ok(match type_name {
            "set" => Metadata::Set(list(value)?),
            "tuple" => Metadata::Tuple(list(value)?),
            "Researcher" => {
                // `data_to_object`, which builds the class the state names.
                let class = value.get("_class").and_then(Value::as_str);
                if class != Some("Researcher") {
                    return Err(StateError(format!(
                        "TypeError: not a Researcher: {}",
                        class.unwrap_or("None")
                    )));
                }
                let mut owner = Researcher::default();
                owner.set_object_state(&value)?;
                Metadata::Researcher(owner)
            }
            other => Metadata::Other(other.to_owned(), value),
        })
    }

    /// `object_to_metadata`: the metadata document of a value, as compact JSON.
    pub fn object_to_metadata(value: &Metadata) -> String {
        let (type_name, value) = match value {
            Metadata::Set(items) => ("set", Value::Array(items.clone())),
            Metadata::Tuple(items) => ("tuple", Value::Array(items.clone())),
            Metadata::Researcher(owner) => ("Researcher", json_utils::object_to_dict(owner)),
            Metadata::Other(type_name, value) => (type_name.as_str(), value.clone()),
        };
        json_utils::dict_to_string(&json!({"type": type_name, "value": value}))
    }
}
