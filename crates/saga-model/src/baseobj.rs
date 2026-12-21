//! Port of gramps/gen/lib/baseobj.py and gramps/gen/lib/const.py
//!
//! `BaseObject` is the root of every Gramps object. Its Python methods split in two traits here: [`BaseObject`], object-safe, for what is called on any object (serialization, text search, handle references), and [`FromState`], for what builds an object (`unserialize`, `set_object_state`, `get_schema`).
//!
//! Gramps serializes to Python tuples (`serialize`) and to dictionaries (`get_object_state`, the Gramps 6.0 JSON format). Both are `serde_json::Value` here: a tuple is a JSON array, as the Gramps JSON format writes it. Object keys keep their insertion order (`serde_json` with `preserve_order`), so that a state lists its attributes in the order Gramps does.

use regex::RegexBuilder;
use serde_json::Value;

use saga_date::Date;

/// A handle: the key of a primary object in the database.
pub type Handle = String;

/// A `(classname, handle)` pair, as `get_referenced_handles` returns them.
pub type HandleRef = (String, Handle);

/// `DIFFERENT`, `EQUAL` and `IDENTICAL` of gramps/gen/lib/const.py, the results of `is_equivalent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Equivalence {
    Different = 0,
    Equal = 1,
    Identical = 2,
}

/// A state or serialized tuple that does not describe an object of the expected class. Gramps mostly stores such data as it is and fails later; Saga refuses it when it reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateError(pub String);

impl std::fmt::Display for StateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for StateError {}

impl From<saga_date::DateError> for StateError {
    fn from(err: saga_date::DateError) -> Self {
        StateError(err.value)
    }
}

/// `BaseObject`: what every Gramps object offers.
pub trait BaseObject {
    /// The Python class name, written as `_class` in the object state.
    fn class_name(&self) -> &'static str;

    /// `serialize`: the object as a tuple (a JSON array).
    fn serialize(&self) -> Value;

    /// `get_object_state`: the object as a dictionary, in the Gramps 6.0 JSON format, with its `_class`.
    fn get_object_state(&self) -> Value;

    /// `get_text_data_list`: the text attributes of the object.
    fn get_text_data_list(&self) -> Vec<String> {
        Vec::new()
    }

    /// `get_text_data_child_list`: the child objects that may hold text.
    fn get_text_data_child_list(&self) -> Vec<&dyn BaseObject> {
        Vec::new()
    }

    /// `get_referenced_handles`: the primary objects this object references directly.
    fn get_referenced_handles(&self) -> Vec<HandleRef> {
        Vec::new()
    }

    /// `get_handle_referents`: the child objects that may reference primary objects.
    fn get_handle_referents(&self) -> Vec<&dyn BaseObject> {
        Vec::new()
    }

    /// `get_referenced_handles_recursively`: the primary objects referenced by this object or its children.
    fn get_referenced_handles_recursively(&self) -> Vec<HandleRef> {
        let mut ret = self.get_referenced_handles();
        for obj in self.get_handle_referents() {
            ret.extend(obj.get_referenced_handles_recursively());
        }
        ret
    }

    /// `matches_string`: whether some text of the object or its children contains the pattern.
    fn matches_string(&self, pattern: &str, case_sensitive: bool) -> bool {
        let pattern_upper = pattern.to_uppercase();
        for item in self.get_text_data_list() {
            if item.is_empty() {
                continue;
            }
            let found = if case_sensitive {
                item.contains(pattern)
            } else {
                item.to_uppercase().contains(&pattern_upper)
            };
            if found {
                return true;
            }
        }
        self.get_text_data_child_list()
            .iter()
            .any(|obj| obj.matches_string(pattern, case_sensitive))
    }

