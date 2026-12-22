//! Port of gramps/gen/lib/json_utils.py
//!
//! Conversions between objects, their state dictionaries and JSON text. `data_to_object` finds the class of a state by its `_class`, in [`REGISTRY`], to which each ported class adds one line.
//!
//! Not ported (`port/notes.md`, M5): `DataDict` and `DataList`, which give Python attribute access to raw data, and the `_object` cache they keep; Rust code reads the state as `serde_json::Value` or the object itself. So `object_to_data` is `object_to_dict`, `string_to_data` is `string_to_dict`, and `remove_object` only matters for a state that holds a key `_object`, which Saga never writes.

use serde_json::Value;

use crate::baseobj::{BaseObject, FromState, StateError};

/// Builds an object of one class from its state.
pub type Constructor = fn(&Value) -> Result<Box<dyn BaseObject>, StateError>;

/// `convert_state_to_object` for one class: a default object updated with the state, as Gramps creates the object without `__init__` and calls `set_object_state`.
pub fn construct<T: FromState + BaseObject + 'static>(
    state: &Value,
) -> Result<Box<dyn BaseObject>, StateError> {
    let mut obj = T::default();
    obj.set_object_state(state)?;
    Ok(Box::new(obj))
}

/// The classes `data_to_object` knows, by `_class` (`gramps.gen.lib.__dict__` in Gramps). One line per class, in alphabetical order.
pub const REGISTRY: &[(&str, Constructor)] = &[
    ("Address", construct::<crate::address::Address>),
    ("Attribute", construct::<crate::attribute::Attribute>),
    ("ChildRef", construct::<crate::childref::ChildRef>),
    ("Citation", construct::<crate::citation::Citation>),
    ("Date", construct::<saga_date::Date>),
    ("Event", construct::<crate::event::Event>),
    ("EventRef", construct::<crate::eventref::EventRef>),
    ("Family", construct::<crate::family::Family>),
    ("LdsOrd", construct::<crate::ldsord::LdsOrd>),
    ("Location", construct::<crate::location::Location>),
    ("Media", construct::<crate::media::Media>),
    ("MediaRef", construct::<crate::mediaref::MediaRef>),
    ("Name", construct::<crate::name::Name>),
    ("Note", construct::<crate::note::Note>),
    ("Person", construct::<crate::person::Person>),
    ("PersonRef", construct::<crate::personref::PersonRef>),
    ("Place", construct::<crate::place::Place>),
    ("PlaceName", construct::<crate::placename::PlaceName>),
    ("PlaceRef", construct::<crate::placeref::PlaceRef>),
    ("RepoRef", construct::<crate::reporef::RepoRef>),
    ("Repository", construct::<crate::repo::Repository>),
    ("Researcher", construct::<crate::researcher::Researcher>),
    ("Source", construct::<crate::src::Source>),
    (
        "SrcAttribute",
        construct::<crate::srcattribute::SrcAttribute>,
    ),
    ("StyledText", construct::<crate::styledtext::StyledText>),
    (
        "StyledTextTag",
        construct::<crate::styledtexttag::StyledTextTag>,
    ),
    ("Surname", construct::<crate::surname::Surname>),
    ("Tag", construct::<crate::tag::Tag>),
    ("Url", construct::<crate::url::Url>),
];

/// `object_to_dict`: the state of the object, with its children's states.
pub fn object_to_dict(obj: &dyn BaseObject) -> Value {
    obj.get_object_state()
}

/// `data_to_object` for a state dictionary: the object of its `_class`.
pub fn data_to_object(data: &Value) -> Result<Box<dyn BaseObject>, StateError> {
    let class = data
        .get("_class")
        .and_then(Value::as_str)
        .ok_or_else(|| StateError("KeyError: '_class'".to_owned()))?;
    let constructor = REGISTRY
        .iter()
        .find(|(name, _)| *name == class)
        .map(|(_, c)| *c)
        .ok_or_else(|| StateError(format!("KeyError: '{class}'")))?;
    constructor(data)
}

/// `object_to_string`: the state as compact JSON, as `orjson.dumps` writes it (no spaces, UTF-8 text unescaped, keys in order).
pub fn object_to_string(obj: &dyn BaseObject) -> String {
    dict_to_string(&obj.get_object_state())
}

/// `string_to_object`.
pub fn string_to_object(string: &str) -> Result<Box<dyn BaseObject>, StateError> {
    data_to_object(&string_to_dict(string)?)
}

/// `string_to_dict`.
pub fn string_to_dict(string: &str) -> Result<Value, StateError> {
    serde_json::from_str(string).map_err(|e| StateError(format!("JSONDecodeError: {e}")))
}

/// `dict_to_string`.
pub fn dict_to_string(dict: &Value) -> String {
    dict.to_string()
}

/// `remove_object`: the data without the `_object` keys of its dictionaries, at every depth.
pub fn remove_object(data: &Value) -> Value {
    match data {
        Value::Object(map) => Value::Object(
            map.iter()
                .filter(|(key, _)| key.as_str() != "_object")
                .map(|(key, value)| (key.clone(), remove_object(value)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(remove_object).collect()),
        other => other.clone(),
    }
}

/// `convert_state_to_object`: the object of a state's `_class`, as `data_to_object` builds it.
pub fn convert_state_to_object(obj_dict: &Value) -> Result<Box<dyn BaseObject>, StateError> {
    data_to_object(obj_dict)
}

/// `convert_object_to_state`.
pub fn convert_object_to_state(obj: &dyn BaseObject) -> Value {
    obj.get_object_state()
}

/// `object_to_data`: the state, as `object_to_dict` gives it (no `DataDict`, no `_object` cache).
pub fn object_to_data(obj: &dyn BaseObject) -> Value {
    object_to_dict(obj)
}

/// `string_to_data`: the data of a JSON string, as `string_to_dict` reads it.
pub fn string_to_data(string: &str) -> Result<Value, StateError> {
    string_to_dict(string)
}

/// `data_to_string`: the data without `_object` keys, as compact JSON.
pub fn data_to_string(data: &Value) -> String {
    dict_to_string(&remove_object(data))
}
