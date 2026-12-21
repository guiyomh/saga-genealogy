//! Port of gramps/gen/lib/researcher.py
//!
//! In Gramps `Researcher` derives only from `LocationBase`, with its own copy of `get_object_state` and `set_object_state`; it is stored as database metadata through `json_utils`. Saga gives it [`BaseObject`] and [`FromState`] so that `json_utils` handles it like the other classes.

use serde_json::{Map, Value, json};

use crate::baseobj::{BaseObject, FromState, StateError, read};
use crate::locationbase::{LocationBase, location_base, state_map};

/// `Researcher`: the owner of the database.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Researcher {
    pub street: String,
    pub locality: String,
    pub city: String,
    pub county: String,
    pub state: String,
    pub country: String,
    pub postal: String,
    pub phone: String,
    pub name: String,
    pub addr: String,
    pub email: String,
}

location_base!(Researcher);

impl Researcher {
    /// `Researcher()`.
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_name(&mut self, data: String) {
        self.name = data;
    }

    pub fn get_name(&self) -> &str {
        &self.name
    }

    pub fn set_address(&mut self, data: String) {
        self.addr = data;
    }

    pub fn get_address(&self) -> &str {
        &self.addr
    }

    pub fn set_email(&mut self, data: String) {
        self.email = data;
    }

    pub fn get_email(&self) -> &str {
        &self.email
    }

    /// `set_from`: every attribute of the other researcher.
    pub fn set_from(&mut self, other_researcher: &Researcher) {
        self.clone_from(other_researcher);
    }

    /// The attributes `get` and `is_empty` look at; Gramps leaves out the street and the county.
    fn listed(&self) -> [&String; 9] {
        [
            &self.name,
            &self.addr,
            &self.locality,
            &self.city,
            &self.state,
            &self.country,
            &self.postal,
            &self.phone,
            &self.email,
        ]
    }

    /// `get`: name, address, locality, city, state, country, postal code, phone and e-mail.
    pub fn get(&self) -> Vec<String> {
        self.listed().into_iter().cloned().collect()
    }

    /// `is_empty`: whether the attributes of `get` are all empty; the street and the county are not looked at.
    pub fn is_empty(&self) -> bool {
        self.listed().iter().all(|s| s.is_empty())
    }
}

impl BaseObject for Researcher {
    fn class_name(&self) -> &'static str {
        "Researcher"
    }

    fn serialize(&self) -> Value {
        json!([self.serialize_location(), self.name, self.addr, self.email])
    }

    fn get_object_state(&self) -> Value {
        let mut state = Map::new();
        self.location_state(&mut state);
        state.insert("name".to_owned(), json!(self.name));
        state.insert("addr".to_owned(), json!(self.addr));
        state.insert("email".to_owned(), json!(self.email));
        state.insert("_class".to_owned(), json!("Researcher"));
        Value::Object(state)
    }

    /// `LocationBase.get_text_data_list`: the name, address and e-mail are not included.
    fn get_text_data_list(&self) -> Vec<String> {
        self.get_location_text_data_list()
    }
}

impl FromState for Researcher {
    const CLASS_NAME: &'static str = "Researcher";

    fn unserialize(&mut self, data: &Value) -> Result<(), StateError> {
        let items = read::tuple(data, 4, "Researcher")?;
        let name = read::string(&items[1], "name")?;
        let addr = read::string(&items[2], "addr")?;
        let email = read::string(&items[3], "email")?;
        self.unserialize_location(&items[0])?;
        self.name = name;
        self.addr = addr;
        self.email = email;
        Ok(())
    }

    fn set_object_state(&mut self, state: &Value) -> Result<(), StateError> {
        let state = state_map(state, "Researcher")?;
        self.set_location_state(state)?;
        for (key, field) in [
            ("name", &mut self.name),
            ("addr", &mut self.addr),
            ("email", &mut self.email),
        ] {
            if let Some(v) = state.get(key) {
                *field = read::string(v, key)?;
            }
        }
        Ok(())
    }

    /// Gramps `Researcher` has no `get_schema`; Saga returns `null`. See `port/notes.md`, M2.
    fn get_schema() -> Value {
        Value::Null
    }
}
