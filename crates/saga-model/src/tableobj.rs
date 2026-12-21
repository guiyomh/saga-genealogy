//! Port of gramps/gen/lib/tableobj.py

use serde_json::Value;

use crate::baseobj::{BaseObject, FromState, Handle};

/// `TableObject`: an object stored in a table of the database, with a handle and a change time.
pub trait TableObject: BaseObject {
    /// The `handle` attribute.
    fn handle(&self) -> Option<&Handle>;
    fn handle_mut(&mut self) -> &mut Option<Handle>;
    /// The `change` attribute: seconds since 1970-01-01, as Python `time.time()` gives them.
    fn change(&self) -> i64;
    fn change_mut(&mut self) -> &mut i64;

    fn get_change_time(&self) -> i64 {
        self.change()
    }

    fn set_change_time(&mut self, change: i64) {
        *self.change_mut() = change;
    }

    /// `get_change_display`: the change time as text, or "" when there is none.
    ///
    /// Gramps formats it with `time.strftime("%x %X", time.localtime(change))`, in the user's locale and time zone; Saga writes the C locale form of the UTC time, "MM/DD/YY HH:MM:SS". See `port/notes.md`, M2.
    fn get_change_display(&self) -> String {
        let change = self.change();
        if change == 0 {
            return String::new();
        }
        let days = change.div_euclid(86_400);
        let secs = change.rem_euclid(86_400);
        // 2440588 is the serial day number of 1970-01-01.
        let (y, m, d) = saga_date::gcalendar::gregorian_ymd(2_440_588 + days);
        format!(
            "{m:02}/{d:02}/{:02} {:02}:{:02}:{:02}",
            y.rem_euclid(100),
            secs / 3600,
            secs / 60 % 60,
            secs % 60
        )
    }

    fn set_handle(&mut self, handle: Option<Handle>) {
        *self.handle_mut() = handle;
    }

    fn get_handle(&self) -> Option<&Handle> {
        self.handle()
    }
}

/// `TableObject.get_secondary_fields`: the (lower-case name, type, maxLength) of the scalar properties of the class schema. A list of types counts as its first type other than "null"; Gramps removes "null" from the schema's own list, which Saga does on a copy.
pub fn get_secondary_fields<T: FromState>() -> Vec<(String, String, Option<Value>)> {
    let schema = T::get_schema();
    let mut result = Vec::new();
    if let Some(properties) = schema.get("properties").and_then(Value::as_object) {
        for (key, value) in properties {
            let schema_type = match value.get("type") {
                Some(Value::Array(types)) => types
                    .iter()
                    .filter_map(Value::as_str)
                    .find(|t| *t != "null")
                    .map(str::to_owned),
                Some(Value::String(t)) => Some(t.clone()),
                _ => None,
            };
            if let Some(t) = schema_type
                .filter(|t| ["string", "integer", "number", "boolean"].contains(&t.as_str()))
            {
                result.push((key.to_lowercase(), t, value.get("maxLength").cloned()));
            }
        }
    }
    result
}