    /// `matches_regexp`: whether some text of the object or its children matches the regular expression at its start (Python `re.match`). The pattern is read with the `regex` crate, whose syntax is close to Python's for the patterns filters use; see `port/notes.md`, M2.
    fn matches_regexp(&self, pattern: &str, case_sensitive: bool) -> Result<bool, regex::Error> {
        let re = RegexBuilder::new(&format!("^(?:{pattern})"))
            .case_insensitive(!case_sensitive)
            .build()?;
        for item in self.get_text_data_list() {
            if !item.is_empty() && re.is_match(&item) {
                return Ok(true);
            }
        }
        for obj in self.get_text_data_child_list() {
            if obj.matches_regexp(pattern, case_sensitive)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// The class-level and constructing side of `BaseObject`.
pub trait FromState: Sized + Default {
    /// The Python class name.
    const CLASS_NAME: &'static str;

    /// `unserialize`: set the object from the tuple of `serialize`.
    fn unserialize(&mut self, data: &Value) -> Result<(), StateError>;

    /// `set_object_state`: set the attributes present in the dictionary; the others keep their value.
    fn set_object_state(&mut self, state: &Value) -> Result<(), StateError>;

    /// `get_schema`: the JSON Schema of the object state, with translated titles.
    fn get_schema() -> Value;

    /// `create`: a new object from serialized data; `None` for empty data, as Gramps returns.
    fn create(data: &Value) -> Result<Option<Self>, StateError> {
        if is_falsy(data) {
            return Ok(None);
        }
        let mut obj = Self::default();
        obj.unserialize(data)?;
        Ok(Some(obj))
    }
}

/// Python truth value of a JSON value.
pub fn is_falsy(data: &Value) -> bool {
    match data {
        Value::Null => true,
        Value::Bool(b) => !b,
        Value::Number(n) => n.as_f64() == Some(0.0),
        Value::String(s) => s.is_empty(),
        Value::Array(a) => a.is_empty(),
        Value::Object(o) => o.is_empty(),
    }
}

impl BaseObject for Date {
    fn class_name(&self) -> &'static str {
        "Date"
    }

    fn serialize(&self) -> Value {
        Date::serialize(self, false)
    }

    fn get_object_state(&self) -> Value {
        Date::get_object_state(self)
    }
}

impl FromState for Date {
    const CLASS_NAME: &'static str = "Date";

    fn unserialize(&mut self, data: &Value) -> Result<(), StateError> {
        Ok(Date::unserialize(self, data)?)
    }

    fn set_object_state(&mut self, state: &Value) -> Result<(), StateError> {
        Ok(Date::set_object_state(self, state)?)
    }

    fn get_schema() -> Value {
        Date::get_schema()
    }
}

/// Helpers to read the values of a state or a serialized tuple.
pub mod read {
    use super::{Handle, StateError};
    use serde_json::Value;

    pub fn bool(value: &Value, what: &str) -> Result<bool, StateError> {
        value
            .as_bool()
            .ok_or_else(|| StateError(format!("{what}: boolean expected, got {value}")))
    }

    pub fn int(value: &Value, what: &str) -> Result<i64, StateError> {
        value
            .as_i64()
            .ok_or_else(|| StateError(format!("{what}: integer expected, got {value}")))
    }

    pub fn string(value: &Value, what: &str) -> Result<String, StateError> {
        value
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| StateError(format!("{what}: string expected, got {value}")))
    }

    /// A string or `None`.
    pub fn opt_string(value: &Value, what: &str) -> Result<Option<String>, StateError> {
        match value {
            Value::Null => Ok(None),
            other => string(other, what).map(Some),
        }
    }

    pub fn array<'a>(value: &'a Value, what: &str) -> Result<&'a Vec<Value>, StateError> {
        value
            .as_array()
            .ok_or_else(|| StateError(format!("{what}: list expected, got {value}")))
    }

    /// A list of handles.
    pub fn handles(value: &Value, what: &str) -> Result<Vec<Handle>, StateError> {
        array(value, what)?
            .iter()
            .map(|h| string(h, what))
            .collect()
    }

    /// The items of a serialized tuple, which must have `len` items.
    pub fn tuple<'a>(value: &'a Value, len: usize, what: &str) -> Result<&'a [Value], StateError> {
        let items = array(value, what)?;
        if items.len() != len {
            return Err(StateError(format!(
                "{what}: {len} items expected, got {}",
                items.len()
            )));
        }
        Ok(items)
    }
}
